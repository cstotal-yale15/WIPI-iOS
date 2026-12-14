use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use wie_backend::{Screen, canvas::{Clip, Color, Image}};
use wie_util::Result;

#[derive(Clone)]
pub struct CapturedFrame {
    pub width: u32,
    pub height: u32,
    /// RGBA, row-major
    pub pixels: Vec<u8>,
}

/// Screen that keeps the latest painted frame in memory. The Android UI (or
/// the headless test harness) pulls frames out with `take_frame`.
pub struct CaptureScreen {
    width: u32,
    height: u32,
    frame: Mutex<Option<CapturedFrame>>,
    dirty: AtomicBool,
    redraw_requested: AtomicBool,
    /// Frames painted so far, for the host's frame rate display.
    frame_count: AtomicU64,
}

impl CaptureScreen {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            frame: Mutex::new(None),
            dirty: AtomicBool::new(false),
            redraw_requested: AtomicBool::new(false),
            frame_count: AtomicU64::new(0),
        }
    }

    fn update_region(&self, image: &dyn Image, region: Clip, clear: bool) {
        let region = region.intersect(&Clip { x: 0, y: 0, width: self.width.min(image.width()), height: self.height.min(image.height()) });
        if !clear && (region.width == 0 || region.height == 0) { return; }
        let mut slot = self.frame.lock().unwrap();
        if clear || slot.is_none() {
            let mut pixels = vec![0; (self.width * self.height * 4) as usize];
            for pixel in pixels.chunks_exact_mut(4) { pixel[3] = 255; }
            *slot = Some(CapturedFrame { width: self.width, height: self.height, pixels });
        }
        let frame = slot.as_mut().unwrap();
        let mut row = vec![Color { a: 255, r: 0, g: 0, b: 0 }; region.width as usize];
        for y in region.y..region.y + region.height as i32 {
            image.get_pixels(region.x, y, &mut row);
            let start = ((y as u32 * self.width + region.x as u32) * 4) as usize;
            for (pixel, c) in frame.pixels[start..start + row.len()*4].chunks_exact_mut(4).zip(&row) {
                pixel.copy_from_slice(&[c.r,c.g,c.b,255]);
            }
        }
        self.dirty.store(true, Ordering::SeqCst);
        let seq = self.frame_count.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::debug!(target: "wipi_graphics", seq, clear, x=region.x, y=region.y, w=region.width, h=region.height, source_w=image.width(), source_h=image.height(), hash=frame.pixels.iter().fold(0xcbf29ce484222325u64, |h,&b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3)), "host frame");
    }

    /// Returns the latest frame if a new one was painted since the last call.
    pub fn take_frame(&self) -> Option<CapturedFrame> {
        let frame = self.frame.lock().unwrap();
        if !self.dirty.swap(false, Ordering::SeqCst) { return None; }
        frame.clone()
    }

    pub fn frame_count(&self) -> u64 {
        self.frame_count.load(Ordering::Relaxed)
    }

    pub fn take_redraw_request(&self) -> bool {
        self.redraw_requested.swap(false, Ordering::SeqCst)
    }
}

impl Screen for CaptureScreen {
    fn resize(&self, width: u32, height: u32) -> Result<()> {
        // 모바일 화면은 고정 크기 프레임 캡처라 게임의 리사이즈 요청은 적용하지 않는다.
        tracing::debug!("screen resize request ignored: {width}x{height}");
        Ok(())
    }

    fn request_redraw(&self) -> Result<()> {
        self.redraw_requested.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn paint(&self, image: &dyn Image) {
        // Full paints replace the entire host frame; unused pixels are opaque black.
        self.update_region(image, Clip { x: 0, y: 0, width: self.width, height: self.height }, true);
    }

    fn paint_region(&self, image: &dyn Image, region: Clip) {
        self.update_region(image, region, false);
    }

    fn width(&self) -> u32 {
        self.width
    }

    fn height(&self) -> u32 {
        self.height
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wie_backend::canvas::{ArgbPixel, VecImageBuffer};
    #[test]
    fn partial_paint_preserves_other_pixels_and_fixed_size() {
        let screen = CaptureScreen::new(4, 3);
        let red = VecImageBuffer::<ArgbPixel>::from_raw(4, 3, vec![0xffff0000;12]);
        screen.paint(&red);
        let green = VecImageBuffer::<ArgbPixel>::from_raw(2, 2, vec![0xff00ff00;4]);
        screen.paint_region(&green, Clip { x: 1, y: 0, width: 3, height: 2 });
        let frame = screen.take_frame().unwrap();
        assert_eq!(frame.pixels.len(), 48);
        assert_eq!(&frame.pixels[0..4], &[255,0,0,255]);
        assert_eq!(&frame.pixels[4..8], &[0,255,0,255]);
        assert_eq!(&frame.pixels[8..12], &[255,0,0,255]);
        assert_eq!(&frame.pixels[20..24], &[0,255,0,255]);
        assert!(screen.take_frame().is_none());
        screen.paint(&green);
        let frame = screen.take_frame().unwrap();
        assert_eq!(&frame.pixels[8..12], &[0,0,0,255]);
    }
}
