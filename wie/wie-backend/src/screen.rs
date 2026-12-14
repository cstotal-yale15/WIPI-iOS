use crate::canvas::{Clip, Image};

use wie_util::Result;

pub trait Screen: Send + Sync {
    fn resize(&self, width: u32, height: u32) -> Result<()>;
    fn request_redraw(&self) -> Result<()>;
    fn paint(&self, image: &dyn Image);
    /// Update an LCD rectangle from the same coordinates in `image`.
    /// Legacy hosts may fall back to presenting the entire source.
    fn paint_region(&self, image: &dyn Image, _region: Clip) { self.paint(image); }
    fn width(&self) -> u32;
    fn height(&self) -> u32;
}
