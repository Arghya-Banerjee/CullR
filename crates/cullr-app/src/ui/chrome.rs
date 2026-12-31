//! Custom title bar and undecorated-window resize edges.

use cullr_core::ViewMode;
use egui::viewport::ResizeDirection;
use egui::{
    Align, Align2, Context, CursorIcon, FontId, Frame, Id, Layout, Margin, Order, Pos2, Rect,
    RichText, Sense, Stroke, TextEdit, TopBottomPanel, ViewportCommand, pos2, vec2,
};

use crate::{
    state::layout::{CHROME_HEIGHT, DEFAULT_FILMSTRIP, DEFAULT_LEFT, DEFAULT_RIGHT},
    theme,
};

pub(crate) struct Chrome {
    pub(crate) open: bool,
    pub(crate) mode: ViewMode,
    pub(crate) search_changed: bool,
}

pub(crate) fn title(
    ctx: &Context,
    icon: Option<&egui::TextureHandle>,
    mode: ViewMode,
    search: &mut String,
    focus_search: bool,
) -> Chrome {
    let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
    TopBottomPanel::top("chrome")
        .exact_height(CHROME_HEIGHT)
        .frame(Frame::NONE.fill(theme::CHROME))
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            ui.painter().line_segment(
                [rect.left_bottom(), rect.right_bottom()],
                Stroke::new(1.0_f32, theme::HAIRLINE),
            );
            ui.horizontal_centered(|ui| {
                ui.add_space(12.0);
                if let Some(icon) = icon {
                    ui.image((icon.id(), vec2(25.0, 25.0)));
                }
                ui.label(RichText::new("CullR").size(20.0).strong());
                ui.separator();
                ui.add_space(8.0);
                let open = ui
                    .add_sized(
                        vec2(112.0, 26.0),
                        egui::Button::new(RichText::new("Open Folder…").size(14.0)),
                    )
                    .clicked();
                let leading_width = rect.width() - ui.available_width();
                ui.add_space((rect.width() * 0.26 - leading_width).max(12.0));
                let chosen = Frame::NONE
                    .fill(theme::PANEL)
                    .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                    .inner_margin(Margin::same(2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let mut chosen = mode;
                            for (value, name) in [
                                (ViewMode::Grid, "Grid"),
                                (ViewMode::Loupe, "Loupe"),
                                (ViewMode::Compare, "Compare"),
                            ] {
                                let chosen_mode = mode == value;
                                let text = RichText::new(name).size(15.0).color(if chosen_mode {
                                    theme::PRIMARY
                                } else {
                                    theme::SECONDARY
                                });
                                let button = egui::Button::new(text);
                                let button = if chosen_mode {
                                    button.fill(theme::ELEVATED)
                                } else {
                                    button.frame(false)
                                };
                                if ui.add_sized(vec2(74.0, 25.0), button).clicked() {
                                    chosen = value;
                                }
                            }
                            chosen
                        })
                        .inner
                    })
                    .inner;

                ui.add_space(12.0);
                let id = Id::new("photo_search");
                // Leave room for the window buttons and a draggable title-bar region.
                let search_limit = (ui.available_width() - 216.0).max(150.0);
                let search_width = (rect.width() * 0.28).clamp(150.0, 480.0).min(search_limit);
                let query = ui
                    .add(
                        TextEdit::singleline(search)
                            .id(id)
                            .hint_text("Search photos…")
                            .font(FontId::proportional(14.0))
                            .margin(Margin {
                                left: 24,
                                ..Margin::symmetric(6, 4)
                            })
                            .desired_width(search_width),
                    )
                    .on_hover_text("Search file names, titles, captions, and keywords");
                let lens = pos2(query.rect.left() + 10.0, query.rect.center().y - 1.0);
                let stroke = Stroke::new(1.0_f32, theme::SECONDARY);
                ui.painter().circle_stroke(lens, 3.5, stroke);
                ui.painter()
                    .line_segment([lens + vec2(2.5, 2.5), lens + vec2(5.5, 5.5)], stroke);
                if focus_search {
                    query.request_focus();
                }
                ui.allocate_ui_with_layout(
                    ui.available_size(),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if button(ui, "Close", "×", true) {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        let (label, icon) = if maximized {
                            ("Restore", "❐")
                        } else {
                            ("Maximize", "□")
                        };
                        if button(ui, label, icon, false) {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                        }
                        if button(ui, "Minimize", "−", false) {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }

                        let (_, drag) =
                            ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                        if drag.double_clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                        } else if drag.drag_started() {
                            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        }
                    },
                );
                Chrome {
                    open,
                    mode: chosen,
                    search_changed: query.changed(),
                }
            })
            .inner
        })
        .inner
}

