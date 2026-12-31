//! Custom title bar, workspace navigation and undecorated-window resize edges.

use std::path::{Path, PathBuf};

use cullr_core::ViewMode;
use egui::viewport::ResizeDirection;
use egui::{
    Align, Align2, Context, CursorIcon, FontId, Frame, Id, Layout, Margin, Order, Pos2, Rect, RichText, Sense,
    Stroke, TextEdit, TopBottomPanel, Ui, UiBuilder, ViewportCommand, pos2, vec2,
};

use crate::{
    state::layout::{
        CHROME_HEIGHT, DEFAULT_FILMSTRIP, DEFAULT_LEFT, DEFAULT_RIGHT, WORKSPACE_HEIGHT,
    },
    theme,
    ui::widgets,
};

pub(crate) fn title(
    ctx: &Context,
    window_center_x: f32,
    search: &mut String,
    focus_search: bool,
) -> bool {
    let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
    TopBottomPanel::top("titlebar_row")
        .exact_height(CHROME_HEIGHT)
        .frame(Frame::NONE.fill(theme::CHROME))
        .show(ctx, |ui| {
            let row = ui.max_rect();
            widgets::bottom_rule(ui, row);
            let search_bounds = Rect::from_center_size(
                pos2(window_center_x, row.center().y),
                vec2((row.width() * 0.4).clamp(340.0, 420.0), 28.0),
            );
            let search_edit = TextEdit::singleline(search)
                .id(Id::new("photo_search"))
                .hint_text(RichText::new("Search photos…").color(theme::MUTED))
                .frame(false)
                .margin(Margin {
                    left: 26,
                    ..Margin::symmetric(8, 5)
                })
                .desired_width(search_bounds.width() - 34.0);
            ui.painter().rect_filled(search_bounds, 6, theme::INPUT);
            let response = ui
                .put(search_bounds, search_edit)
                .on_hover_text("Search file names, titles, captions, and keywords");
            let border = if response.has_focus() || focus_search {
                theme::ACCENT
            } else {
                theme::TRACK_BORDER
            };
            ui.painter().rect_stroke(
                search_bounds,
                6,
                Stroke::new(1.0_f32, border),
                egui::StrokeKind::Inside,
            );
            let lens = pos2(search_bounds.left() + 12.0, search_bounds.center().y - 1.0);
            let stroke = Stroke::new(1.0_f32, theme::SECONDARY);
            ui.painter().circle_stroke(lens, 3.5, stroke);
            ui.painter()
                .line_segment([lens + vec2(2.5, 2.5), lens + vec2(5.5, 5.5)], stroke);
            if focus_search {
                response.request_focus();
            }

            let control = |index: u8| {
                Rect::from_min_size(
                    pos2(row.right() - f32::from(index) * 46.0, row.top()),
                    vec2(46.0, CHROME_HEIGHT),
                )
            };
            for (index, label, glyph, command) in [
                (1, "Close", "×", ViewportCommand::Close),
                (
                    2,
                    if maximized { "Restore" } else { "Maximize" },
                    if maximized { "❐" } else { "□" },
                    ViewportCommand::Maximized(!maximized),
                ),
                (3, "Minimize", "−", ViewportCommand::Minimized(true)),
            ] {
                let rect = control(index);
                let button = ui
                    .interact(rect, ui.make_persistent_id(label), Sense::click())
                    .on_hover_text(label);
                if button.hovered() || button.has_focus() {
                    let fill = if index == 1 { theme::CLOSE_HOVER } else { theme::HOVER };
                    ui.painter().rect_filled(rect, 0, fill);
                }
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    glyph,
                    FontId::proportional(16.0),
                    theme::PRIMARY,
                );
                if button.clicked() {
                    ctx.send_viewport_cmd(command);
                }
            }
            for (index, (left, right)) in [
                (row.left(), search_bounds.left() - 4.0),
                (search_bounds.right() + 4.0, control(3).left()),
            ]
            .into_iter()
            .enumerate()
            {
                let drag = ui.interact(
                    Rect::from_min_max(pos2(left, row.top()), pos2(right, row.bottom())),
                    ui.make_persistent_id(("title_drag", index)),
                    Sense::click_and_drag(),
                );
                if drag.double_clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                } else if drag.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
            }
            response.changed()
        })
        .inner
}

