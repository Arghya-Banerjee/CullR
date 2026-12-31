//! Painter-based controls shared by the workspace chrome and rails.

use std::ops::RangeInclusive;

use cullr_core::ViewMode;
use egui::{
    Align2, Color32, FontId, Key, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, WidgetType, pos2, vec2,
};

use crate::theme;

pub(crate) fn surface(p: &Painter, rect: Rect, radius: u8, fill: Color32, border: Color32) {
    let dpi = p.ctx().pixels_per_point();
    let snap = |point: Pos2| pos2((point.x * dpi).round() / dpi, (point.y * dpi).round() / dpi);
    let rect = Rect::from_min_max(snap(rect.min), snap(rect.max));
    p.rect_filled(rect, radius, fill);
    p.rect_stroke(
        rect,
        radius,
        Stroke::new(dpi.recip(), border),
        StrokeKind::Inside,
    );
}

pub(crate) fn bottom_rule(ui: &Ui, bounds: Rect) {
    horizontal_rule(ui, bounds.bottom(), false, bounds, theme::HAIRLINE);
}

pub(crate) fn top_rule(ui: &Ui, bounds: Rect) {
    horizontal_rule(ui, bounds.top(), true, bounds, theme::HAIRLINE);
}

pub(crate) fn horizontal_rule(ui: &Ui, y: f32, inside_top: bool, bounds: Rect, color: Color32) {
    let dpi = ui.ctx().pixels_per_point();
    let offset = if inside_top { 0.5 } else { -0.5 };
    let y = ((y * dpi).round() + offset) / dpi;
    ui.painter()
        .hline(bounds.x_range(), y, Stroke::new(dpi.recip(), color));
}

pub(crate) fn vertical_rule(ui: &Ui, x: f32, inside_left: bool, bounds: Rect, color: Color32) {
    let dpi = ui.ctx().pixels_per_point();
    let offset = if inside_left { 0.5 } else { -0.5 };
    let x = ((x * dpi).round() + offset) / dpi;
    ui.painter()
        .vline(x, bounds.y_range(), Stroke::new(dpi.recip(), color));
}

/// Appearance of a button painted on the surrounding panel.
#[derive(Clone, Copy)]
pub(crate) enum IconButtonStyle {
    Standard,
    Ghost,
    Panel(bool),
    Auto(bool),
}

/// Optional action next to a collapsible section.
pub(crate) struct HeaderAction {
    pub(crate) icon: crate::icons::Icon,
    pub(crate) label: &'static str,
}

/// State returned by the section header for this frame.
pub(crate) struct SectionHeader {
    pub(crate) open: bool,
    pub(crate) action: bool,
}

/// Paints the shared full-width uppercase section and persists disclosure state.
pub(crate) fn section_header(
    ui: &mut Ui,
    title: &str,
    default_open: bool,
    action: Option<HeaderAction>,
) -> SectionHeader {
    let (open, [action]) = header(ui, title, 26.0, None, default_open, [action]);
    SectionHeader { open, action }
}

/// Paints a section header with two independent action buttons in left-to-right order.
pub(crate) fn section_header_with_actions(
    ui: &mut Ui,
    title: &str,
    actions: [HeaderAction; 2],
) -> (bool, [bool; 2]) {
    header(ui, title, 26.0, None, true, actions.map(Some))
}

/// Paints a nested section at a slightly smaller height.
pub(crate) fn subgroup_header(
    ui: &mut Ui,
    title: &str,
    icon: crate::icons::Icon,
    action: Option<HeaderAction>,
) -> SectionHeader {
    let (open, [action]) = header(ui, title, 24.0, Some(icon), true, [action]);
    SectionHeader { open, action }
}

