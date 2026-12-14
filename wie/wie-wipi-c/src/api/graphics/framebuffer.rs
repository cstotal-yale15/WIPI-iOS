use alloc::{boxed::Box, vec, vec::Vec};
use core::ops::{Deref, DerefMut, Range};

use bytemuck::{Pod, cast_slice_mut};

use wipi_types::wipic::{WIPICFramebuffer, WIPICIndirectPtr, WIPICWord};

use wie_backend::canvas::{ArgbPixel, Canvas, Color, Image, ImageBufferCanvas, PixelType, Rgb8Pixel, Rgb565Pixel, VecImageBuffer};
use wie_util::{Result, WieError, read_generic, write_generic};

use crate::{
    context::WIPICContext,
    globals::{SCREEN_FRAMEBUFFER_DIRTY_PTR, SCREEN_FRAMEBUFFER_PTR},
};

// same 256MB as wie_core_arm's HEAP_SIZE; not referenced directly to avoid the dependency
const MAX_FRAMEBUFFER_BYTES: u32 = 0x1000_0000;

fn buffer_size(width: u32, height: u32, bytes_per_pixel: u32) -> Result<(u32, u32)> {
    let bpl = width.checked_mul(bytes_per_pixel).ok_or(WieError::AllocationFailure)?;
    let size = bpl.checked_mul(height).ok_or(WieError::AllocationFailure)?;
    if size > MAX_FRAMEBUFFER_BYTES {
        return Err(WieError::AllocationFailure);
    }

    Ok((size, bpl))
}

pub struct FrameBuffer(pub WIPICFramebuffer);

impl FrameBuffer {
    pub fn empty() -> Self {
        Self(WIPICFramebuffer {
            width: 0,
            height: 0,
            bpl: 0,
            bpp: 0,
            buf: WIPICIndirectPtr(0),
        })
    }

    pub fn new(context: &mut dyn WIPICContext, width: WIPICWord, height: WIPICWord, bpp: WIPICWord) -> Result<Self> {
        let bytes_per_pixel = bpp / 8;

        let (size, bpl) = buffer_size(width, height, bytes_per_pixel)?;
        let buf = context.alloc(size)?;
        // The heap hands back whatever a freed block held, so a surface starts black instead: a
        // screen nothing has drawn on yet showed a freed resource as noise (테트리스2006).
        context.write_bytes(context.data_ptr(buf)?, &vec![0; size as usize])?;

        Ok(Self(WIPICFramebuffer {
            width,
            height,
            bpl,
            bpp: bytes_per_pixel * 8,
            buf,
        }))
    }

    pub fn from_image(context: &mut dyn WIPICContext, image: &dyn Image) -> Result<Self> {
        let (size, bpl) = buffer_size(image.width(), image.height(), image.bytes_per_pixel())?;
        let buf = context.alloc(size)?;

        context.write_bytes(context.data_ptr(buf)?, &image.raw())?;

        Ok(Self(WIPICFramebuffer {
            width: image.width(),
            height: image.height(),
            bpl,
            bpp: image.bytes_per_pixel() * 8,
            buf,
        }))
    }

    /// The pixels of the framebuffer's `rows`.
    pub fn data<T: Pod>(&self, context: &dyn WIPICContext, rows: Range<u32>) -> Result<Vec<T>> {
        let (_, packed) = buffer_size(self.0.width, self.0.height, self.0.bpp / 8)?;
        let stride = self.checked_stride(packed)?;
        if rows.start > rows.end || rows.end > self.0.height { return Err(WieError::AllocationFailure); }
        let len = (packed as usize).checked_mul(rows.len()).ok_or(WieError::AllocationFailure)?;
        if len % size_of::<T>() != 0 { return Err(WieError::AllocationFailure); }
        let mut buf = vec![T::zeroed(); len / size_of::<T>()];
        if len == 0 { return Ok(buf); }
        let base = context.data_ptr(self.0.buf)?;
        let bytes = cast_slice_mut(&mut buf);
        if stride == packed {
            context.read_bytes(base.checked_add(stride * rows.start).ok_or(WieError::AllocationFailure)?, bytes)?;
        } else {
            for (row, dest) in rows.zip(bytes.chunks_exact_mut(packed as usize)) {
                context.read_bytes(base.checked_add(stride * row).ok_or(WieError::AllocationFailure)?, dest)?;
            }
        }
        Ok(buf)
    }

