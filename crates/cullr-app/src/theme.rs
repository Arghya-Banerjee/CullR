//! Flat, cool-slate workspace palette and interaction style.

use egui::{Color32, Context, CornerRadius, FontId, Shadow, Stroke, TextStyle, vec2};

pub(crate) const MATTE: Color32 = Color32::from_rgb(0x0e, 0x11, 0x16);
pub(crate) const CHROME: Color32 = Color32::from_rgb(0x14, 0x17, 0x1d);
pub(crate) const PANEL: Color32 = Color32::from_rgb(0x16, 0x1a, 0x21);
pub(crate) const ELEVATED: Color32 = Color32::from_rgb(0x32, 0x3b, 0x49);
pub(crate) const HAIRLINE: Color32 = Color32::from_rgb(0x28, 0x30, 0x3d);
pub(crate) const PRIMARY: Color32 = Color32::from_rgb(0xf3, 0xf4, 0xf6);
pub(crate) const SECONDARY: Color32 = Color32::from_rgb(0xb0, 0xb8, 0xc4);
pub(crate) const RED: Color32 = Color32::from_rgb(0xef, 0x44, 0x44);
pub(crate) const YELLOW: Color32 = Color32::from_rgb(0xea, 0xb3, 0x08);
pub(crate) const GREEN: Color32 = Color32::from_rgb(0x22, 0xc5, 0x5e);
pub(crate) const BLUE: Color32 = Color32::from_rgb(0x3b, 0x82, 0xf6);
pub(crate) const PURPLE: Color32 = Color32::from_rgb(0xa8, 0x55, 0xf7);
pub(crate) const STATUS: Color32 = Color32::from_rgb(0x12, 0x15, 0x1b);
pub(crate) const INPUT: Color32 = Color32::from_rgb(0x10, 0x13, 0x19);
pub(crate) const CONTROL: Color32 = Color32::from_rgb(0x20, 0x26, 0x30);
pub(crate) const HOVER: Color32 = Color32::from_rgb(0x2a, 0x31, 0x3e);
pub(crate) const CONTROL_BORDER: Color32 = Color32::from_rgb(0x36, 0x41, 0x52);
pub(crate) const ACTIVE_BORDER: Color32 = Color32::from_rgb(0x47, 0x55, 0x69);
pub(crate) const ACCENT: Color32 = Color32::from_rgb(0xf2, 0x74, 0x1f);
pub(crate) const ACCENT_HOVER: Color32 = Color32::from_rgb(0xfb, 0x85, 0x32);
pub(crate) const MUTED: Color32 = Color32::from_rgb(0x7e, 0x8a, 0x9a);
pub(crate) const SECTION: Color32 = Color32::from_rgb(0x94, 0xa3, 0xb8);
pub(crate) const PICK: Color32 = Color32::from_rgb(0x34, 0xd3, 0x99);
pub(crate) const PICK_WELL: Color32 = Color32::from_rgb(0x16, 0x33, 0x22);
pub(crate) const PICK_BORDER: Color32 = Color32::from_rgb(0x23, 0x53, 0x36);
pub(crate) const REJECT: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);
pub(crate) const REJECT_WELL: Color32 = Color32::from_rgb(0x36, 0x19, 0x1c);
pub(crate) const REJECT_BORDER: Color32 = Color32::from_rgb(0x5c, 0x26, 0x2b);
pub(crate) const UNFLAG: Color32 = Color32::from_rgb(0x9c, 0xa3, 0xaf);
pub(crate) const UNFLAG_WELL: Color32 = Color32::from_rgb(0x24, 0x2a, 0x34);
pub(crate) const UNFLAG_BORDER: Color32 = Color32::from_rgb(0x35, 0x3d, 0x4b);
pub(crate) const STAR: Color32 = Color32::from_rgb(0xf5, 0x9e, 0x0b);
pub(crate) const SCROLL_HANDLE: Color32 = Color32::from_rgb(0x4b, 0x55, 0x63);
pub(crate) const STAR_OUTLINE: Color32 = SCROLL_HANDLE;

pub(crate) const TITLE: Color32 = Color32::from_rgb(0xf9, 0xfa, 0xfb);
pub(crate) const BODY: Color32 = Color32::from_rgb(0xe5, 0xe7, 0xeb);
pub(crate) const WHITE: Color32 = Color32::WHITE;
pub(crate) const TRACK_BORDER: Color32 = Color32::from_rgb(0x2e, 0x37, 0x46);
pub(crate) const FOLDER_BUTTON_BORDER: Color32 = Color32::from_rgb(0x3a, 0x46, 0x58);
pub(crate) const CHEVRON: Color32 = Color32::from_rgb(0x64, 0x74, 0x8b);
pub(crate) const CHART_RULE: Color32 = Color32::from_rgb(0x1e, 0x24, 0x2e);
pub(crate) const READOUT: Color32 = Color32::from_rgb(0x9c, 0xa8, 0xb8);
pub(crate) const FIELD_LABEL: Color32 = Color32::from_rgb(0x8a, 0x96, 0xa6);
pub(crate) const TOOL_RULE: Color32 = Color32::from_rgb(0x2a, 0x33, 0x42);
pub(crate) const STAR_HOVER: Color32 = Color32::from_rgb(0xff, 0xc1, 0x55);

