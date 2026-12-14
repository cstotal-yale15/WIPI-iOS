mod lbmp;
mod res;

use alloc::{borrow::Cow, boxed::Box, format, string::ToString, vec, vec::Vec};
use core::mem::size_of;

use ab_glyph::{Font as GlyphFont, FontArc, ScaleFont};
use bytemuck::{Pod, cast_slice, pod_collect_to_vec};
use image::{
    DynamicImage, ExtendedColorType, ImageEncoder, ImageReader,
    codecs::{
        bmp::{BmpDecoder, BmpEncoder},
        png::PngEncoder,
    },
};
use num_traits::{Num, Zero};

use wie_util::{Result, WieError};

use self::lbmp::decode_lbmp;
pub use self::res::decode_res;

pub const FONT_SIZE: f32 = 10.0;

#[derive(Clone, Debug)]
pub struct Font(FontArc);

impl Font {
    pub fn try_from_static(data: &'static [u8]) -> Result<Self> {
        FontArc::try_from_slice(data)
            .map(Self)
            .map_err(|error| WieError::FatalError(format!("Invalid font data: {error}")))
    }

    pub fn try_from_vec(data: Vec<u8>) -> Result<Self> {
        FontArc::try_from_vec(data)
            .map(Self)
            .map_err(|error| WieError::FatalError(format!("Invalid font data: {error}")))
    }
}

pub enum TextAlignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub struct Color {
    pub a: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

pub trait Image: Send {
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    fn bytes_per_pixel(&self) -> u32;
    fn get_pixel(&self, x: i32, y: i32) -> Color;
    /// Reads the run of pixels that starts at (x, y) and fills `colors`.
    fn get_pixels(&self, x: i32, y: i32, colors: &mut [Color]) {
        for (index, color) in colors.iter_mut().enumerate() {
            *color = self.get_pixel(x + index as i32, y);
        }
    }
    fn raw(&self) -> Cow<'_, [u8]>;
    fn colors(&self) -> Vec<Color>;
}

pub trait ImageBuffer: Send {
    fn put_pixel(&mut self, x: i32, y: i32, color: Color);
    fn put_pixels(&mut self, x: i32, y: i32, width: u32, colors: &[Color]);
    fn xor_pixel(&mut self, x: i32, y: i32, color: Color);
}

#[allow(clippy::too_many_arguments)]
pub trait Canvas: Send {
    fn image(&self) -> &dyn Image;
    fn get_pixel(&self, x: i32, y: i32) -> Option<Color>;
    fn set_xor_mode(&mut self, xor_mode: bool);
    /// Opacity applied to everything drawn afterwards: 255 draws normally, lower values blend each
    /// drawn pixel over the destination.
    fn set_alpha(&mut self, alpha: u8);
    fn copy_area(&mut self, dx: i32, dy: i32, sx: i32, sy: i32, w: u32, h: u32, clip: Clip);
    fn draw(&mut self, dx: i32, dy: i32, w: u32, h: u32, src: &dyn Image, sx: i32, sy: i32, clip: Clip);
    fn draw_line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, color: Color, clip: Clip);
    fn draw_text(&mut self, font: &Font, string: &str, x: i32, y: i32, size: f32, text_alignment: TextAlignment, color: Color, clip: Clip);
    fn draw_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color, clip: Clip);
    fn draw_arc(&mut self, x: i32, y: i32, w: u32, h: u32, start_angle: i32, arc_angle: i32, color: Color, clip: Clip);
    fn draw_round_rect(&mut self, x: i32, y: i32, w: u32, h: u32, arc_width: u32, arc_height: u32, color: Color, clip: Clip);
    fn fill_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color, clip: Clip);
    fn fill_arc(&mut self, x: i32, y: i32, w: u32, h: u32, start_angle: i32, arc_angle: i32, color: Color, clip: Clip);
    fn fill_round_rect(&mut self, x: i32, y: i32, w: u32, h: u32, arc_width: u32, arc_height: u32, color: Color, clip: Clip);
    fn invert_rect(&mut self, x: i32, y: i32, w: u32, h: u32, clip: Clip);
    fn put_pixel(&mut self, x: i32, y: i32, color: Color, clip: Clip);
}

pub trait PixelType: Send {
    type DataType: Copy + Pod + Num + Send;
    fn from_color(color: Color) -> Self::DataType;
    fn to_color(raw: Self::DataType) -> Color;
    fn xor_color(raw: Self::DataType, color: Color) -> Self::DataType;
}

pub struct Rgb332Pixel;

impl PixelType for Rgb332Pixel {
    type DataType = u8;

    fn from_color(color: Color) -> Self::DataType {
        let r = ((color.r as u16 * 7 + 127) / 255) as u8;
        let g = ((color.g as u16 * 7 + 127) / 255) as u8;
        let b = ((color.b as u16 * 3 + 127) / 255) as u8;

        (r << 5) | (g << 2) | b
    }

    fn to_color(raw: Self::DataType) -> Color {
        let r = (raw >> 5) & 0x7;
        let g = (raw >> 2) & 0x7;
        let b = raw & 0x3;

        Color {
            a: 0xff,
            r: r * 36,
            g: g * 36,
            b: b * 85,
        }
    }

    fn xor_color(raw: Self::DataType, color: Color) -> Self::DataType {
        raw ^ Self::from_color(color)
    }
}

pub struct Rgb565Pixel;

impl PixelType for Rgb565Pixel {
    type DataType = u16;

    fn from_color(color: Color) -> Self::DataType {
        let r = (color.r as u16) >> 3;
        let g = (color.g as u16) >> 2;
        let b = (color.b as u16) >> 3;

        (r << 11) | (g << 5) | b
    }

    fn to_color(raw: Self::DataType) -> Color {
        let r = ((raw >> 11) & 0x1f) as u8;
        let g = ((raw >> 5) & 0x3f) as u8;
        let b = (raw & 0x1f) as u8;

        let r = ((r as u32 * 255 + 15) / 31) as u8;
        let g = ((g as u32 * 255 + 31) / 63) as u8;
        let b = ((b as u32 * 255 + 15) / 31) as u8;

        Color { a: 0xff, r, g, b }
    }

    fn xor_color(raw: Self::DataType, color: Color) -> Self::DataType {
        raw ^ Self::from_color(color)
    }
}

pub struct Rgb8Pixel;

impl PixelType for Rgb8Pixel {
    type DataType = u32;

    fn from_color(color: Color) -> Self::DataType {
        ((color.r as u32) << 16) | ((color.g as u32) << 8) | color.b as u32
    }

    fn to_color(raw: Self::DataType) -> Color {
        let r = ((raw >> 16) & 0xff) as u8;
        let g = ((raw >> 8) & 0xff) as u8;
        let b = (raw & 0xff) as u8;

        Color { a: 0xff, r, g, b }
    }

    fn xor_color(raw: Self::DataType, color: Color) -> Self::DataType {
        raw ^ Self::from_color(color)
    }
}

pub struct ArgbPixel;

impl PixelType for ArgbPixel {
    type DataType = u32;

    fn from_color(color: Color) -> Self::DataType {
        ((color.a as u32) << 24) | ((color.r as u32) << 16) | ((color.g as u32) << 8) | color.b as u32
    }

    fn to_color(raw: Self::DataType) -> Color {
        let a = ((raw >> 24) & 0xff) as u8;
        let r = ((raw >> 16) & 0xff) as u8;
        let g = ((raw >> 8) & 0xff) as u8;
        let b = (raw & 0xff) as u8;

        Color { a, r, g, b }
    }

    fn xor_color(raw: Self::DataType, color: Color) -> Self::DataType {
        let source = ((color.r as u32) << 16) | ((color.g as u32) << 8) | color.b as u32;

        (raw ^ source) | 0xff000000
    }
}

pub struct AbgrPixel;

impl PixelType for AbgrPixel {
    type DataType = u32;

    fn from_color(color: Color) -> Self::DataType {
        ((color.a as u32) << 24) | ((color.b as u32) << 16) | ((color.g as u32) << 8) | color.r as u32
    }