fn header<const N: usize>(
    ui: &mut Ui,
    title: &str,
    height: f32,
    icon: Option<crate::icons::Icon>,
    default_open: bool,
    actions: [Option<HeaderAction>; N],
) -> (bool, [bool; N]) {
    use crate::icons;

    let (_, bounds) = ui.allocate_space(vec2(ui.available_width(), height));
    let id = ui.make_persistent_id(("section", title));
    let action_slot = 24.0;
    let right = bounds.right() - action_slot * actions.iter().flatten().count() as f32;
    let body = Rect::from_min_max(bounds.min, pos2(right, bounds.bottom()));
    let response = ui.interact(body, id, Sense::click());
    // Checking a pointer click reads egui input through the same context lock.
    let clicked = response.clicked();
    let open = ui.ctx().data_mut(|data| {
        let open = data.get_persisted::<bool>(id).unwrap_or(default_open);
        if clicked {
            data.insert_persisted(id, !open);
            !open
        } else {
            open
        }
    });
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), open, title));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(body, 5, theme::HOVER);
    }
    let chevron: icons::Icon = if open {
        icons::draw_chevron_down
    } else {
        icons::draw_chevron_right
    };
    chevron(
        ui.painter(),
        icon_rect(pos2(body.left() + 7.0, body.center().y), 11.0),
        theme::SECTION,
    );
    let mut left = body.left() + 17.0;
    if let Some(icon) = icon {
        icon(
            ui.painter(),
            icon_rect(pos2(left + 7.0, body.center().y), 14.0),
            theme::SECTION,
        );
        left += 20.0;
    }
    let text = Rect::from_min_max(pos2(left, body.top()), body.max);
    let font = theme::semibold(if icon.is_some() { 12.0 } else { 11.0 });
    paint_text(ui.painter(), text, title, font, theme::SECTION);
    let mut left = right;
    let clicked = actions.map(|action| {
        action.is_some_and(|action| {
            let rect = Rect::from_min_size(pos2(left, bounds.top()), vec2(action_slot, height));
            left += action_slot;
            icon_button_at(
                ui,
                rect,
                action.icon,
                "",
                action.label,
                IconButtonStyle::Ghost,
            )
            .on_hover_text(action.label)
            .clicked()
        })
    });
    (open, clicked)
}

/// Fits a square icon to the requested center.
pub(crate) fn icon_rect(center: Pos2, size: f32) -> Rect {
    Rect::from_center_size(center, vec2(size, size))
}

/// Paints a single line using the same vertical midpoint as neighboring icons.
pub(crate) fn paint_text(
    painter: &Painter,
    bounds: Rect,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap.max_width = bounds.width().max(0.0);
    job.wrap.max_rows = 1;
    let painter = painter.with_clip_rect(bounds);
    let galley = painter.layout_job(job);
    let pos = Align2::LEFT_CENTER
        .align_size_within_rect(galley.size(), bounds)
        .min;
    painter.galley(pos, galley, color);
}

/// Paints a 14-point icon and label on a shared midpoint.
pub(crate) fn icon_label_row(
    ui: &mut Ui,
    rect: Rect,
    icon: crate::icons::Icon,
    label: &str,
    color: Color32,
) {
    let x = rect.left() + 6.0;
    icon(
        ui.painter(),
        icon_rect(pos2(x + 7.0, rect.center().y), 14.0),
        color,
    );
    let text = Rect::from_min_max(pos2(x + 20.0, rect.top()), rect.max);
    paint_text(ui.painter(), text, label, FontId::proportional(12.5), color);
}

/// Allocates an icon button with an exact logical size.
pub(crate) fn icon_button(
    ui: &mut Ui,
    size: egui::Vec2,
    icon: crate::icons::Icon,
    accessible: &str,
) -> Response {
    let (_, rect) = ui.allocate_space(size);
    icon_button_at(ui, rect, icon, "", accessible, IconButtonStyle::Ghost)
}

/// Paints and registers a button in an explicitly positioned shell rect.
pub(crate) fn icon_button_at(
    ui: &mut Ui,
    rect: Rect,
    icon: crate::icons::Icon,
    label: &str,
    accessible: &str,
    style: IconButtonStyle,
) -> Response {
    let response = ui.interact(rect, ui.next_auto_id(), Sense::click());
    ui.skip_ahead_auto_ids(1);
    let active = matches!(
        style,
        IconButtonStyle::Panel(true) | IconButtonStyle::Auto(true)
    );
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), active, accessible)
    });
    let hover = response.hovered() || response.has_focus();
    let (fill, border, color, radius) = match style {
        IconButtonStyle::Standard => (
            if hover {
                theme::HEADER_HOVER
            } else {
                theme::ACTION_CONTROL
            },
            theme::FOLDER_BUTTON_BORDER,
            theme::PRIMARY,
            6,
        ),
        IconButtonStyle::Auto(true) => (theme::AUTO_WELL, theme::PICK_BORDER, theme::BODY, 6),
        IconButtonStyle::Auto(false) => (
            theme::ACTION_CONTROL,
            theme::ACTION_BORDER,
            theme::UNFLAG,
            6,
        ),
        IconButtonStyle::Panel(true) => (
            theme::PANEL_ACTIVE,
            theme::PANEL_BORDER,
            theme::PANEL_ICON,
            5,
        ),
        IconButtonStyle::Ghost | IconButtonStyle::Panel(false) => (
            if hover {
                theme::ACTION_CONTROL
            } else {
                egui::Color32::TRANSPARENT
            },
            egui::Color32::TRANSPARENT,
            if hover { theme::BODY } else { theme::MUTED },
            5,
        ),
    };
    let painter = ui.painter().with_clip_rect(rect);
    surface(&painter, rect, radius, fill, border);
    if label.is_empty() {
        icon(&painter, icon_rect(rect.center(), 14.0), color);
    } else {
        let galley = painter.layout_no_wrap(label.to_owned(), theme::semibold(13.0), color);
        let auto = matches!(style, IconButtonStyle::Auto(_));
        let icon_width = if auto && !active {
            0.0
        } else if auto {
            18.0
        } else {
            20.0
        };
        let x = rect.center().x - (galley.size().x + icon_width) / 2.0;
        let y = rect.center().y - galley.size().y / 2.0;
        let text_x = if auto {
            if active {
                icon(
                    &painter,
                    icon_rect(pos2(x + galley.size().x + 12.0, rect.center().y), 12.0),
                    theme::PICK,
                );
            }
            x
        } else {
            icon(
                &painter,
                icon_rect(pos2(x + 7.0, rect.center().y), 14.0),
                color,
            );
            x + icon_width
        };
        painter.galley(pos2(text_x, y), galley, color);
    }
    response
}

