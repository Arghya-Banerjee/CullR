//! Painter-based controls shared by the workspace chrome and rails.

use std::ops::RangeInclusive;

use cullr_core::ViewMode;
use egui::{
    Align2, Color32, FontId, Key, Painter, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, WidgetType, pos2, vec2,
};

use crate::theme;

pub(crate) fn surface(p: &Painter, rect: Rect, radius: u8, fill: Color32, border: Color32) {
    p.rect_filled(rect, radius, fill);
    p.rect_stroke(rect, radius, Stroke::new(1.0_f32, border), StrokeKind::Inside);
}

pub(crate) fn bottom_rule(ui: &Ui, bounds: Rect) {
    ui.painter().hline(bounds.x_range(), bounds.bottom() - 0.5, Stroke::new(1.0_f32, theme::HAIRLINE));
}

pub(crate) fn top_rule(ui: &Ui, bounds: Rect) {
    ui.painter().hline(bounds.x_range(), bounds.top() + 0.5, Stroke::new(1.0_f32, theme::HAIRLINE));
}

pub(crate) fn section(title: &str) -> RichText {
    RichText::new(title).size(11.5).strong().color(theme::SECTION)
}

pub(crate) fn segment(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    mode: Option<ViewMode>,
    active: bool,
) -> Response {
    let response = ui.interact(rect, ui.next_auto_id(), Sense::click());
    ui.skip_ahead_auto_ids(1);
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), active, label)
    });
    let painter = ui.painter();
    if active {
        surface(painter, rect, 5, theme::TRACK_BORDER, theme::ACTIVE_BORDER);
    } else if response.hovered() || response.has_focus() {
        painter.rect_filled(rect, 5, theme::HOVER);
    }
    let color = if active { theme::WHITE } else { theme::SECONDARY };
    let galley = painter.layout_no_wrap(label.to_owned(), FontId::proportional(12.5), color);
    let left = rect.center().x - (galley.size().x + 17.0) / 2.0;
    let icon = pos2(left + 5.5, rect.center().y);
    let text = pos2(left + 17.0, rect.center().y - galley.size().y / 2.0);
    mode_icon(painter, icon, mode, color);
    painter.galley(text, galley, color);
    response
}

fn mode_icon(painter: &Painter, center: Pos2, mode: Option<ViewMode>, color: Color32) {
    let stroke = Stroke::new(1.0_f32, color);
    let bounds = Rect::from_center_size(center, vec2(11.0, 10.0));
    match mode {
        Some(ViewMode::Grid | ViewMode::Compare) => {
            painter.rect_stroke(bounds, 1, stroke, StrokeKind::Inside);
            painter.line_segment([bounds.center_top(), bounds.center_bottom()], stroke);
            if mode == Some(ViewMode::Grid) {
                painter.line_segment([bounds.left_center(), bounds.right_center()], stroke);
            }
        }
        Some(ViewMode::Loupe) => {
            let lens = center - vec2(1.0, 1.0);
            painter.circle_stroke(lens, 3.5, stroke);
            painter.line_segment([lens + vec2(2.5, 2.5), lens + vec2(5.5, 5.5)], stroke);
        }
        None => {
            painter.line_segment([bounds.left_top(), bounds.right_top()], stroke);
            painter.line_segment([bounds.left_top(), center], stroke);
            painter.line_segment([bounds.right_top(), center], stroke);
            painter.line_segment([center, bounds.center_bottom()], stroke);
        }
    }
}

pub(crate) fn folder(painter: &Painter, center: Pos2) {
    let body = Rect::from_center_size(center + vec2(0.0, 1.0), vec2(13.0, 8.0));
    let stroke = Stroke::new(1.0_f32, theme::SECTION);
    painter.rect_stroke(body, 1, stroke, StrokeKind::Inside);
    painter.line_segment(
        [body.left_top() - vec2(0.0, 2.0), body.left_top() + vec2(5.0, -2.0)],
        stroke,
    );
}

pub(crate) const DOT_INSET: f32 = 8.0;

pub(crate) fn dot(
    ui: &mut Ui,
    color: Color32,
    active: bool,
    diameter: f32,
    name: &str,
) -> Response {
    let size = vec2(diameter + DOT_INSET, diameter + DOT_INSET);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), active, name)
    });
    ui.painter().circle_filled(rect.center(), diameter / 2.0, color);
    if active || response.hovered() || response.has_focus() {
        ui.painter().circle_stroke(
            rect.center(),
            diameter / 2.0 + 3.0,
            Stroke::new(if active { 2.0_f32 } else { 1.0 }, theme::PRIMARY),
        );
    }
    response.on_hover_text(name)
}

pub(crate) fn size_slider(
    ui: &mut Ui,
    value: &mut u16,
    range: RangeInclusive<u16>,
    step: u16,
    name: &str,
) {
    let size = vec2(ui.available_width(), 22.0);
    let (row, mut response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let rail = Rect::from_min_max(
        row.left_top() + vec2(60.0, 0.0),
        row.right_bottom() - vec2(24.0, 0.0),
    );
    let min = *range.start();
    let max = *range.end();
    let span = f32::from(max - min);
    let current = (*value).clamp(min, max);
    let near = |position: f32| {
        let fraction = ((position - rail.left()) / rail.width()).clamp(0.0, 1.0);
        let steps = (fraction * span / f32::from(step)).round() as u16;
        min.saturating_add(steps.saturating_mul(step)).min(max)
    };
    let mut next = current;
    if (response.clicked() || response.dragged())
        && let Some(pos) = response.interact_pointer_pos()
    {
        next = near(pos.x);
        response.request_focus();
    }
    if response.has_focus() {
        ui.input_mut(|input| {
            if input.consume_key(egui::Modifiers::NONE, Key::ArrowLeft) {
                next = current.saturating_sub(step).max(min);
            }
            if input.consume_key(egui::Modifiers::NONE, Key::ArrowRight) {
                next = current.saturating_add(step).min(max);
            }
        });
    }
    if next != current {
        *value = next;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Slider, ui.is_enabled(), name));
    let hovered = response.hovered() || response.has_focus();
    response.on_hover_text(format!("{name} thumbnail size · {next} px"));

    let painter = ui.painter();
    let y = row.center().y;
    painter.text(
        row.left_center(),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(11.0),
        theme::SECTION,
    );
    let knob = pos2(rail.left() + rail.width() * f32::from(next - min) / span.max(1.0), y);
    let track = Rect::from_min_max(pos2(rail.left(), y - 2.0), pos2(rail.right(), y + 2.0));
    painter.rect_filled(track, 99, theme::CONTROL_BORDER);
    painter.rect_filled(
        Rect::from_min_max(track.min, pos2(knob.x, track.bottom())),
        99,
        if hovered { theme::ACCENT_HOVER } else { theme::ACCENT },
    );
    painter.circle_filled(knob, 6.5, theme::WHITE);
    let icon = Rect::from_center_size(pos2(row.right() - 8.0, y), vec2(14.0, 10.5));
    let stroke = Stroke::new(1.0_f32, theme::SECTION);
    painter.rect_stroke(icon, 1, stroke, StrokeKind::Inside);
    painter.line_segment([icon.left_bottom() + vec2(2.0, -2.0), icon.center()], stroke);
}