    fn to_color(raw: Self::DataType) -> Color {
        let a = ((raw >> 24) & 0xff) as u8;
        let b = ((raw >> 16) & 0xff) as u8;
        let g = ((raw >> 8) & 0xff) as u8;
        let r = (raw & 0xff) as u8;

        Color { a, r, g, b }
    }

    fn xor_color(raw: Self::DataType, color: Color) -> Self::DataType {
        let source = ((color.b as u32) << 16) | ((color.g as u32) << 8) | color.r as u32;

        (raw ^ source) | 0xff000000
    }
}

pub struct VecImageBuffer<T>
where
    T: PixelType,
{
    width: u32,
    height: u32,
    data: Vec<T::DataType>,
}

impl<T> VecImageBuffer<T>
where
    T: PixelType,
{
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![T::DataType::zero(); (width * height) as usize],
        }
    }

    pub fn from_raw(width: u32, height: u32, raw: Vec<T::DataType>) -> Self {
        Self { width, height, data: raw }
    }
}

impl<T> Image for VecImageBuffer<T>
where
    T: PixelType + 'static,
{
    fn width(&self) -> u32 {
        self.width
    }

    fn height(&self) -> u32 {
        self.height
    }

    fn bytes_per_pixel(&self) -> u32 {
        size_of::<T::DataType>() as u32
    }

    fn get_pixel(&self, x: i32, y: i32) -> Color {
        let raw = self.data[((y as u32) * self.width + (x as u32)) as usize];

        T::to_color(raw)
    }

    fn get_pixels(&self, x: i32, y: i32, colors: &mut [Color]) {
        let offset = ((y as u32) * self.width + (x as u32)) as usize;
        for (color, raw) in colors.iter_mut().zip(&self.data[offset..]) {
            *color = T::to_color(*raw);
        }
    }

    fn raw(&self) -> Cow<'_, [u8]> {
        cast_slice(&self.data).into()
    }

    fn colors(&self) -> Vec<Color> {
        self.data.iter().map(|&x| T::to_color(x)).collect()
    }
}

impl<T> ImageBuffer for VecImageBuffer<T>
where
    T: PixelType + 'static,
{
    fn put_pixel(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || (x as u32) >= self.width || (y as u32) >= self.height {
            return;
        }

        let raw = T::from_color(color);

        self.data[((y as u32) * self.width + (x as u32)) as usize] = raw;
    }

    fn put_pixels(&mut self, x: i32, y: i32, width: u32, colors: &[Color]) {
        for (row, colors) in colors.chunks(width as usize).enumerate() {
            for (column, color) in colors.iter().enumerate() {
                self.put_pixel(x + column as i32, y + row as i32, *color);
            }
        }
    }

    fn xor_pixel(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || (x as u32) >= self.width || (y as u32) >= self.height {
            return;
        }

        let offset = ((y as u32) * self.width + (x as u32)) as usize;
        self.data[offset] = T::xor_color(self.data[offset], color);
    }
}

pub struct ImageBufferCanvas<T>
where
    T: ImageBuffer + Image,
{
    image_buffer: T,
    xor_mode: bool,
    alpha: u8,
}