    fn checked_stride(&self, packed: u32) -> Result<u32> {
        let stride = self.0.bpl;
        if stride < packed || stride.checked_mul(self.0.height).is_none_or(|n| n > MAX_FRAMEBUFFER_BYTES) {
            tracing::warn!(target: "wipi_graphics", stride, packed, "invalid framebuffer stride");
            return Err(WieError::AllocationFailure);
        }
        Ok(stride)
    }

    pub fn image(&self, context: &mut dyn WIPICContext) -> Result<Box<dyn Image>> {
        Ok(match self.0.bpp {
            16 => Box::new(VecImageBuffer::<Rgb565Pixel>::from_raw(
                self.0.width as _,
                self.0.height as _,
                self.data(context, 0..self.0.height)?,
            )),
            32 => Box::new(VecImageBuffer::<ArgbPixel>::from_raw(
                self.0.width as _,
                self.0.height as _,
                self.data(context, 0..self.0.height)?,
            )),
            _ => return Err(WieError::FatalError(alloc::format!("Unsupported pixel format: {}", self.0.bpp))),
        })
    }

    /// A canvas of the framebuffer's `rows` alone: its row 0 is the framebuffer's row `rows.start`.
    pub fn canvas<'a>(&'a self, context: &'a mut dyn WIPICContext, rows: Range<u32>) -> Result<FramebufferCanvas<'a>> {
        let canvas: Box<dyn Canvas> = match self.0.bpp {
            16 => Box::new(ImageBufferCanvas::new(VecImageBuffer::<Rgb565Pixel>::from_raw(
                self.0.width as _,
                rows.len() as _,
                self.data(context, rows.clone())?,
            ))),
            32 => Box::new(ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::from_raw(
                self.0.width as _,
                rows.len() as _,
                self.data(context, rows.clone())?,
            ))),
            _ => return Err(WieError::FatalError(alloc::format!("Unsupported pixel format: {}", self.0.bpp))),
        };

        Ok(FramebufferCanvas {
            framebuffer: self,
            context,
            canvas,
            top: rows.start,
            flushed: false,
        })
    }

    pub fn write(&self, context: &mut dyn WIPICContext, data: &[u8]) -> Result<()> {
        self.write_rows(context, 0, data)
    }

    /// Writes whole rows of pixels from the row `top` on.
    pub fn write_rows(&self, context: &mut dyn WIPICContext, top: u32, data: &[u8]) -> Result<()> {
        let (_, packed) = buffer_size(self.0.width, self.0.height, self.0.bpp / 8)?;
        let stride = self.checked_stride(packed)?;
        if data.is_empty() { return Ok(()); }
        if packed == 0 || data.len() % packed as usize != 0 || top as usize + data.len() / packed as usize > self.0.height as usize {
            return Err(WieError::AllocationFailure);
        }
        let base = context.data_ptr(self.0.buf)?;
        if stride == packed {
            context.write_bytes(base.checked_add(stride * top).ok_or(WieError::AllocationFailure)?, data)?;
        } else {
            for (row, src) in data.chunks_exact(packed as usize).enumerate() {
                context.write_bytes(base.checked_add(stride * (top + row as u32)).ok_or(WieError::AllocationFailure)?, src)?;
            }
        }
        tracing::debug!(target: "wipi_graphics", buffer=self.0.buf.0, top, bytes=data.len(), stride, bpp=self.0.bpp, "framebuffer write");

        // A write into the screen framebuffer is what the next MC_grpRepaint has to present.
        // Without the global page (unit tests) there is no screen framebuffer to mark.
        let screen: u32 = read_generic(context, SCREEN_FRAMEBUFFER_PTR).unwrap_or(0);
        if screen != 0 {
            let record: WIPICFramebuffer = read_generic(context, context.data_ptr(WIPICIndirectPtr(screen))?)?;
            if record.buf.0 == self.0.buf.0 {
                write_generic(context, SCREEN_FRAMEBUFFER_DIRTY_PTR, 1u32)?;
            }
        }

        Ok(())
    }

    pub fn pixel_to_color(&self, pixel: WIPICWord) -> Color {
        match self.0.bpp {
            16 => Rgb565Pixel::to_color(pixel as u16),
            _ => Rgb8Pixel::to_color(pixel),
        }
    }

    pub fn color_to_pixel(&self, color: Color) -> WIPICWord {
        match self.0.bpp {
            16 => WIPICWord::from(Rgb565Pixel::from_color(color)),
            _ => Rgb8Pixel::from_color(color),
        }
    }
}