/// Paints a semantic keycap and its label on the same centerline.
pub(crate) fn keycap_action_button(
    ui: &mut Ui,
    response: &Response,
    rect: Rect,
    key: Option<&str>,
    label: &str,
    tint: [Color32; 3],
    active: bool,
) {
    let [ink, well, border] = tint;
    let fill = if response.hovered() {
        theme::HOVER
    } else if active {
        well
    } else {
        theme::ACTION_CONTROL
    };
    let outline = if active || response.has_focus() {
        border
    } else {
        theme::ACTION_BORDER
    };
    let painter = ui.painter().with_clip_rect(rect);
    surface(&painter, rect, 6, fill, outline);
    if let Some(key) = key {
        let center = if label.is_empty() {
            rect.center()
        } else {
            rect.left_center() + vec2(17.0, 0.0)
        };
        surface(&painter, icon_rect(center, 18.0), 4, well, border);
        painter.text(
            center,
            Align2::CENTER_CENTER,
            key,
            theme::semibold(11.0),
            ink,
        );
    }
    if !label.is_empty() {
        let x = rect.left() + if key.is_some() { 32.0 } else { 8.0 };
        paint_text(
            &painter,
            Rect::from_min_max(pos2(x, rect.top()), rect.max),
            label,
            theme::semibold(12.5),
            theme::BODY,
        );
    }
}

/// Draws a scroll area with dark handles while retaining the content's normal widget colors.
pub(crate) fn scroll<R>(ui: &mut Ui, area: egui::ScrollArea, body: impl FnOnce(&mut Ui) -> R) -> R {
    let style = ui.style().clone();
    ui.scope(|ui| {
        theme::scrollbars(ui, false);
        area.show(ui, |ui| {
            ui.set_style(style);
            body(ui)
        })
        .inner
    })
    .inner
}

/// Scrolls sidebar content while drawing the thumb in the divider gutter.
pub(crate) fn sidebar_scroll(
    ui: &mut Ui,
    id: &'static str,
    body: Rect,
    track: Rect,
    content: impl FnOnce(&mut Ui),
) {
    let output = ui
        .scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(body));
            egui::ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, content)
        })
        .inner;
    let max_offset = output.content_size.y - output.inner_rect.height();
    if max_offset <= 0.0 || track.height() <= 0.0 {
        return;
    }

    let height = (track.height() * output.inner_rect.height() / output.content_size.y)
        .clamp(20.0_f32.min(track.height()), track.height());
    let travel = track.height() - height;
    if travel <= 0.0 {
        return;
    }

    let mut state = output.state;
    let response = ui.interact(track, ui.id().with(id), Sense::click_and_drag());
    let fraction = if response.dragged() {
        state.offset.y / max_offset + response.drag_delta().y / travel
    } else if response.clicked() {
        response
            .interact_pointer_pos()
            .map_or(state.offset.y / max_offset, |pointer| {
                (pointer.y - track.top() - height / 2.0) / travel
            })
    } else {
        state.offset.y / max_offset
    }
    .clamp(0.0, 1.0);
    if response.dragged() || response.clicked() {
        state.offset.y = fraction * max_offset;
        state.store(ui.ctx(), output.id);
        ui.ctx().request_repaint();
    }

    let thumb = Rect::from_min_size(
        track.min + vec2(0.0, fraction * travel),
        vec2(track.width(), height),
    );
    let color = if response.is_pointer_button_down_on() {
        theme::SCROLL_ACTIVE
    } else if response.hovered() {
        theme::SCROLL_HOVER
    } else {
        theme::SCROLL_IDLE
    };
    ui.painter().rect_filled(thumb, 2, color);
}

