//! Workspace geometry and pixel-based thumbnail bucket selection.

use cullr_core::{ThumbBucket, UiConfig};

pub(crate) const CHROME_HEIGHT: f32 = 40.0;
pub(crate) const WORKSPACE_HEIGHT: f32 = 54.0;
pub(crate) const STATUS_HEIGHT: f32 = 28.0;
pub(crate) const TOOLBAR_HEIGHT: f32 = 44.0;
pub(crate) const DEFAULT_LEFT: u16 = 248;
pub(crate) const DEFAULT_RIGHT: u16 = 280;
pub(crate) const DEFAULT_FILMSTRIP: u16 = 88;

/// Leave space for the scroll thumb and the strip's vertical padding.
pub(crate) fn filmstrip_thumb_max(height: u16) -> u16 {
    height.saturating_sub(16).max(48)
}

#[derive(Default)]
pub(crate) struct Layout {
    pub(crate) focus: bool,
    pub(crate) columns: usize,
    pub(crate) last_active_scroll: Option<cullr_core::ImageId>,
}

/// A panel toggled from the titlebar.
#[derive(Clone, Copy)]
pub(crate) enum Panel {
    Left,
    Filmstrip,
    Right,
}

/// Effective panel visibility, including temporary focus mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct VisiblePanels {
    pub(crate) left: bool,
    pub(crate) filmstrip: bool,
    pub(crate) right: bool,
}

impl Layout {
    /// Reports exactly which panels will be mounted for this frame.
    pub(crate) fn visible_panels(&self, ui: &UiConfig) -> VisiblePanels {
        VisiblePanels {
            left: !self.focus && !ui.left_rail_collapsed,
            right: !self.focus && !ui.right_rail_collapsed,
            filmstrip: !ui.filmstrip_collapsed && !(self.focus && ui.focus_hides_filmstrip),
        }
    }

    /// Toggles one panel. An explicit click in focus mode keeps the other panels hidden.
    pub(crate) fn toggle_panel(&mut self, ui: &mut UiConfig, panel: Panel) {
        if self.focus {
            let visible = self.visible_panels(ui);
            ui.left_rail_collapsed = !visible.left;
            ui.right_rail_collapsed = !visible.right;
            ui.filmstrip_collapsed = !visible.filmstrip;
            self.focus = false;
        }
        let collapsed = match panel {
            Panel::Left => &mut ui.left_rail_collapsed,
            Panel::Filmstrip => &mut ui.filmstrip_collapsed,
            Panel::Right => &mut ui.right_rail_collapsed,
        };
        *collapsed = !*collapsed;
    }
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
    fn toggles_all_panels_independently_without_changing_sizes() {
        let mut layout = Layout::default();
        let mut ui = UiConfig::default();
        let widths = (ui.left_rail_width, ui.right_rail_width, ui.filmstrip_height);
        for panel in [Panel::Left, Panel::Filmstrip, Panel::Right] {
            layout.toggle_panel(&mut ui, panel);
        }
        assert_eq!(
            layout.visible_panels(&ui),
            VisiblePanels {
                left: false,
                filmstrip: false,
                right: false,
            }
        );
        layout.toggle_panel(&mut ui, Panel::Right);
        assert_eq!(
            layout.visible_panels(&ui),
            VisiblePanels {
                left: false,
                filmstrip: false,
                right: true,
            }
        );
        assert_eq!(
            widths,
            (ui.left_rail_width, ui.right_rail_width, ui.filmstrip_height)
        );
    }

    #[test]
    fn mounts_only_the_visible_panels_for_all_collapse_combinations() {
        let layout = Layout::default();
        for mask in 0..8_u8 {
            let ui = UiConfig {
                left_rail_collapsed: mask & 1 != 0,
                filmstrip_collapsed: mask & 2 != 0,
                right_rail_collapsed: mask & 4 != 0,
                ..Default::default()
            };
            let visible = layout.visible_panels(&ui);
            assert_eq!(visible.left, mask & 1 == 0);
            assert_eq!(visible.filmstrip, mask & 2 == 0);
            assert_eq!(visible.right, mask & 4 == 0);
        }
    }

    #[test]
    fn a_titlebar_toggle_in_focus_mode_restores_just_that_panel() {
        let mut layout = Layout {
            focus: true,
            ..Default::default()
        };
        let mut ui = UiConfig {
            focus_hides_filmstrip: true,
            ..Default::default()
        };
        layout.toggle_panel(&mut ui, Panel::Filmstrip);
        assert_eq!(
            layout.visible_panels(&ui),
            VisiblePanels {
                left: false,
                filmstrip: true,
                right: false,
            }
        );
    }

    #[test]
    fn filmstrip_defaults_and_resize_reset_agree() {
        let ui = cullr_core::Config::default().ui;
        assert_eq!(ui.left_rail_width, DEFAULT_LEFT);
        assert_eq!(ui.right_rail_width, DEFAULT_RIGHT);
        assert_eq!(ui.filmstrip_height, DEFAULT_FILMSTRIP);
        assert_eq!(
            ui.filmstrip_thumb_size,
            filmstrip_thumb_max(DEFAULT_FILMSTRIP)
        );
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