impl<T> ImageBufferCanvas<T>
where
    T: ImageBuffer + Image,
{
    pub fn new(image_buffer: T) -> Self {
        Self {
            image_buffer,
            xor_mode: false,
            alpha: 255,
        }
    }

    pub fn into_inner(self) -> T {
        self.image_buffer
    }

    fn blend_pixel(&mut self, x: i32, y: i32, color: Color) {
        self.compose_pixel(x, y, color, true);
    }

    fn compose_pixel(&mut self, x: i32, y: i32, color: Color, blend: bool) {
        if x < 0 || y < 0 || (x as u32) >= self.image_buffer.width() || (y as u32) >= self.image_buffer.height() {
            return;
        }

        let color = self.fade(color);
        let blend = blend || self.alpha < 255;

        if self.xor_mode {
            if color.a == 0 {
                return;
            }

            let color = if blend && color.a < 255 {
                Color {
                    a: 255,
                    r: ((color.r as u16 * color.a as u16 + 127) / 255) as u8,
                    g: ((color.g as u16 * color.a as u16 + 127) / 255) as u8,
                    b: ((color.b as u16 * color.a as u16 + 127) / 255) as u8,
                }
            } else {
                color
            };
            self.image_buffer.xor_pixel(x, y, color);
            return;
        }

        if !blend || color.a == 255 {
            self.image_buffer.put_pixel(x, y, color);
            return;
        }

        let background = self.image_buffer.get_pixel(x, y);
        self.image_buffer.put_pixel(x, y, blend_color(color, background));
    }

    // The colour with the canvas alpha applied to its own.
    fn fade(&self, color: Color) -> Color {
        if self.alpha < 255 {
            let a = ((color.a as u16 * self.alpha as u16 + 127) / 255) as u8;
            Color { a, ..color }
        } else {
            color
        }
    }

    fn plot(&mut self, x: i32, y: i32, color: Color, clip: &Clip) {
        if x < 0 || y < 0 || (x as u32) >= self.image_buffer.width() || (y as u32) >= self.image_buffer.height() {
            return;
        }
        let x = x as i64;
        let y = y as i64;
        if x < clip.x as i64 || x >= clip.x as i64 + clip.width as i64 || y < clip.y as i64 || y >= clip.y as i64 + clip.height as i64 {
            return;
        }
        self.compose_pixel(x as i32, y as i32, color, false);
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_arc(&mut self, cx: f32, cy: f32, a: f32, b: f32, start_deg: f32, sweep_deg: f32, color: Color, clip: &Clip) {
        let radius = a.max(b).max(1.0);
        let sweep_rad = sweep_deg.to_radians();
        let start_rad = start_deg.to_radians();
        // the visible portion of any arc is bounded by the image perimeter, so cap
        // the step count; otherwise a guest-supplied huge radius spins for minutes
        let max_steps = 16 * (self.image_buffer.width() as i64 + self.image_buffer.height() as i64).max(1);
        let steps = ((sweep_rad.abs() * radius).ceil() as i64 * 2).clamp(1, max_steps) as i32;

        for i in 0..=steps {
            let theta = start_rad + sweep_rad * (i as f32) / (steps as f32);
            let px = (cx + a * theta.cos()).round() as i32;
            let py = (cy - b * theta.sin()).round() as i32;
            self.plot(px, py, color, clip);
        }
    }
}

/// Liang-Barsky clip of a segment to the image bounds (expanded by one pixel so
/// endpoints just outside still step in correctly). Endpoints already inside are
/// returned unchanged to keep the exact bresenham pixel pattern.
fn clip_segment(x1: i32, y1: i32, x2: i32, y2: i32, width: u32, height: u32) -> Option<(i32, i32, i32, i32)> {
    let (min_x, min_y) = (-1.0, -1.0);
    let (max_x, max_y) = (width as f64, height as f64);

    let inside = |x: i32, y: i32| (min_x..=max_x).contains(&(x as f64)) && (min_y..=max_y).contains(&(y as f64));
    if inside(x1, y1) && inside(x2, y2) {
        return Some((x1, y1, x2, y2));
    }

    let (fx1, fy1) = (x1 as f64, y1 as f64);
    let (dx, dy) = (x2 as f64 - fx1, y2 as f64 - fy1);

    let mut t0 = 0.0f64;
    let mut t1 = 1.0f64;
    for (p, q) in [(-dx, fx1 - min_x), (dx, max_x - fx1), (-dy, fy1 - min_y), (dy, max_y - fy1)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    if t0 > t1 {
        return None;
    }

    Some((
        (fx1 + dx * t0).round() as i32,
        (fy1 + dy * t0).round() as i32,
        (fx1 + dx * t1).round() as i32,
        (fy1 + dy * t1).round() as i32,
    ))
}

/// The colour that results from laying `color` over an opaque `background`.
fn blend_color(color: Color, background: Color) -> Color {
    let factor = color.a as f32 / 255.0;

    Color {
        a: 0xff,
        r: (color.r as f32 * factor + background.r as f32 * (1.0 - factor)) as u8,
        g: (color.g as f32 * factor + background.g as f32 * (1.0 - factor)) as u8,
        b: (color.b as f32 * factor + background.b as f32 * (1.0 - factor)) as u8,
    }
}

/// Intersect the span [start, start + len) with [0, max) in i64 so extreme
/// guest-supplied coordinates can neither overflow i32 nor iterate off-image.
fn clamp_span(start: i32, len: u32, max: u32) -> core::ops::Range<i32> {
    let s = (start as i64).max(0);
    let e = (start as i64 + len as i64).min(max as i64);

    if s >= e { 0..0 } else { s as i32..e as i32 }
}

/// Whether the point lies within the pie sweep starting at `start_deg` spanning
/// `sweep_deg` degrees (counterclockwise for positive, clockwise for negative).
/// Angles follow the J2ME/WIPI convention: 0° is 3 o'clock, positive is CCW.
fn point_in_sweep(px: f32, py: f32, cx: f32, cy: f32, start_deg: f32, sweep_deg: f32) -> bool {
    if sweep_deg.abs() >= 360.0 {
        return true;
    }
    if sweep_deg == 0.0 {
        return false;
    }

    let dx = px - cx;
    let dy = py - cy;
    if dx * dx + dy * dy < 1.0 {
        return true; // apex of the pie
    }

    // screen y grows downward, so negate dy to match the math convention
    let angle = (-dy).atan2(dx).to_degrees();
    let (start, sweep) = if sweep_deg > 0.0 {
        (start_deg, sweep_deg)
    } else {
        (start_deg + sweep_deg, -sweep_deg)
    };

    (angle - start).rem_euclid(360.0) <= sweep
}

#[allow(clippy::too_many_arguments)]
impl<T> Canvas for ImageBufferCanvas<T>
where
    T: ImageBuffer + Image,
{
    fn image(&self) -> &dyn Image {
        &self.image_buffer
    }

    fn get_pixel(&self, x: i32, y: i32) -> Option<Color> {
        if x < 0 || y < 0 || (x as u32) >= self.image_buffer.width() || (y as u32) >= self.image_buffer.height() {
            return None;
        }

        Some(self.image_buffer.get_pixel(x, y))
    }

    fn set_xor_mode(&mut self, xor_mode: bool) {
        self.xor_mode = xor_mode;
    }

    fn set_alpha(&mut self, alpha: u8) {
        self.alpha = alpha;
    }

    fn copy_area(&mut self, dx: i32, dy: i32, sx: i32, sy: i32, w: u32, h: u32, clip: Clip) {
        let image_width = (self.image_buffer.width() as i64).min(i32::MAX as i64);
        let image_height = (self.image_buffer.height() as i64).min(i32::MAX as i64);

        let x_start = (dx as i64).max(clip.x as i64).max(0);
        let y_start = (dy as i64).max(clip.y as i64).max(0);
        let x_end = (dx as i64 + w as i64).min(clip.x as i64 + clip.width as i64).min(image_width);
        let y_end = (dy as i64 + h as i64).min(clip.y as i64 + clip.height as i64).min(image_height);

        if x_start >= x_end || y_start >= y_end {
            return;
        }

        let mut pixels = Vec::with_capacity(((x_end - x_start) * (y_end - y_start)) as usize);
        for y_dst in y_start..y_end {
            for x_dst in x_start..x_end {
                let x_src = sx as i64 + x_dst - dx as i64;
                let y_src = sy as i64 + y_dst - dy as i64;

                if x_src < 0 || y_src < 0 || x_src >= image_width || y_src >= image_height {
                    continue;
                }

                pixels.push((x_dst as i32, y_dst as i32, self.image_buffer.get_pixel(x_src as i32, y_src as i32)));
            }
        }

        for (x, y, color) in pixels {
            self.image_buffer.put_pixel(x, y, color);
        }
    }

    fn draw(&mut self, dx: i32, dy: i32, w: u32, h: u32, src: &dyn Image, sx: i32, sy: i32, clip: Clip) {
        // iterate only the overlap of destination, source, clip, and image bounds; i64 keeps
        // extreme guest offsets from overflowing or spinning through offscreen pixels
        let x_start = 0i64.max(-(dx as i64)).max(-(sx as i64)).max(clip.x as i64 - dx as i64);
        let x_end = (w as i64)
            .min(self.image_buffer.width() as i64 - dx as i64)
            .min(src.width() as i64 - sx as i64)
            .min(clip.x as i64 + clip.width as i64 - dx as i64);
        let y_start = 0i64.max(-(dy as i64)).max(-(sy as i64)).max(clip.y as i64 - dy as i64);
        let y_end = (h as i64)
            .min(self.image_buffer.height() as i64 - dy as i64)
            .min(src.height() as i64 - sy as i64)
            .min(clip.y as i64 + clip.height as i64 - dy as i64);

        if x_start >= x_end || y_start >= y_end {
            return;
        }

        // a row is read whole before any of it is written, so only the row order has to keep an
        // overlapping source ahead of the pixels drawn over it
        let px = (dx as i64 + x_start) as i32;
        let transparent = Color { a: 0, r: 0, g: 0, b: 0 };
        let mut colors = vec![transparent; (x_end - x_start) as usize];
        let mut backgrounds = colors.clone();
        let y_step = if dy > sy { -1 } else { 1 };
        let mut y = if y_step < 0 { y_end - 1 } else { y_start };
        while y >= y_start && y < y_end {
            let py = (dy as i64 + y) as i32;
            src.get_pixels((sx as i64 + x_start) as i32, (sy as i64 + y) as i32, &mut colors);

            if self.xor_mode {
                for (index, color) in colors.iter().enumerate() {
                    self.blend_pixel(px + index as i32, py, *color);
                }
            } else {
                if self.alpha < 255 || colors.iter().any(|color| color.a < 255) {
                    self.image_buffer.get_pixels(px, py, &mut backgrounds);
                    for (color, background) in colors.iter_mut().zip(&backgrounds) {
                        let faded = self.fade(*color);
                        *color = if faded.a == 255 { faded } else { blend_color(faded, *background) };
                    }
                }
                self.image_buffer.put_pixels(px, py, colors.len() as u32, &colors);
            }

            y += y_step;
        }
    }

    fn draw_line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, color: Color, clip: Clip) {
        // pre-clip to image bounds: guest can pass extreme coordinates whose deltas
        // overflow i32 and whose bresenham walk would take billions of steps
        let Some((x1, y1, x2, y2)) = clip_segment(x1, y1, x2, y2, self.image_buffer.width(), self.image_buffer.height()) else {
            return;
        };

        // bresenham's line drawing
        let dx = (x2 - x1).abs();
        let dy = (y2 - y1).abs();
        let sx = if x1 < x2 { 1 } else { -1 };
        let sy = if y1 < y2 { 1 } else { -1 };
        let mut err = dx - dy;

        let mut x = x1;
        let mut y = y1;

        loop {
            self.plot(x, y, color, &clip);

            if x == x2 && y == y2 {
                break;
            }

            let e2 = 2 * err;
            if e2 > -dy {
                err -= dy;
                x += sx;
            }
            if e2 < dx {
                err += dx;
                y += sy;
            }
        }
    }

    fn draw_text(&mut self, font: &Font, string: &str, x: i32, y: i32, size: f32, text_alignment: TextAlignment, color: Color, clip: Clip) {
        let font = font.0.as_scaled(font.0.pt_to_px_scale(size).unwrap());

        // Games position text expecting ink to start at `y`, like the original WIPI
        // bitmap fonts whose glyphs fill their cell. Our TTF leaves a gap between the
        // cell top and the tallest ink (e.g. Korean syllables), so anchor the baseline
        // to a reference glyph's ink top instead of the em box.
        let ink_ascent = font
            .outline_glyph(font.scaled_glyph('가'))
            .map(|g| -g.px_bounds().min.y)
            .unwrap_or_else(|| font.ascent());

        let total_width = string.chars().map(|c| font.h_advance(font.scaled_glyph(c).id)).sum::<f32>();
        let x = match text_alignment {
            TextAlignment::Left => x,
            TextAlignment::Center => x - (total_width / 2.0) as i32,
            TextAlignment::Right => x - total_width as i32,
        };

        let mut position = 0.0;
        for c in string.chars() {
            if c.is_control() {
                continue;
            }

            let glyph = font.scaled_glyph(c);
            let h_advance = font.h_advance(glyph.id);

            if let Some(outlined_glyph) = font.outline_glyph(glyph) {
                outlined_glyph.draw(|glyph_x: u32, glyph_y, c| {
                    let bounds = outlined_glyph.px_bounds();
                    let px = x + (glyph_x as f32 + bounds.min.x + position) as i32;
                    let py = y + (glyph_y as f32 + bounds.min.y + ink_ascent) as i32;
                    if px < clip.x || px >= clip.x + clip.width as i32 || py < clip.y || py >= clip.y + clip.height as i32 {
                        return;
                    }
                    self.blend_pixel(
                        px,
                        py,
                        Color {
                            a: (c * 255.0) as u8,
                            r: color.r,
                            g: color.g,
                            b: color.b,
                        },
                    )
                });
            }

            position += h_advance;
        }
    }

    fn draw_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color, clip: Clip) {
        if w == 0 || h == 0 {
            return;
        }

        // degenerate rect is a line; also avoids plotting pixels twice, which would
        // cancel out in xor mode
        if w == 1 || h == 1 {
            return self.fill_rect(x, y, w, h, color, clip);
        }

        let width = self.image_buffer.width();
        let height = self.image_buffer.height();
        let right = x as i64 + w as i64 - 1;
        let bottom = y as i64 + h as i64 - 1;

        for px in clamp_span(x, w, width) {
            self.plot(px, y, color, &clip);
            if bottom < height as i64 {
                self.plot(px, bottom as i32, color, &clip);
            }
        }

        let py_start = (y as i64 + 1).max(0);
        let py_end = bottom.min(height as i64);
        for py in py_start..py_end {
            self.plot(x, py as i32, color, &clip);
            if right < width as i64 {
                self.plot(right as i32, py as i32, color, &clip);
            }
        }
    }

    fn draw_arc(&mut self, x: i32, y: i32, w: u32, h: u32, start_angle: i32, arc_angle: i32, color: Color, clip: Clip) {
        if w == 0 || h == 0 {
            return;
        }

        let a = (w as f32 - 1.0) / 2.0;
        let b = (h as f32 - 1.0) / 2.0;
        let cx = x as f32 + a;
        let cy = y as f32 + b;

        self.stroke_arc(cx, cy, a, b, start_angle as f32, arc_angle as f32, color, &clip);
    }

    fn draw_round_rect(&mut self, x: i32, y: i32, w: u32, h: u32, arc_width: u32, arc_height: u32, color: Color, clip: Clip) {
        if w == 0 || h == 0 {
            return;
        }
        if arc_width == 0 || arc_height == 0 {
            return self.draw_rect(x, y, w, h, color, clip);
        }

        let rx = (arc_width.min(w) as f32 / 2.0).max(0.5);
        let ry = (arc_height.min(h) as f32 / 2.0).max(0.5);
        let rxi = rx.round() as i64;
        let ryi = ry.round() as i64;

        let width = self.image_buffer.width() as i64;
        let height = self.image_buffer.height() as i64;
        let left = x as i64;
        let right = x as i64 + w as i64 - 1;
        let top = y as i64;
        let bottom = y as i64 + h as i64 - 1;

        let px_start = (left + rxi).max(0);
        let px_end = (right - rxi + 1).min(width);
        for px in px_start..px_end {
            if (0..height).contains(&top) {
                self.plot(px as i32, top as i32, color, &clip);
            }
            if (0..height).contains(&bottom) {
                self.plot(px as i32, bottom as i32, color, &clip);
            }
        }

        let py_start = (top + ryi).max(0);
        let py_end = (bottom - ryi + 1).min(height);
        for py in py_start..py_end {
            if (0..width).contains(&left) {
                self.plot(left as i32, py as i32, color, &clip);
            }
            if (0..width).contains(&right) {
                self.plot(right as i32, py as i32, color, &clip);
            }
        }

        self.stroke_arc(right as f32 - rx, top as f32 + ry, rx, ry, 0.0, 90.0, color, &clip);
        self.stroke_arc(left as f32 + rx, top as f32 + ry, rx, ry, 90.0, 90.0, color, &clip);
        self.stroke_arc(left as f32 + rx, bottom as f32 - ry, rx, ry, 180.0, 90.0, color, &clip);
        self.stroke_arc(right as f32 - rx, bottom as f32 - ry, rx, ry, 270.0, 90.0, color, &clip);
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color, clip: Clip) {
        if self.xor_mode || self.alpha < 255 {
            for py in clamp_span(y, h, self.image_buffer.height()) {
                for px in clamp_span(x, w, self.image_buffer.width()) {
                    self.plot(px, py, color, &clip);
                }
            }
            return;
        }

        // such a fill replaces what it covers, so each row is written whole
        let area = clip.intersect(&Clip { x, y, width: w, height: h });
        let columns = clamp_span(area.x, area.width, self.image_buffer.width());
        if columns.is_empty() {
            return;
        }
        let colors = vec![color; columns.len()];
        for py in clamp_span(area.y, area.height, self.image_buffer.height()) {
            self.image_buffer.put_pixels(columns.start, py, colors.len() as u32, &colors);
        }
    }

    fn fill_arc(&mut self, x: i32, y: i32, w: u32, h: u32, start_angle: i32, arc_angle: i32, color: Color, clip: Clip) {
        if w == 0 || h == 0 {
            return;
        }

        let a = (w as f32 - 1.0) / 2.0;
        let b = (h as f32 - 1.0) / 2.0;
        let cx = x as f32 + a;
        let cy = y as f32 + b;
        let da = a.max(0.5);
        let db = b.max(0.5);
        let start = start_angle as f32;
        let sweep = arc_angle as f32;

        for py in clamp_span(y, h, self.image_buffer.height()) {
            for px in clamp_span(x, w, self.image_buffer.width()) {
                let nx = (px as f32 - cx) / da;
                let ny = (py as f32 - cy) / db;
                if nx * nx + ny * ny > 1.0 {
                    continue;
                }
                if !point_in_sweep(px as f32, py as f32, cx, cy, start, sweep) {
                    continue;
                }
                self.plot(px, py, color, &clip);
            }
        }
    }

    fn fill_round_rect(&mut self, x: i32, y: i32, w: u32, h: u32, arc_width: u32, arc_height: u32, color: Color, clip: Clip) {
        if w == 0 || h == 0 {
            return;
        }
        if arc_width == 0 || arc_height == 0 {
            return self.fill_rect(x, y, w, h, color, clip);
        }

        let rx = (arc_width.min(w) as f32 / 2.0).max(0.5);
        let ry = (arc_height.min(h) as f32 / 2.0).max(0.5);

        let left_center = x as f32 + rx;
        let right_center = (x as i64 + w as i64 - 1) as f32 - rx;
        let top_center = y as f32 + ry;
        let bottom_center = (y as i64 + h as i64 - 1) as f32 - ry;

        for py in clamp_span(y, h, self.image_buffer.height()) {
            let cy = if (py as f32) < top_center {
                top_center
            } else if (py as f32) > bottom_center {
                bottom_center
            } else {
                py as f32
            };
            for px in clamp_span(x, w, self.image_buffer.width()) {
                let cx = if (px as f32) < left_center {
                    left_center
                } else if (px as f32) > right_center {
                    right_center
                } else {
                    px as f32
                };

                let nx = (px as f32 - cx) / rx;
                let ny = (py as f32 - cy) / ry;
                if nx * nx + ny * ny <= 1.0 {
                    self.plot(px, py, color, &clip);
                }
            }
        }
    }

    fn invert_rect(&mut self, x: i32, y: i32, w: u32, h: u32, clip: Clip) {
        let image_width = self.image_buffer.width() as i64;
        let image_height = self.image_buffer.height() as i64;
        let x_start = (x as i64).max(clip.x as i64).max(0);
        let y_start = (y as i64).max(clip.y as i64).max(0);
        let x_end = (x as i64 + w as i64).min(clip.x as i64 + clip.width as i64).min(image_width);
        let y_end = (y as i64 + h as i64).min(clip.y as i64 + clip.height as i64).min(image_height);

        if x_start >= x_end || y_start >= y_end {
            return;
        }

        for py in y_start..y_end {
            for px in x_start..x_end {
                let color = self.image_buffer.get_pixel(px as i32, py as i32);
                self.image_buffer.put_pixel(
                    px as i32,
                    py as i32,
                    Color {
                        a: color.a,
                        r: !color.r,
                        g: !color.g,
                        b: !color.b,
                    },
                );
            }
        }
    }

    fn put_pixel(&mut self, x: i32, y: i32, color: Color, clip: Clip) {
        self.plot(x, y, color, &clip);
    }
}

