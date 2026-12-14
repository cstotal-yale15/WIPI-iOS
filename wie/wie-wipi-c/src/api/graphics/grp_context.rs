use core::mem;

use bytemuck::{Pod, Zeroable};
use wipi_types::wipic::{WIPICGraphicsContext, WIPICWord};

use wie_util::{Result, read_generic, write_generic};

use crate::{WIPICContext, method::ParamConverter};

/// How a carrier lays out `MC_GrpContext`. A title is free to read the record it owns instead of asking
/// `MC_grpGetContext`, so each carrier's fields have to sit where its own headers put them.
#[derive(Clone, Copy)]
pub enum GraphicsContextLayout {
    /// The clip and the offset are 16-bit coordinates.
    Narrow,
    /// The clip and the offset are `M_Int32` coordinates, which moves every field after them.
    Wide,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
pub struct WideGraphicsContext {
    pub mask: u32,
    pub clip: [i32; 4],
    pub fgpxl: u32,
    pub bgpxl: u32,
    pub transpxl: u32,
    pub alpha: u32,
    pub offset: [i32; 2],
    pub pixel_op_func_ptr: WIPICWord,
    pub param1: WIPICWord,
    pub reserved: WIPICWord,
    pub font: WIPICWord,
    pub style: WIPICWord,
}

pub fn read_graphics_context(context: &dyn WIPICContext, address: WIPICWord) -> Result<WideGraphicsContext> {
    match context.graphics_context_layout() {
        GraphicsContextLayout::Wide => read_generic(context, address),
        GraphicsContextLayout::Narrow => {
            let n: WIPICGraphicsContext = read_generic(context, address)?;
            Ok(WideGraphicsContext {
                mask: n.mask, clip: n.clip.map(|v| i32::from(v as i16)),
                fgpxl: n.fgpxl, bgpxl: n.bgpxl, transpxl: n.transpxl, alpha: n.alpha,
                offset: n.offset.map(|v| i32::from(v as i16)), pixel_op_func_ptr: n.pixel_op_func_ptr,
                param1: n.param1, reserved: n.reserved, font: n.font, style: n.style,
            })
        }
    }
}

pub fn write_graphics_context(context: &mut dyn WIPICContext, address: WIPICWord, g: WideGraphicsContext) -> Result<()> {
    match context.graphics_context_layout() {
        GraphicsContextLayout::Wide => write_generic(context, address, g),
        GraphicsContextLayout::Narrow => write_generic(context, address, WIPICGraphicsContext {
            mask: g.mask, clip: g.clip.map(|v| v as u16), fgpxl: g.fgpxl, bgpxl: g.bgpxl,
            transpxl: g.transpxl, alpha: g.alpha, offset: g.offset.map(|v| v as u16),
            pixel_op_func_ptr: g.pixel_op_func_ptr, param1: g.param1, reserved: g.reserved,
            font: g.font, style: g.style,
        }),
    }
}

#[repr(u32)]
#[derive(Debug)]
#[allow(dead_code)]
pub enum WIPICGraphicsContextIdx {
    ClipIdx = 0,
    FgPixelIdx = 1,
    BgPixelIdx = 2,
    TransPixelIdx = 3,
    AlphaIdx = 4,
    PixelopIdx = 5,
    PixelParam1Idx = 6,
    FontIdx = 7,
    StyleIdx = 8,
    XorModeIdx = 9,
    OffsetIdx = 10,
    OutlineIdx = 11,

    /// Unknown values are mapped to this enum value.
    /// Note that this field doesn't exist in WIPI and the choice of this ordinal is arbitrary.
    Invalid = 0xff,
}

impl ParamConverter<WIPICGraphicsContextIdx> for WIPICGraphicsContextIdx {
    fn convert(_context: &mut dyn WIPICContext, raw: WIPICWord) -> WIPICGraphicsContextIdx {
        if raw >= (Self::ClipIdx as WIPICWord) && raw <= (Self::OutlineIdx as WIPICWord) {
            // SAFETY: WIPICGraphicsContextIdx has CWord repr and is unit only.
            let x: Self = unsafe { mem::transmute(raw) };
            x
        } else {
            Self::Invalid
        }
    }
}