pub struct FramebufferCanvas<'a> {
    framebuffer: &'a FrameBuffer,
    context: &'a mut dyn WIPICContext,
    canvas: Box<dyn Canvas>,
    top: u32,
    flushed: bool,
}

impl FramebufferCanvas<'_> {
    pub fn flush(mut self) -> Result<()> {
        self.flushed = true;

        self.framebuffer.write_rows(self.context, self.top, &self.canvas.image().raw())
    }
}

// best-effort fallback for canvases dropped without an explicit flush
impl Drop for FramebufferCanvas<'_> {
    fn drop(&mut self) {
        if self.flushed {
            return;
        }

        tracing::warn!("framebuffer canvas dropped without explicit flush; write-back errors will be lost");

        if let Err(err) = self.framebuffer.write_rows(self.context, self.top, &self.canvas.image().raw()) {
            tracing::error!("Failed to flush framebuffer canvas: {err}");
        }
    }
}

impl Deref for FramebufferCanvas<'_> {
    type Target = Box<dyn Canvas>;

    fn deref(&self) -> &Self::Target {
        &self.canvas
    }
}

impl DerefMut for FramebufferCanvas<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.canvas
    }
}

#[cfg(test)]
mod test {
    use wie_util::WieError;

    use crate::context::test::TestContext;

    use super::FrameBuffer;

    #[test]
    fn padded_rows_preserve_padding() {
        use wie_util::ByteWrite;
        let mut context = TestContext::new();
        let mut fb = FrameBuffer::new(&mut context, 3, 2, 16).unwrap();
        // Use a new 8-byte pitch allocation, with two sentinel padding bytes per row.
        fb.0.buf = crate::WIPICContext::alloc(&mut context, 16).unwrap();
        fb.0.bpl = 8;
        let ptr = crate::WIPICContext::data_ptr(&context, fb.0.buf).unwrap();
        context.write_bytes(ptr, &[1,2,3,4,5,6,0xaa,0xbb,7,8,9,10,11,12,0xcc,0xdd]).unwrap();
        assert_eq!(fb.data::<u8>(&context, 0..2).unwrap(), alloc::vec![1,2,3,4,5,6,7,8,9,10,11,12]);
        fb.write_rows(&mut context, 1, &[13,14,15,16,17,18]).unwrap();
        let mut raw = [0u8;16];
        wie_util::ByteRead::read_bytes(&context, ptr, &mut raw).unwrap();
        assert_eq!(raw, [1,2,3,4,5,6,0xaa,0xbb,13,14,15,16,17,18,0xcc,0xdd]);
    }

    #[test]
    fn test_new_overflow_returns_error() {
        let mut context = TestContext::new();

        assert!(matches!(
            FrameBuffer::new(&mut context, 0x10000, 0x10000, 32),
            Err(WieError::AllocationFailure)
        ));
    }

    #[test]
    fn test_new_over_heap_limit_returns_error() {
        let mut context = TestContext::new();

        assert!(matches!(
            FrameBuffer::new(&mut context, 0x4000, 0x4000, 32),
            Err(WieError::AllocationFailure)
        ));
    }

    #[test]
    fn test_new_zero_height_bpl_overflow_returns_error() {
        let mut context = TestContext::new();

        assert!(matches!(
            FrameBuffer::new(&mut context, 0xffff_ffff, 0, 32),
            Err(WieError::AllocationFailure)
        ));
    }

    #[test]
    fn test_new_normal_size_ok() {
        let mut context = TestContext::new();

        for bpp in [16, 32] {
            let framebuffer = FrameBuffer::new(&mut context, 100, 100, bpp).unwrap();
            assert_eq!(framebuffer.0.width, 100);
            assert_eq!(framebuffer.0.height, 100);
            assert_eq!(framebuffer.0.bpl, 100 * bpp / 8);
            assert_eq!(framebuffer.0.bpp, bpp);
            let pixels = (0..100 * 100 * bpp / 8).map(|i| i as u8).collect::<alloc::vec::Vec<_>>();
            framebuffer.write(&mut context, &pixels).unwrap();
            assert_eq!(&*framebuffer.image(&mut context).unwrap().raw(), pixels.as_slice());
            let canvas = framebuffer.canvas(&mut context, 10..20).unwrap();
            assert_eq!(
                &*canvas.image().raw(),
                &pixels[(10 * 100 * bpp / 8) as usize..(20 * 100 * bpp / 8) as usize]
            );
            canvas.flush().unwrap();
            assert_eq!(&*framebuffer.image(&mut context).unwrap().raw(), pixels.as_slice());
        }
    }
}