#[derive(Clone, Copy)]
pub struct Clip {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Clip {
    pub fn intersect(&self, other: &Clip) -> Clip {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let width = (self.x as i64 + self.width as i64).min(other.x as i64 + other.width as i64) - x as i64;
        let height = (self.y as i64 + self.height as i64).min(other.y as i64 + other.height as i64) - y as i64;

        Clip {
            x,
            y,
            width: width.clamp(0, u32::MAX as i64) as _,
            height: height.clamp(0, u32::MAX as i64) as _,
        }
    }
}

/// BMP has no alpha channel, so WIPI packages flag transparency in the file header:
/// `bfReserved1 == 1` marks the image as keyed and the low byte of `biClrImportant` holds the
/// palette index of the key color (Com2us's `Annunciator.bmp`, in 28 KTF and 2 LGT titles, carries
/// 304 for index 48, the pink its icon corners are drawn in). Returns the key as RGB, or `None`
/// when the image is opaque.
fn bmp_color_key(data: &[u8]) -> Option<[u8; 3]> {
    const FILE_HEADER_SIZE: usize = 14;

    if data.len() < FILE_HEADER_SIZE + 40 || data[0] != b'B' || data[1] != b'M' {
        return None;
    }

    let u16_at = |offset: usize| u16::from_le_bytes([data[offset], data[offset + 1]]);
    let u32_at = |offset: usize| u32::from_le_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]]) as usize;

    if u16_at(6) != 1 {
        return None;
    }

    let info_header_size = u32_at(FILE_HEADER_SIZE);
    let bit_count = u16_at(FILE_HEADER_SIZE + 14);
    let key_index = u32_at(FILE_HEADER_SIZE + 36) & 0xff;
    if bit_count > 8 {
        return None; // key index only addresses a palette
    }

    let palette_start = FILE_HEADER_SIZE + info_header_size;
    let palette_end = u32_at(10);
    let palette_len = palette_end.checked_sub(palette_start)? / 4;
    if key_index >= palette_len {
        return None;
    }

    let entry = palette_start + key_index * 4;
    if entry + 3 > data.len() {
        return None;
    }

    Some([data[entry + 2], data[entry + 1], data[entry]]) // stored BGRA
}