pub(crate) fn brand(ui: &mut Ui, icon: Option<&egui::TextureHandle>) {
    let row = ui.max_rect();
    widgets::bottom_rule(ui, row);
    let mark = Rect::from_center_size(
        pos2(row.left() + 30.0, row.center().y),
        vec2(32.0, 32.0),
    );
    if let Some(icon) = icon {
        ui.painter().image(
            icon.id(),
            mark,
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            theme::WHITE,
        );
    }
    let text = Rect::from_min_max(
        pos2(mark.right() + 10.0, row.center().y - 16.0),
        pos2(row.right() - 30.0, row.bottom()),
    );
    ui.scope_builder(
        UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new("CullR").size(16.0).strong().color(theme::TITLE));
            ui.label(
                RichText::new(concat!("v", env!("CARGO_PKG_VERSION"), " • Rust Powered"))
                    .size(11.0)
                    .color(theme::SECTION),
            );
        },
    );
}


pub(crate) struct WorkspaceActions {
    pub(crate) mode: ViewMode,
    pub(crate) open: bool,
    pub(crate) folder: Option<PathBuf>,
}

pub(crate) fn workspace(
    ctx: &Context,
    window_center_x: f32,
    mode: ViewMode,
    root: Option<&Path>,
) -> WorkspaceActions {
    TopBottomPanel::top("workspace_toolbar")
        .exact_height(WORKSPACE_HEIGHT)
        .frame(Frame::NONE.fill(theme::PANEL))
        .show(ctx, |ui| {
            let row = ui.max_rect();
            widgets::bottom_rule(ui, row);
            let open = Rect::from_center_size(
                pos2(row.right() - 78.0, row.center().y),
                vec2(132.0, 34.0),
            );
            let track = mode_track(row, window_center_x, open.left(), root.is_some());
            widgets::surface(ui.painter(), track, 7, theme::INPUT, theme::TRACK_BORDER);

            let mut chosen = mode;
            let inner = track.shrink(4.0);
            let width = inner.width() / 3.0;
            for (index, (view, label)) in [
                (ViewMode::Grid, "Grid"),
                (ViewMode::Loupe, "Loupe"),
                (ViewMode::Compare, "Compare"),
            ]
            .into_iter()
            .enumerate()
            {
                let rect = Rect::from_min_size(
                    inner.min + vec2(index as f32 * width, 0.0),
                    vec2(width, inner.height()),
                );
                if widgets::segment(ui, rect, label, view, view == mode).clicked() {
                    chosen = view;
                }
            }
            let mut label = egui::text::LayoutJob::default();
            for (text, size, spacing) in [("+", 14.0, 0.0), ("Open Folder", 13.0, 6.0)] {
                label.append(
                    text,
                    spacing,
                    egui::text::TextFormat {
                        font_id: FontId::proportional(size),
                        color: theme::PRIMARY,
                        ..Default::default()
                    },
                );
            }
            let open_clicked = ui
                .scope_builder(UiBuilder::new().max_rect(open), |ui| {
                    ui.spacing_mut().button_padding.x = 15.0;
                    ui.put(
                        open,
                        egui::Button::new(label)
                            .min_size(open.size())
                            .corner_radius(7)
                            .stroke(Stroke::new(1.0_f32, theme::FOLDER_BUTTON_BORDER)),
                    )
                    .clicked()
                })
                .inner;
            let folder = root.and_then(|root| {
                let crumbs = Rect::from_min_max(
                    pos2(row.left() + 12.0, track.top()),
                    pos2(track.left() - 10.0, track.bottom()),
                );
                breadcrumbs(ui, crumbs, root)
            });
            WorkspaceActions {
                mode: chosen,
                open: open_clicked,
                folder,
            }
        })
        .inner
}

fn mode_track(row: Rect, window_center_x: f32, open_left: f32, has_breadcrumbs: bool) -> Rect {
    let left = row.left() + if has_breadcrumbs { 76.0 } else { 12.0 };
    let right = (open_left - 12.0).max(left);
    let width = (right - left).min(312.0);
    let x = (window_center_x - width / 2.0).clamp(left, (right - width).max(left));
    Rect::from_min_size(pos2(x, row.center().y - 18.0), vec2(width, 36.0))
}

