//! Flat, neutral-dark workspace palette and interaction style.

use egui::{Color32, Context, CornerRadius, FontId, Shadow, Stroke, TextStyle, vec2};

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

pub(crate) fn outlined_choice(text: egui::RichText, selected: bool) -> egui::Button<'static> {
    if selected {
        egui::Button::new(text.strong())
            .fill(ELEVATED)
            .stroke(Stroke::new(1.5_f32, PRIMARY))
    } else {
        egui::Button::new(text)
    }
}

pub(crate) fn apply(ctx: &Context) {
    ctx.style_mut(|style| {
        style.spacing.item_spacing = vec2(6.0, 5.0);
        style.spacing.button_padding = vec2(6.0, 3.0);
        style.spacing.interact_size.y = 22.0;
        for (role, size) in [
            (TextStyle::Small, 11.0),
            (TextStyle::Body, 13.0),
            (TextStyle::Button, 13.0),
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
        visuals.extreme_bg_color = MATTE;
        visuals.faint_bg_color = CHROME;
        visuals.selection.bg_fill = ELEVATED;
        visuals.selection.stroke = Stroke::new(1.0_f32, PRIMARY);
        let widgets = &mut visuals.widgets;
        for (widget, fill, border) in [
            (&mut widgets.noninteractive, PANEL, HAIRLINE),
            (&mut widgets.inactive, PANEL, HAIRLINE),
            (&mut widgets.hovered, ELEVATED, SECONDARY),
            (&mut widgets.active, ELEVATED, PRIMARY),
            (&mut widgets.open, ELEVATED, SECONDARY),
        ] {
            widget.corner_radius = CornerRadius::same(2);
            widget.expansion = 0.0;
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0_f32, border);
            widget.fg_stroke = Stroke::new(1.0_f32, PRIMARY);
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