fn button(ui: &mut egui::Ui, label: &str, icon: &str, danger: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(46.0, CHROME_HEIGHT), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(
            rect,
            0.0,
            if danger {
                theme::CLOSE_HOVER
            } else {
                theme::ELEVATED
            },
        );
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(16.0),
        theme::PRIMARY,
    );
    response.on_hover_text(label).clicked()
}

pub(crate) fn resize_edges(ctx: &Context) {
    if ctx.input(|input| input.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let rect = ctx.content_rect();
    let w = 6.0;
    let left = rect.left();
    let right = rect.right();
    let top = rect.top();
    let bottom = rect.bottom();
    let edges = [
        (
            pos2(left + w, top),
            pos2(right - w, top + w),
            ResizeDirection::North,
            CursorIcon::ResizeVertical,
        ),
        (
            pos2(left + w, bottom - w),
            pos2(right - w, bottom),
            ResizeDirection::South,
            CursorIcon::ResizeVertical,
        ),
        (
            pos2(left, top + w),
            pos2(left + w, bottom - w),
            ResizeDirection::West,
            CursorIcon::ResizeHorizontal,
        ),
        (
            pos2(right - w, top + w),
            pos2(right, bottom - w),
            ResizeDirection::East,
            CursorIcon::ResizeHorizontal,
        ),
        (
            pos2(left, top),
            pos2(left + w, top + w),
            ResizeDirection::NorthWest,
            CursorIcon::ResizeNwSe,
        ),
        (
            pos2(right - w, top),
            pos2(right, top + w),
            ResizeDirection::NorthEast,
            CursorIcon::ResizeNeSw,
        ),
        (
            pos2(left, bottom - w),
            pos2(left + w, bottom),
            ResizeDirection::SouthWest,
            CursorIcon::ResizeNeSw,
        ),
        (
            pos2(right - w, bottom - w),
            pos2(right, bottom),
            ResizeDirection::SouthEast,
            CursorIcon::ResizeNwSe,
        ),
    ];
    for (index, (min, max, direction, icon)) in edges.into_iter().enumerate() {
        interact_edge(ctx, index, min, max, direction, icon);
    }
}

fn interact_edge(
    ctx: &Context,
    index: usize,
    min: Pos2,
    max: Pos2,
    direction: ResizeDirection,
    icon: CursorIcon,
) {
    egui::Area::new(Id::new(("resize_edge", index)))
        .order(Order::Foreground)
        .fixed_pos(min)
        .movable(false)
        .show(ctx, |ui| {
            let (_, response) = ui.allocate_exact_size(max - min, Sense::drag());
            if response.on_hover_cursor(icon).drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
            }
        });
}

#[derive(Clone, Copy)]
pub(crate) enum SplitEdge {
    LeftRail,
    RightRail,
    Filmstrip,
}

pub(crate) fn splitter(ui: &mut egui::Ui, rect: Rect, size: &mut u16, edge: SplitEdge) {
    let (id, x_axis, bounds, default, sign) = match edge {
        SplitEdge::LeftRail => ("left_split", true, (160_u16, 380_u16), DEFAULT_LEFT, 1.0),
        SplitEdge::RightRail => ("right_split", true, (220, 420), DEFAULT_RIGHT, -1.0),
        SplitEdge::Filmstrip => ("strip_split", false, (76, 240), DEFAULT_FILMSTRIP, -1.0),
    };
    let cursor = if x_axis {
        CursorIcon::ResizeHorizontal
    } else {
        CursorIcon::ResizeVertical
    };
    let response = ui
        .interact(rect, ui.make_persistent_id(id), Sense::click_and_drag())
        .on_hover_cursor(cursor);
    if response.double_clicked() {
        *size = default;
    } else if response.dragged() {
        let delta = if x_axis {
            response.drag_motion().x
        } else {
            response.drag_motion().y
        };
        *size = (f32::from(*size) + delta * sign)
            .round()
            .clamp(f32::from(bounds.0), f32::from(bounds.1)) as u16;
    }
    let line = if x_axis {
        [
            pos2(rect.center().x, rect.top()),
            pos2(rect.center().x, rect.bottom()),
        ]
    } else {
        [
            pos2(rect.left(), rect.center().y),
            pos2(rect.right(), rect.center().y),
        ]
    };
    let color = if response.dragged() {
        theme::PRIMARY
    } else if response.hovered() {
        theme::SECONDARY
    } else {
        theme::HAIRLINE
    };
    ui.painter().line_segment(line, Stroke::new(1.0_f32, color));
}