pub(crate) const ACTION_CONTROL: Color32 = Color32::from_rgb(0x1f, 0x24, 0x2d);
pub(crate) const ACTION_BORDER: Color32 = Color32::from_rgb(0x31, 0x39, 0x46);
pub(crate) const AUTO_WELL: Color32 = Color32::from_rgb(0x15, 0x25, 0x1d);
pub(crate) const AUTO_BORDER: Color32 = Color32::from_rgb(0x26, 0x52, 0x39);
pub(crate) const PICK_KEY: Color32 = Color32::from_rgb(0x4a, 0xde, 0x80);

// Windows close-button hover convention.
pub(crate) const CLOSE_HOVER: Color32 = Color32::from_rgb(0xc4, 0x2b, 0x1c);

pub(crate) fn label(color: cullr_core::ColorLabel) -> Color32 {
    use cullr_core::ColorLabel::{Blue, Green, Purple, Red, Yellow};

    match color {
        Red => RED,
        Yellow => YELLOW,
        Green => GREEN,
        Blue => BLUE,
        Purple => PURPLE,
    }
}

pub(crate) fn outlined_choice(text: egui::RichText, selected: bool) -> egui::Button<'static> {
    if selected {
        egui::Button::new(text.strong())
            .fill(ELEVATED)
            .stroke(Stroke::new(1.0_f32, ACTIVE_BORDER))
    } else {
        egui::Button::new(text)
    }
}

pub(crate) fn apply(ctx: &Context) {
    ctx.style_mut(|style| {
        style.spacing.item_spacing = vec2(6.0, 5.0);
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        let scroll = &mut style.spacing.scroll;
        scroll.bar_width = 5.0;
        scroll.floating_width = 5.0;
        scroll.bar_inner_margin = 1.0;
        scroll.dormant_background_opacity = 0.0;
        scroll.active_background_opacity = 0.0;
        scroll.interact_background_opacity = 0.0;
        scroll.dormant_handle_opacity = 1.0;
        scroll.active_handle_opacity = 1.0;
        style.spacing.button_padding = vec2(6.0, 3.0);
        style.spacing.interact_size.y = 22.0;
        for (role, size) in [
            (TextStyle::Small, 11.0),
            (TextStyle::Body, 13.0),
            (TextStyle::Button, 12.5),
            (TextStyle::Heading, 16.0),
        ] {
            style.text_styles.insert(role, FontId::proportional(size));
        }
        style.animation_time = 0.0;
        let visuals = &mut style.visuals;
        visuals.dark_mode = true;
        visuals.panel_fill = PANEL;
        visuals.window_fill = PANEL;
        visuals.window_stroke = Stroke::new(1.0_f32, HAIRLINE);
        visuals.window_corner_radius = CornerRadius::ZERO;
        visuals.menu_corner_radius = CornerRadius::ZERO;
        visuals.window_shadow = Shadow::NONE;
        visuals.popup_shadow = Shadow::NONE;
        visuals.extreme_bg_color = INPUT;
        visuals.faint_bg_color = CHROME;
        visuals.selection.bg_fill = ELEVATED;
        visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
        let widgets = &mut visuals.widgets;
        for (widget, fill, border) in [
            (&mut widgets.noninteractive, PANEL, HAIRLINE),
            (&mut widgets.inactive, CONTROL, CONTROL_BORDER),
            (&mut widgets.hovered, HOVER, ACTIVE_BORDER),
            (&mut widgets.active, ELEVATED, ACCENT),
            (&mut widgets.open, ELEVATED, ACTIVE_BORDER),
        ] {
            widget.corner_radius = CornerRadius::same(6);
            widget.expansion = 0.0;
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0_f32, border);
            widget.fg_stroke = Stroke::new(1.0_f32, BODY);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_hover_focus_and_selection_visible_treatment() {
        let ctx = Context::default();
        apply(&ctx);
        let style = ctx.style();
        let widgets = &style.visuals.widgets;
        assert_ne!(widgets.inactive.weak_bg_fill, widgets.hovered.weak_bg_fill);
        assert_ne!(widgets.hovered.bg_stroke, widgets.active.bg_stroke);
        assert_ne!(widgets.inactive.bg_fill, style.visuals.selection.bg_fill);
    }
}