pub(crate) fn segment(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    mode: ViewMode,
    active: bool,
) -> Response {
    let response = ui.interact(rect, ui.next_auto_id(), Sense::click());
    ui.skip_ahead_auto_ids(1);
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), active, label)
    });
    let painter = ui.painter().with_clip_rect(rect);
    if active {
        surface(&painter, rect, 5, theme::MODE_ACTIVE, theme::MODE_BORDER);
    } else if response.hovered() || response.has_focus() {
        painter.rect_filled(rect, 5, theme::MODE_HOVER);
    }
    let color = if active {
        theme::PRIMARY
    } else {
        theme::MODE_LABEL
    };
    let font = if active {
        theme::semibold(13.0)
    } else {
        FontId::proportional(13.0)
    };
    let galley = painter.layout_no_wrap(label.to_owned(), font, color);
    let left = rect.center().x - (galley.size().x + 20.0) / 2.0;
    let icon = pos2(left + 7.0, rect.center().y);
    let text = pos2(left + 20.0, rect.center().y - galley.size().y / 2.0);
    mode_icon(&painter, icon, mode, color);
    painter.galley(text, galley, color);
    response
}

fn mode_icon(painter: &Painter, center: Pos2, mode: ViewMode, color: Color32) {
    let draw: crate::icons::Icon = match mode {
        ViewMode::Grid => crate::icons::draw_grid_2x2,
        ViewMode::Loupe => crate::icons::draw_loupe,
        ViewMode::Compare => crate::icons::draw_compare_split,
        ViewMode::Survey => crate::icons::draw_survey,
    };
    draw(painter, icon_rect(center, 14.0), color);
}

pub(crate) fn dot(
    ui: &mut Ui,
    color: Color32,
    active: bool,
    diameter: f32,
    slot: f32,
    name: &str,
) -> Response {
    let size = vec2(slot, slot);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), active, name)
    });
    ui.painter()
        .circle_filled(rect.center(), diameter / 2.0, color);
    if active || response.hovered() || response.has_focus() {
        ui.painter().circle_stroke(
            rect.center(),
            diameter / 2.0 + 3.0,
            Stroke::new(if active { 2.0_f32 } else { 1.0 }, theme::WHITE),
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
        row.left_top() + vec2(77.0, 0.0),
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
    let knob = pos2(
        rail.left() + rail.width() * f32::from(next - min) / span.max(1.0),
        y,
    );
    let track = Rect::from_min_max(pos2(rail.left(), y - 2.0), pos2(rail.right(), y + 2.0));
    painter.rect_filled(track, 99, theme::CONTROL_BORDER);
    painter.rect_filled(
        Rect::from_min_max(track.min, pos2(knob.x, track.bottom())),
        99,
        if hovered {
            theme::ACCENT_HOVER
        } else {
            theme::ACCENT
        },
    );
    painter.circle_filled(knob, 6.5, theme::WHITE);
    crate::icons::draw_image(
        painter,
        icon_rect(pos2(row.left() + 64.0, y), 10.0),
        theme::SECTION,
    );
    crate::icons::draw_image(
        painter,
        icon_rect(pos2(row.right() - 7.0, y), 15.0),
        theme::SECTION,
    );
}

#[cfg(test)]
mod tests {
    use egui::{
        CentralPanel, Context, Event, FontDefinitions, FontFamily, Modifiers, PointerButton, Pos2,
        RawInput, vec2,
    };

    use super::section_header;

    #[test]
    fn primary_click_toggles_section_header() {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        let fallback = fonts.families[&FontFamily::Proportional].clone();
        fonts
            .families
            .insert(crate::theme::semibold_family(), fallback);
        ctx.set_fonts(fonts);
        let mut target = Pos2::ZERO;
        let mut open = false;
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                target = ui.min_rect().min + vec2(8.0, 10.0);
                open = section_header(ui, "FOLDERS", true, None).open;
            });
        });
        assert!(open);

        for pressed in [true, false] {
            let input = RawInput {
                events: vec![
                    Event::PointerMoved(target),
                    Event::PointerButton {
                        pos: target,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
                ..RawInput::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    open = section_header(ui, "FOLDERS", true, None).open;
                });
            });
            assert_eq!(open, pressed);
        }
    }
}
