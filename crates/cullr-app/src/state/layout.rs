//! Workspace geometry and pixel-based thumbnail bucket selection.

use cullr_core::ThumbBucket;

pub(crate) const CHROME_HEIGHT: f32 = 38.0;
pub(crate) const STATUS_HEIGHT: f32 = 22.0;
pub(crate) const TOOLBAR_HEIGHT: f32 = 30.0;
pub(crate) const DEFAULT_LEFT: u16 = 230;
pub(crate) const DEFAULT_RIGHT: u16 = 275;
pub(crate) const DEFAULT_FILMSTRIP: u16 = 108;

#[derive(Default)]
pub(crate) struct Layout {
    pub(crate) focus: bool,
    pub(crate) columns: usize,
    pub(crate) last_active_scroll: Option<cullr_core::ImageId>,
}

pub(crate) fn bucket(points: f32, pixels_per_point: f32) -> ThumbBucket {
    let px = points * pixels_per_point;
    if px <= 256.0 {
        ThumbBucket::S256
    } else if px <= 512.0 {
        ThumbBucket::M512
    } else {
        ThumbBucket::L1024
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_for_device_scale() {
        assert_eq!(bucket(180.0, 1.0), ThumbBucket::S256);
        assert_eq!(bucket(180.0, 1.5), ThumbBucket::M512);
        assert_eq!(bucket(400.0, 2.0), ThumbBucket::L1024);
    }
}