pub fn decode_image(data: &[u8]) -> Result<Box<dyn Image>> {
    extern crate std; // XXX

    use std::io::Cursor;

    if data.starts_with(b"LBMP") {
        return decode_lbmp(data);
    }

    // WIPI indexed BMPs mark transparency in bfReserved1 and biClrImportant (0x100 | index).
    if data.len() >= 54
        && data.starts_with(b"BM")
        && data[6..10] == [1, 0, 0, 0]
        && data[14..18] == [40, 0, 0, 0]
        && data[28..30] == [8, 0]
        && data[51..54] == [1, 0, 0]
    {
        let mut decoder = BmpDecoder::new(Cursor::new(data)).map_err(|error| WieError::FatalError(error.to_string()))?;
        let palette = decoder
            .get_palette()
            .ok_or_else(|| WieError::FatalError("Indexed BMP palette missing".into()))?
            .to_vec();
        decoder.set_indexed_color(true);
        let indices = DynamicImage::from_decoder(decoder)
            .map_err(|error| WieError::FatalError(error.to_string()))?
            .into_luma8();
        let pixels = indices
            .pixels()
            .map(|pixel| {
                let index = pixel.0[0];
                let [r, g, b] = palette[index as usize];
                u32::from_le_bytes([b, g, r, if index == data[50] { 0 } else { 255 }])
            })
            .collect();
        return Ok(Box::new(VecImageBuffer::<ArgbPixel>::from_raw(indices.width(), indices.height(), pixels)));
    }
    let color_key = bmp_color_key(data);

    let image = ImageReader::new(Cursor::new(&data))
        .with_guessed_format()
        .map_err(|x| WieError::FatalError(x.to_string()))?
        .decode()
        .map_err(|x| WieError::FatalError(x.to_string()))?;
    let rgba = image.into_rgba8();

    let data = rgba
        .pixels()
        .flat_map(|x| {
            let alpha = if color_key == Some([x.0[0], x.0[1], x.0[2]]) { 0 } else { x.0[3] };
            [x.0[2], x.0[1], x.0[0], alpha]
        })
        .collect::<Vec<_>>();

    Ok(Box::new(VecImageBuffer::<ArgbPixel>::from_raw(
        rgba.width(),
        rgba.height(),
        pod_collect_to_vec(&data),
    )) as Box<_>)
}

pub fn encode_bmp(image: &dyn Image) -> Result<Vec<u8>> {
    let rgb = image
        .colors()
        .into_iter()
        .flat_map(|color| [color.r, color.g, color.b])
        .collect::<Vec<_>>();
    let mut encoded = Vec::new();
    BmpEncoder::new(&mut encoded)
        .encode(&rgb, image.width(), image.height(), ExtendedColorType::Rgb8)
        .map_err(|error| WieError::FatalError(error.to_string()))?;

    Ok(encoded)
}

/// Encodes one region of an image, which has to lie inside it (callers clip first), as [`encode_bmp`].
pub fn encode_bmp_region(image: &dyn Image, x: u32, y: u32, width: u32, height: u32) -> Result<Vec<u8>> {
    let mut region = VecImageBuffer::<ArgbPixel>::new(width, height);
    for row in 0..height {
        for column in 0..width {
            region.put_pixel(column as i32, row as i32, image.get_pixel((x + column) as i32, (y + row) as i32));
        }
    }

    encode_bmp(&region)
}

pub fn encode_png(image: &dyn Image) -> Result<Vec<u8>> {
    extern crate std;

    let rgba = image
        .colors()
        .into_iter()
        .flat_map(|color| [color.r, color.g, color.b, color.a])
        .collect::<Vec<_>>();
    let mut encoded = Vec::new();
    PngEncoder::new(&mut encoded)
        .write_image(&rgba, image.width(), image.height(), ExtendedColorType::Rgba8)
        .map_err(|x| WieError::FatalError(x.to_string()))?;

    Ok(encoded)
}

pub fn string_width(font: &Font, string: &str, pt_size: f32) -> f32 {
    let font = font.0.as_scaled(font.0.pt_to_px_scale(pt_size).unwrap());

    string.chars().map(|c| font.h_advance(font.scaled_glyph(c).id)).sum::<f32>()
}

#[cfg(test)]
mod tests {
    use alloc::{borrow::Cow, sync::Arc, vec, vec::Vec};
    use spin::Mutex;

    use crate::canvas::{Clip, Image, ImageBuffer, ImageBufferCanvas};

    use super::{ArgbPixel, Canvas, Color, Font, Rgb332Pixel, TextAlignment, VecImageBuffer, string_width};

    const FONT_DATA: &[u8] = include_bytes!("../../assets/neodgm.ttf");

    fn full_clip(size: u32) -> Clip {
        Clip {
            x: 0,
            y: 0,
            width: size,
            height: size,
        }
    }

    const WHITE: Color = Color {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };

    const BACKGROUND: Color = Color {
        a: 255,
        r: 0x12,
        g: 0x34,
        b: 0x56,
    };

    const XOR_COLOR: Color = Color {
        a: 255,
        r: 0xf0,
        g: 0x0f,
        b: 0xaa,
    };

    fn is_set(image: &impl Image, x: i32, y: i32) -> bool {
        let c = image.get_pixel(x, y);
        c.r != 0 || c.g != 0 || c.b != 0
    }