fn breadcrumbs(ui: &mut Ui, bounds: Rect, root: &Path) -> Option<PathBuf> {
    if bounds.width() < 48.0 {
        return None;
    }
    widgets::folder(
        ui.painter(),
        pos2(bounds.left() + 7.5, bounds.center().y),
        vec2(15.0, 10.0),
    );
    let mut x = bounds.left() + 23.0;
    let separator = 19.0;
    let available = bounds.right() - x;
    let mut parents = root.ancestors().filter(|path| !path.as_os_str().is_empty()).peekable();
    let mut chosen = None;
    let mut segments = Vec::new();
    let mut used = 0.0;
    while let Some(path) = parents.next() {
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
        let width = ui.painter().layout_no_wrap(
            name.to_string(), FontId::proportional(13.5), theme::TITLE,
        ).size().x + 10.0;
        let remaining = available - used - if parents.peek().is_some() { 24.0 } else { 0.0 };
        if !segments.is_empty() && remaining < width + separator {
            let menu = Rect::from_min_size(pos2(x, bounds.top()), vec2(23.0, bounds.height()));
            ui.scope_builder(UiBuilder::new().max_rect(menu), |ui| {
                ui.menu_button("…", |ui| {
                    for parent in std::iter::once(path).chain(parents) {
                        if ui.button(parent.display().to_string()).clicked() {
                            chosen = Some(parent.to_owned());
                            ui.close();
                        }
                    }
                }).response.on_hover_text("Show parent folders");
            });
            x += 24.0;
            break;
        }
        let gap = if segments.is_empty() { 0.0 } else { separator };
        let width = width.min((remaining - gap).max(1.0));
        segments.push((path, name, width));
        used += width + gap;
    }
    for (index, (path, name, width)) in segments.into_iter().enumerate().rev() {
        let rect = Rect::from_min_size(pos2(x, bounds.top()), vec2(width, bounds.height()));
        let hovered = ui.rect_contains_pointer(rect);
        if hovered {
            ui.painter().rect_filled(rect, 6, theme::HOVER);
        }
        let color = if index == 0 {
            theme::TITLE
        } else if hovered {
            theme::BODY
        } else {
            theme::SECTION
        };
        let text = RichText::new(&*name).size(13.5).color(color);
        let text = if index == 0 { text.strong() } else { text };
        let response = ui.push_id(path, |ui| {
            ui.put(rect, egui::Label::new(text).truncate().sense(Sense::click()))
        }).inner.on_hover_text(path.display().to_string());
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect, 6, Stroke::new(1.0_f32, theme::ACTIVE_BORDER), egui::StrokeKind::Inside,
            );
        }
        if response.clicked() {
            chosen = Some(path.to_owned());
        }
        x += width;
        if index > 0 {
            ui.painter().text(
                pos2(x + separator / 2.0, bounds.center().y), Align2::CENTER_CENTER, "›",
                FontId::proportional(13.0), theme::CHEVRON,
            );
            x += separator;
        }
    }
    chosen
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
        SplitEdge::LeftRail => ("left_split", true, (200_u16, 320_u16), DEFAULT_LEFT, 1.0),
        SplitEdge::RightRail => ("right_split", true, (240, 360), DEFAULT_RIGHT, -1.0),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_modes_on_the_window_with_the_sidebar_open() {
        let row = Rect::from_min_max(pos2(240.0, 36.0), pos2(1280.0, 90.0));
        let track = mode_track(row, 640.0, 1136.0, true);
        assert_eq!(track.center().x, 640.0);
        assert_eq!(track.height(), 36.0);
    }

    #[test]
    fn keeps_modes_clear_of_breadcrumbs_and_open_folder() {
        let row = Rect::from_min_max(pos2(320.0, 36.0), pos2(960.0, 90.0));
        let track = mode_track(row, 480.0, 816.0, true);
        assert_eq!(track.left(), 396.0);
        let track = mode_track(row, 900.0, 816.0, true);
        assert_eq!(track.right(), 804.0);
    }
}
