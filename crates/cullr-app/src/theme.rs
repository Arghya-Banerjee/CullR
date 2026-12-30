//! Flat, neutral-dark workspace palette and interaction style.

use egui::{Color32, Context, CornerRadius, Shadow, Stroke, vec2};

pub(crate) const MATTE: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
pub(crate) const CHROME: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
pub(crate) const PANEL: Color32 = Color32::from_rgb(0x1d, 0x1d, 0x1d);
pub(crate) const ELEVATED: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
pub(crate) const HAIRLINE: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x2c);
pub(crate) const PRIMARY: Color32 = Color32::from_rgb(0xe4, 0xe4, 0xe4);
pub(crate) const SECONDARY: Color32 = Color32::from_rgb(0x9a, 0x9a, 0x9a);
pub(crate) const RED: Color32 = Color32::from_rgb(0xd1, 0x43, 0x43);
pub(crate) const YELLOW: Color32 = Color32::from_rgb(0xd4, 0xa9, 0x26);
pub(crate) const GREEN: Color32 = Color32::from_rgb(0x3d, 0xa3, 0x5d);
pub(crate) const BLUE: Color32 = Color32::from_rgb(0x3a, 0x7b, 0xd5);
pub(crate) const PURPLE: Color32 = Color32::from_rgb(0x8f, 0x5c, 0xc9);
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

pub(crate) fn apply(ctx: &Context) {
    ctx.style_mut(|style| {
        style.spacing.item_spacing = vec2(6.0, 4.0);
        style.spacing.button_padding = vec2(6.0, 3.0);
        style.spacing.interact_size.y = 22.0;
        style.animation_time = 0.0;
        let visuals = &mut style.visuals;
        visuals.dark_mode = true;
        visuals.override_text_color = Some(PRIMARY);
        visuals.panel_fill = PANEL;
        visuals.window_fill = PANEL;
        visuals.window_stroke = Stroke::new(1.0_f32, HAIRLINE);
        visuals.window_corner_radius = CornerRadius::ZERO;
        visuals.menu_corner_radius = CornerRadius::ZERO;
        visuals.window_shadow = Shadow::NONE;
        visuals.popup_shadow = Shadow::NONE;
        visuals.extreme_bg_color = MATTE;
        visuals.faint_bg_color = CHROME;
        visuals.selection.bg_fill = ELEVATED;
        visuals.selection.stroke = Stroke::new(1.0_f32, PRIMARY);
        for widget in [
            &mut visuals.widgets.noninteractive,
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.corner_radius = CornerRadius::same(2);
            widget.bg_fill = ELEVATED;
            widget.weak_bg_fill = ELEVATED;
            widget.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
            widget.fg_stroke = Stroke::new(1.0_f32, PRIMARY);
            widget.expansion = 0.0;
        }
    });
}