    fn assert_color(image: &dyn Image, x: i32, y: i32, expected: Color) {
        let actual = image.get_pixel(x, y);
        assert_eq!((actual.a, actual.r, actual.g, actual.b), (expected.a, expected.r, expected.g, expected.b));
    }

    #[derive(Clone)]
    struct SharedImageBuffer {
        width: u32,
        height: u32,
        pixels: Arc<Mutex<Vec<Color>>>,
    }

    impl SharedImageBuffer {
        fn new(width: u32, pixels: Vec<Color>) -> Self {
            Self {
                width,
                height: pixels.len() as u32 / width,
                pixels: Arc::new(Mutex::new(pixels)),
            }
        }
    }

    impl Image for SharedImageBuffer {
        fn width(&self) -> u32 {
            self.width
        }

        fn height(&self) -> u32 {
            self.height
        }

        fn bytes_per_pixel(&self) -> u32 {
            4
        }

        fn get_pixel(&self, x: i32, y: i32) -> Color {
            self.pixels.lock()[(y as u32 * self.width + x as u32) as usize]
        }

        fn raw(&self) -> Cow<'_, [u8]> {
            Cow::Owned(Vec::new())
        }

        fn colors(&self) -> Vec<Color> {
            self.pixels.lock().clone()
        }
    }

    impl ImageBuffer for SharedImageBuffer {
        fn put_pixel(&mut self, x: i32, y: i32, color: Color) {
            self.pixels.lock()[(y as u32 * self.width + x as u32) as usize] = color;
        }

        fn put_pixels(&mut self, x: i32, y: i32, width: u32, colors: &[Color]) {
            for (index, color) in colors.iter().enumerate() {
                self.put_pixel(x + index as i32 % width as i32, y + index as i32 / width as i32, *color);
            }
        }

        fn xor_pixel(&mut self, x: i32, y: i32, color: Color) {
            let mut pixels = self.pixels.lock();
            let pixel = &mut pixels[(y as u32 * self.width + x as u32) as usize];
            pixel.r ^= color.r;
            pixel.g ^= color.g;
            pixel.b ^= color.b;
            pixel.a = 255;
        }
    }

    #[test]
    fn test_xor_mode_fill_rect_toggles_pixels() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(4, 4));

        canvas.fill_rect(0, 0, 4, 4, BACKGROUND, full_clip(4));
        canvas.set_xor_mode(true);
        canvas.fill_rect(1, 1, 2, 2, XOR_COLOR, full_clip(4));

        assert_color(
            canvas.image(),
            1,
            1,
            Color {
                a: 255,
                r: BACKGROUND.r ^ XOR_COLOR.r,
                g: BACKGROUND.g ^ XOR_COLOR.g,
                b: BACKGROUND.b ^ XOR_COLOR.b,
            },
        );
        assert_color(canvas.image(), 0, 0, BACKGROUND);

        canvas.fill_rect(1, 1, 2, 2, XOR_COLOR, full_clip(4));

        assert_color(canvas.image(), 1, 1, BACKGROUND);
    }

    #[test]
    fn test_alpha_blends_what_is_drawn() {
        let clip = Clip {
            x: 0,
            y: 0,
            width: 3,
            height: 1,
        };
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(3, 1));
        let black = Color { r: 0, g: 0, b: 0, a: 255 };
        let white = Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
        canvas.fill_rect(0, 0, 3, 1, black, clip);

        for (x, alpha) in [(0, 0), (1, 128), (2, 255)] {
            canvas.set_alpha(alpha);
            canvas.fill_rect(x, 0, 1, 1, white, clip);
        }

        let levels = (0..3).map(|x| canvas.get_pixel(x, 0).unwrap().r).collect::<Vec<_>>();
        assert_eq!(levels, [0, 128, 255]);

        // a drawn row blends each of its pixels by the alpha of that pixel
        let source = VecImageBuffer::<ArgbPixel>::from_raw(3, 1, vec![0x00ffffff, 0x80ffffff, 0xffffffff]);
        canvas.fill_rect(0, 0, 3, 1, black, clip);
        canvas.draw(0, 0, 3, 1, &source, 0, 0, clip);

        let levels = (0..3).map(|x| canvas.get_pixel(x, 0).unwrap().r).collect::<Vec<_>>();
        assert_eq!(levels, [0, 128, 255]);
    }

    #[test]
    fn test_xor_mode_transparent_source_is_noop() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(1, 1));
        canvas.fill_rect(0, 0, 1, 1, BACKGROUND, full_clip(1));
        canvas.set_xor_mode(true);

        let src = VecImageBuffer::<ArgbPixel>::from_raw(1, 1, vec![0x00ff0000]);
        canvas.draw(0, 0, 1, 1, &src, 0, 0, full_clip(1));

        assert_color(canvas.image(), 0, 0, BACKGROUND);
    }

    #[test]
    fn test_xor_mode_rgb332_toggles_native_pixel() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<Rgb332Pixel>::new(1, 1));
        let background = Color { a: 255, r: 0, g: 0, b: 0 };
        let source = Color { a: 255, r: 19, g: 0, b: 0 };

        canvas.fill_rect(0, 0, 1, 1, background, full_clip(1));
        canvas.set_xor_mode(true);
        canvas.fill_rect(0, 0, 1, 1, source, full_clip(1));
        canvas.fill_rect(0, 0, 1, 1, source, full_clip(1));

        assert_color(canvas.image(), 0, 0, background);
    }

    #[test]
    fn test_copy_area_respects_clip() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(4, 1));
        let red = Color { a: 255, r: 255, g: 0, b: 0 };
        let green = Color { a: 255, r: 0, g: 255, b: 0 };
        let blue = Color { a: 255, r: 0, g: 0, b: 255 };
        let black = Color { a: 255, r: 0, g: 0, b: 0 };
        let clip = Clip {
            x: 2,
            y: 0,
            width: 1,
            height: 1,
        };

        canvas.put_pixel(0, 0, red, full_clip(4));
        canvas.put_pixel(1, 0, green, full_clip(4));
        canvas.put_pixel(2, 0, blue, full_clip(4));
        canvas.put_pixel(3, 0, black, full_clip(4));

        canvas.copy_area(1, 0, 0, 0, 3, 1, clip);

        assert_color(canvas.image(), 0, 0, red);
        assert_color(canvas.image(), 1, 0, green);
        assert_color(canvas.image(), 2, 0, green);
        assert_color(canvas.image(), 3, 0, black);
    }

    #[test]
    fn test_draw_preserves_sources_for_overlapping_copy_and_xor() {
        let red = Color { a: 255, r: 255, g: 0, b: 0 };
        let green = Color { a: 255, r: 0, g: 255, b: 0 };
        let blue = Color { a: 255, r: 0, g: 0, b: 255 };
        let black = Color { a: 255, r: 0, g: 0, b: 0 };

        let shared = SharedImageBuffer::new(4, vec![red, green, blue, black]);
        let source = shared.clone();
        let mut canvas = ImageBufferCanvas::new(shared);
        canvas.draw(1, 0, 3, 1, &source, 0, 0, full_clip(4));

        assert_color(canvas.image(), 0, 0, red);
        assert_color(canvas.image(), 1, 0, red);
        assert_color(canvas.image(), 2, 0, green);
        assert_color(canvas.image(), 3, 0, blue);

        let shared = SharedImageBuffer::new(4, vec![red, green, blue, black]);
        let source = shared.clone();
        let mut canvas = ImageBufferCanvas::new(shared);
        canvas.set_xor_mode(true);
        canvas.draw(1, 0, 3, 1, &source, 0, 0, full_clip(4));

        assert_color(canvas.image(), 0, 0, red);
        assert_color(
            canvas.image(),
            1,
            0,
            Color {
                a: 255,
                r: 255,
                g: 255,
                b: 0,
            },
        );
        assert_color(
            canvas.image(),
            2,
            0,
            Color {
                a: 255,
                r: 0,
                g: 255,
                b: 255,
            },
        );
        assert_color(canvas.image(), 3, 0, blue);

        let shared = SharedImageBuffer::new(4, vec![red, green, blue, black]);
        let source = shared.clone();
        let mut canvas = ImageBufferCanvas::new(shared);
        canvas.draw(0, 0, 3, 1, &source, 1, 0, full_clip(4));

        assert_color(canvas.image(), 0, 0, green);
        assert_color(canvas.image(), 1, 0, blue);
        assert_color(canvas.image(), 2, 0, black);
        assert_color(canvas.image(), 3, 0, black);

        let shared = SharedImageBuffer::new(2, vec![red, green, blue, black, green, red]);
        let source = shared.clone();
        let mut canvas = ImageBufferCanvas::new(shared);
        canvas.draw(
            0,
            1,
            2,
            2,
            &source,
            0,
            0,
            Clip {
                x: 0,
                y: 0,
                width: 2,
                height: 3,
            },
        );

        assert_color(canvas.image(), 0, 0, red);
        assert_color(canvas.image(), 1, 0, green);
        assert_color(canvas.image(), 0, 1, red);
        assert_color(canvas.image(), 1, 1, green);
        assert_color(canvas.image(), 0, 2, blue);
        assert_color(canvas.image(), 1, 2, black);
    }

    #[test]
    fn test_pixel_operations_respect_clip_and_invert_the_selected_area() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(3, 1));
        let clip = Clip {
            x: 1,
            y: 0,
            width: 1,
            height: 1,
        };

        canvas.put_pixel(0, 0, BACKGROUND, clip);
        assert_color(canvas.image(), 0, 0, Color { a: 0, r: 0, g: 0, b: 0 });

        canvas.put_pixel(1, 0, BACKGROUND, clip);
        assert_color(canvas.image(), 1, 0, BACKGROUND);
        assert_eq!(canvas.get_pixel(1, 0).map(|color| (color.r, color.g, color.b)), Some((0x12, 0x34, 0x56)));
        assert!(canvas.get_pixel(3, 0).is_none());

        canvas.invert_rect(0, 0, 3, 1, clip);
        assert_color(
            canvas.image(),
            1,
            0,
            Color {
                a: 255,
                r: !BACKGROUND.r,
                g: !BACKGROUND.g,
                b: !BACKGROUND.b,
            },
        );
        assert_color(canvas.image(), 2, 0, Color { a: 0, r: 0, g: 0, b: 0 });
    }

    #[test]
    fn test_invert_rect_preserves_alpha() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(3, 1));
        for (x, alpha) in [0, 128, 255].into_iter().enumerate() {
            canvas.put_pixel(
                x as i32,
                0,
                Color {
                    a: alpha,
                    r: 0x12,
                    g: 0x34,
                    b: 0x56,
                },
                full_clip(3),
            );
        }

        canvas.invert_rect(0, 0, 3, 1, full_clip(3));

        for (x, alpha) in [0, 128, 255].into_iter().enumerate() {
            assert_color(
                canvas.image(),
                x as i32,
                0,
                Color {
                    a: alpha,
                    r: !0x12,
                    g: !0x34,
                    b: !0x56,
                },
            );
        }
    }

    #[test]
    fn test_fill_arc_quadrant() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(32, 32));
        // 0..90 deg sweeps from 3 o'clock CCW to 12 o'clock => upper-right quadrant
        canvas.fill_arc(0, 0, 32, 32, 0, 90, WHITE, full_clip(32));
        let image = canvas.into_inner();

        assert!(is_set(&image, 24, 8), "upper-right quadrant should be filled");
        assert!(!is_set(&image, 8, 8), "upper-left quadrant should be empty");
        assert!(!is_set(&image, 8, 24), "lower-left quadrant should be empty");
        assert!(!is_set(&image, 24, 24), "lower-right quadrant should be empty");
    }

    #[test]
    fn test_fill_arc_negative_sweep_is_clockwise() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(32, 32));
        // 0..-90 deg sweeps CW from 3 o'clock to 6 o'clock => lower-right quadrant
        canvas.fill_arc(0, 0, 32, 32, 0, -90, WHITE, full_clip(32));
        let image = canvas.into_inner();

        assert!(is_set(&image, 24, 24), "lower-right quadrant should be filled");
        assert!(!is_set(&image, 24, 8), "upper-right quadrant should be empty");
    }

    #[test]
    fn test_draw_arc_endpoint() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(32, 32));
        canvas.draw_arc(0, 0, 32, 32, 0, 360, WHITE, full_clip(32));
        let image = canvas.into_inner();

        // bounding box 32x32 => center (15.5, 15.5), radius 15.5; nominal endpoints round to:
        assert!(is_set(&image, 31, 16), "3 o'clock (0 deg) point");
        assert!(is_set(&image, 16, 0), "12 o'clock (90 deg) point");
        assert!(is_set(&image, 0, 16), "9 o'clock (180 deg) point");
        assert!(is_set(&image, 16, 31), "6 o'clock (270 deg) point");
        assert!(!is_set(&image, 16, 16), "arc outline must not fill the interior");
    }

    #[test]
    fn test_draw_round_rect_outline() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(32, 32));
        canvas.draw_round_rect(0, 0, 32, 32, 16, 16, WHITE, full_clip(32));
        let image = canvas.into_inner();

        assert!(is_set(&image, 16, 0), "top straight edge");
        assert!(is_set(&image, 16, 31), "bottom straight edge");
        assert!(is_set(&image, 0, 16), "left straight edge");
        assert!(is_set(&image, 31, 16), "right straight edge");
        assert!(!is_set(&image, 0, 0), "rounded corner cut away");
        assert!(!is_set(&image, 16, 16), "outline must not fill the interior");
    }

    #[test]
    fn test_fill_arc_degenerate_width() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(8, 8));
        canvas.fill_arc(3, 0, 1, 8, 0, 360, WHITE, full_clip(8));
        let image = canvas.into_inner();

        for y in 0..8 {
            assert!(is_set(&image, 3, y), "degenerate 1px-wide column should be fully filled (y={y})");
        }
    }

    #[test]
    fn test_fill_round_rect_corners_empty() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(32, 32));
        canvas.fill_round_rect(0, 0, 32, 32, 16, 16, WHITE, full_clip(32));
        let image = canvas.into_inner();

        assert!(is_set(&image, 16, 16), "center should be filled");
        assert!(is_set(&image, 16, 0), "straight top edge should be filled");
        assert!(!is_set(&image, 0, 0), "rounded corner should be empty");
        assert!(!is_set(&image, 31, 0), "rounded corner should be empty");
    }

    #[test]
    fn test_clip_intersect_disjoint_is_empty() {
        let a = Clip {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        };
        let b = Clip {
            x: 20,
            y: 20,
            width: 5,
            height: 5,
        };

        let result = a.intersect(&b);

        assert_eq!(result.width, 0);
        assert_eq!(result.height, 0);
    }

    #[test]
    fn test_clip_intersect_extreme_values_no_overflow() {
        let a = Clip {
            x: 1,
            y: 1,
            width: u32::MAX,
            height: u32::MAX,
        };
        let b = Clip {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        };

        let result = a.intersect(&b);

        assert_eq!(result.x, 1);
        assert_eq!(result.y, 1);
        assert_eq!(result.width, 9);
        assert_eq!(result.height, 9);
    }

    #[test]
    fn test_draw_rect_clips_edges_independently() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(32, 32));
        let clip = Clip {
            x: 0,
            y: 16,
            width: 32,
            height: 16,
        };
        canvas.draw_rect(4, 4, 10, 20, WHITE, clip);
        let image = canvas.into_inner();

        assert!(is_set(&image, 4, 23), "bottom edge inside clip should be drawn");
        assert!(is_set(&image, 8, 23), "bottom edge interior pixels inside clip should be drawn");
        assert!(is_set(&image, 13, 23), "bottom edge inside clip should be drawn");
        assert!(!is_set(&image, 4, 4), "top edge outside clip must not be drawn");
        assert!(!is_set(&image, 4, 15), "vertical edges above clip must not be drawn");
        assert!(is_set(&image, 4, 16), "left edge inside clip should be drawn");
        assert!(is_set(&image, 13, 20), "right edge inside clip should be drawn");
        assert!(!is_set(&image, 5, 20), "rect interior must not be filled");
    }

    #[test]
    fn test_draw_line_includes_endpoint() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(10, 10));
        canvas.draw_line(1, 1, 5, 5, WHITE, full_clip(10));
        let image = canvas.into_inner();

        assert!(is_set(&image, 1, 1), "start point should be drawn");
        assert!(is_set(&image, 5, 5), "end point should be drawn");
    }

    #[test]
    fn test_draw_line_extreme_coordinates() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(10, 10));
        canvas.draw_line(-2_000_000_000, 5, 2_000_000_000, 5, WHITE, full_clip(10));
        let image = canvas.into_inner();

        for x in 0..10 {
            assert!(is_set(&image, x, 5), "visible span of extreme line should be drawn (x={x})");
        }
    }

    #[test]
    fn test_extreme_dimensions_terminate() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(10, 10));

        // must complete quickly and draw only the visible portion, whatever the guest passes
        canvas.draw_rect(0, 0, u32::MAX, u32::MAX, WHITE, full_clip(10));
        canvas.fill_rect(-5, -5, u32::MAX, u32::MAX, WHITE, full_clip(10));
        canvas.draw_rect(2, 2, 0x8000_0000, 5, WHITE, full_clip(10));
        canvas.fill_arc(0, 0, u32::MAX, u32::MAX, 0, 360, WHITE, full_clip(10));
        canvas.fill_round_rect(0, 0, u32::MAX, u32::MAX, 4, 4, WHITE, full_clip(10));
        canvas.draw_round_rect(-100, -100, u32::MAX, u32::MAX, 4, 4, WHITE, full_clip(10));
        canvas.draw_arc(0, 0, u32::MAX, u32::MAX, 0, 360, WHITE, full_clip(10));
        canvas.draw(
            -2_000_000_000,
            -2_000_000_000,
            u32::MAX,
            u32::MAX,
            &VecImageBuffer::<ArgbPixel>::new(4, 4),
            0,
            0,
            full_clip(10),
        );

        let image = canvas.into_inner();
        assert!(is_set(&image, 0, 0), "full-coverage fill must reach the visible area");
    }

    #[test]
    fn test_draw_rect_edges_visible_when_partially_offscreen() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(10, 10));

        // right/bottom edges far offscreen: only top and left edges are visible
        canvas.draw_rect(2, 2, 1_000_000, 1_000_000, WHITE, full_clip(10));
        let image = canvas.into_inner();

        assert!(is_set(&image, 5, 2), "top edge should be drawn");
        assert!(is_set(&image, 2, 5), "left edge should be drawn");
        assert!(!is_set(&image, 5, 5), "interior must stay empty");
    }

    #[test]
    fn test_draw_rect_xor_toggles_corners_once() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(8, 8));
        canvas.fill_rect(0, 0, 8, 8, BACKGROUND, full_clip(8));
        canvas.set_xor_mode(true);
        canvas.draw_rect(1, 1, 4, 4, XOR_COLOR, full_clip(8));

        let toggled = Color {
            a: 255,
            r: BACKGROUND.r ^ XOR_COLOR.r,
            g: BACKGROUND.g ^ XOR_COLOR.g,
            b: BACKGROUND.b ^ XOR_COLOR.b,
        };
        assert_color(canvas.image(), 1, 1, toggled);
        assert_color(canvas.image(), 4, 4, toggled);
        assert_color(canvas.image(), 2, 1, toggled);
        assert_color(canvas.image(), 1, 2, toggled);
    }

    #[test]
    fn test_draw_line_respects_clip() {
        let clip = Clip {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(10, 10));
        canvas.draw_line(6, 6, 9, 9, WHITE, clip);
        let image = canvas.into_inner();

        for i in 6..10 {
            assert!(!is_set(&image, i, i), "line outside clip must not be drawn ({i},{i})");
        }

        let clip = Clip {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(10, 10));
        canvas.draw_line(0, 0, 9, 9, WHITE, clip);
        let image = canvas.into_inner();

        assert!(is_set(&image, 2, 2), "part of the line inside clip should be drawn");
        assert!(!is_set(&image, 5, 5), "part of the line outside clip must not be drawn");
    }

    #[test]
    fn test_draw_line_single_point() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(10, 10));
        canvas.draw_line(3, 3, 3, 3, WHITE, full_clip(10));
        let image = canvas.into_inner();

        assert!(is_set(&image, 3, 3));
    }

    /// An 8-bit 2x1 BMP whose second pixel is palette index 1, keyed by `bfReserved1 = 1` and the
    /// given `biClrImportant`.
    fn keyed_bmp(clr_important: u32) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(b"BM");
        data.extend_from_slice(&(14 + 40 + 256 * 4 + 4u32).to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&(14 + 40 + 256 * 4u32).to_le_bytes());
        data.extend_from_slice(&40u32.to_le_bytes());
        data.extend_from_slice(&2i32.to_le_bytes());
        data.extend_from_slice(&1i32.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&8u16.to_le_bytes());
        data.extend_from_slice(&[0; 16]);
        data.extend_from_slice(&256u32.to_le_bytes());
        data.extend_from_slice(&clr_important.to_le_bytes());
        for index in 0..256u32 {
            data.extend_from_slice(&[index as u8, 0, 0xff, 0]);
        }
        data.extend_from_slice(&[0, 1, 0, 0]);
        data
    }

    #[test]
    fn test_bmp_key_index_is_the_low_byte() -> wie_util::Result<()> {
        for clr_important in [1, 0x101] {
            let image = super::decode_image(&keyed_bmp(clr_important))?;
            assert_eq!(image.get_pixel(0, 0).a, 0xff, "{clr_important:#x}: index 0 is opaque");
            assert_eq!(image.get_pixel(1, 0).a, 0, "{clr_important:#x}: index 1 is the key");
        }

        Ok(())
    }

    #[test]
    fn test_arc_respects_clip() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(32, 32));
        let clip = Clip {
            x: 0,
            y: 0,
            width: 16,
            height: 32,
        };
        canvas.fill_arc(0, 0, 32, 32, 0, 360, WHITE, clip);
        let image = canvas.into_inner();

        assert!(is_set(&image, 8, 16), "inside clip should be filled");
        assert!(!is_set(&image, 0, 0), "corner should be outside the ellipse");
        assert!(!is_set(&image, 24, 16), "outside clip must not be filled");
    }

    fn raster_hash(font: &Font) -> u64 {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(64, 32));
        canvas.draw_text(
            font,
            "A가",
            2,
            2,
            10.0,
            TextAlignment::Left,
            WHITE,
            Clip {
                x: 0,
                y: 0,
                width: 64,
                height: 32,
            },
        );
        let image = canvas.into_inner();
        let mut hash = 0xcbf29ce484222325u64;
        for y in 0..image.height() as i32 {
            for x in 0..image.width() as i32 {
                let color = image.get_pixel(x, y);
                for byte in [color.a, color.r, color.g, color.b] {
                    hash ^= byte as u64;
                    hash = hash.wrapping_mul(0x100000001b3);
                }
            }
        }
        hash
    }

    #[test]
    fn injected_font_preserves_metrics_and_rasterization() {
        let static_font = Font::try_from_static(FONT_DATA).unwrap();
        let owned_font = Font::try_from_vec(FONT_DATA.to_vec()).unwrap();

        for font in [&static_font, &owned_font] {
            assert_eq!(string_width(font, "Hello, WIE!", 10.0), 73.333336);
            assert_eq!(string_width(font, "가나다", 10.0), 40.0);
            assert_eq!(raster_hash(font), 0x1026f6f7ab03dc46);
        }
    }

    #[test]
    fn injected_font_respects_empty_clip() {
        let font = Font::try_from_static(FONT_DATA).unwrap();
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(30, 20));
        canvas.draw_text(
            &font,
            "A",
            2,
            2,
            10.0,
            TextAlignment::Left,
            WHITE,
            Clip {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
        );
        let image = canvas.into_inner();

        for y in 0..image.height() as i32 {
            for x in 0..image.width() as i32 {
                let color = image.get_pixel(x, y);
                assert_eq!([color.a, color.r, color.g, color.b], [0; 4]);
            }
        }
    }
}
