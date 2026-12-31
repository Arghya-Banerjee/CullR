//! Workspace geometry and pixel-based thumbnail bucket selection.

use cullr_core::ThumbBucket;

pub(crate) const CHROME_HEIGHT: f32 = 36.0;
pub(crate) const WORKSPACE_HEIGHT: f32 = 54.0;
pub(crate) const STATUS_HEIGHT: f32 = 26.0;
pub(crate) const TOOLBAR_HEIGHT: f32 = 42.0;
pub(crate) const DEFAULT_LEFT: u16 = 240;
pub(crate) const DEFAULT_RIGHT: u16 = 280;
pub(crate) const DEFAULT_FILMSTRIP: u16 = 84;

/// Leave space for the scroll thumb and the strip's vertical padding.
pub(crate) fn filmstrip_thumb_max(height: u16) -> u16 {
    height.saturating_sub(16).max(48)
}

#[derive(Default)]
pub(crate) struct Layout {
    pub(crate) focus: bool,
    pub(crate) reveal_filters: bool,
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
    fn filmstrip_defaults_and_resize_reset_agree() {
        let ui = cullr_core::Config::default().ui;
        assert_eq!(ui.left_rail_width, DEFAULT_LEFT);
        assert_eq!(ui.right_rail_width, DEFAULT_RIGHT);
        assert_eq!(ui.filmstrip_height, DEFAULT_FILMSTRIP);
        assert_eq!(ui.filmstrip_thumb_size, filmstrip_thumb_max(DEFAULT_FILMSTRIP));
        assert_eq!(filmstrip_thumb_max(76), 60);
        assert_eq!(filmstrip_thumb_max(240), 224);
    }

    #[test]
    fn accounts_for_device_scale() {
        assert_eq!(bucket(180.0, 1.0), ThumbBucket::S256);
        assert_eq!(bucket(180.0, 1.5), ThumbBucket::M512);
        assert_eq!(bucket(400.0, 2.0), ThumbBucket::L1024);
    }
}
