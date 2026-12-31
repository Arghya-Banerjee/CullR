//! Custom title bar, workspace navigation and undecorated-window resize edges.

use std::path::{Path, PathBuf};

use cullr_core::ViewMode;
use egui::viewport::ResizeDirection;
use egui::{
    Align, Context, CursorIcon, FontId, Frame, Id, Layout, Margin, Order, Pos2, Rect, RichText,
    Sense, Stroke, TextEdit, TopBottomPanel, Ui, UiBuilder, ViewportCommand, pos2, vec2,
};

use crate::{
    icons,
    state::layout::{
        CHROME_HEIGHT, DEFAULT_FILMSTRIP, DEFAULT_LEFT, DEFAULT_RIGHT, Panel, VisiblePanels,
        WORKSPACE_HEIGHT,
    },
    theme,
    ui::widgets,
};

/// Changes made in the viewport-wide titlebar.
pub(crate) struct TitleActions {
    pub(crate) search_changed: bool,
    pub(crate) panel: Option<Panel>,
}

pub(crate) fn title(
    ctx: &Context,
    window_center_x: f32,
    search: &mut String,
    focus_search: bool,
    panels: VisiblePanels,
) -> TitleActions {
    let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
    TopBottomPanel::top("titlebar_row")
        .exact_height(CHROME_HEIGHT)
        .show_separator_line(false)
        .frame(Frame::NONE.fill(theme::CHROME))
        .show(ctx, |ui| {
            let row = ui.max_rect();
            widgets::bottom_rule(ui, row);
            let search_bounds = Rect::from_center_size(
                pos2(window_center_x, row.center().y),
                vec2((row.width() * 0.30).clamp(300.0, 440.0), 28.0),
            );
            let search_edit = TextEdit::singleline(search)
                .id(Id::new("photo_search"))
                .hint_text(RichText::new("Search photos…").color(theme::MUTED))
                .frame(false)
                .font(FontId::proportional(12.5))
                .margin(Margin {
                    left: 30,
                    right: 30,
                    ..Margin::symmetric(10, 5)
                })
                .desired_width(search_bounds.width() - 60.0);
            ui.painter()
                .rect_filled(search_bounds, 6, theme::SEARCH_WELL);
            let response = ui
                .put(search_bounds, search_edit)
                .on_hover_text("Search file names, titles, captions, and keywords");
            let border = if response.has_focus() || focus_search {
                theme::ACCENT
            } else {
                theme::SEARCH_BORDER
            };
            ui.painter().rect_stroke(
                search_bounds,
                6,
                Stroke::new(1.0_f32, border),
                egui::StrokeKind::Inside,
            );
            icons::draw_search(
                ui.painter(),
                widgets::icon_rect(search_bounds.left_center() + vec2(16.5, 0.0), 13.0),
                theme::SECONDARY,
            );
            let mut search_changed = response.changed();
            if !search.is_empty() {
                let clear =
                    widgets::icon_rect(search_bounds.right_center() - vec2(15.0, 0.0), 22.0);
                if widgets::icon_button_at(
                    ui,
                    clear,
                    icons::draw_win_close,
                    "",
                    "Clear search",
                    widgets::IconButtonStyle::Ghost,
                )
                .on_hover_text("Clear search")
                .clicked()
                {
                    search.clear();
                    search_changed = true;
                    response.request_focus();
                }
            }
            if focus_search {
                response.request_focus();
            }

            let control = |index: u8| {
                Rect::from_min_size(
                    pos2(row.right() - f32::from(index) * 46.0, row.top()),
                    vec2(46.0, CHROME_HEIGHT),
                )
            };
            let window_buttons: [(u8, &str, icons::Icon, ViewportCommand); 3] = [
                (1, "Close", icons::draw_win_close, ViewportCommand::Close),
                (
                    2,
                    if maximized { "Restore" } else { "Maximize" },
                    if maximized {
                        icons::draw_win_restore
                    } else {
                        icons::draw_win_max
                    },
                    ViewportCommand::Maximized(!maximized),
                ),
                (
                    3,
                    "Minimize",
                    icons::draw_win_min,
                    ViewportCommand::Minimized(true),
                ),
            ];
            for (index, label, draw, command) in window_buttons {
                let rect = control(index);
                let response = ui.interact(rect, ui.make_persistent_id(label), Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
                });
                let response = response.on_hover_text(label);
                if response.hovered() || response.has_focus() {
                    let fill = if index == 1 {
                        theme::CLOSE_HOVER
                    } else {
                        theme::HOVER
                    };
                    ui.painter().rect_filled(rect, 0, fill);
                }
                draw(
                    ui.painter(),
                    widgets::icon_rect(rect.center(), 16.0),
                    theme::PRIMARY,
                );
                if response.clicked() {
                    ctx.send_viewport_cmd(command);
                }
            }
            let panel_start = control(3).left() - 98.0;
            let choices: [(Panel, bool, &str, icons::Icon, icons::Icon); 3] = [
                (
                    Panel::Left,
                    panels.left,
                    "Toggle Left Sidebar",
                    icons::draw_panel_left,
                    icons::draw_panel_left_open,
                ),
                (
                    Panel::Filmstrip,
                    panels.filmstrip,
                    "Toggle Filmstrip",
                    icons::draw_panel_bottom,
                    icons::draw_panel_bottom_open,
                ),
                (
                    Panel::Right,
                    panels.right,
                    "Toggle Inspector",
                    icons::draw_panel_right,
                    icons::draw_panel_right_open,
                ),
            ];
            let mut panel = None;
            for (index, (choice, open, label, closed_icon, open_icon)) in
                choices.into_iter().enumerate()
            {
                let rect = widgets::icon_rect(
                    pos2(panel_start + 13.0 + index as f32 * 30.0, row.center().y),
                    26.0,
                );
                let draw = if open { open_icon } else { closed_icon };
                if widgets::icon_button_at(
                    ui,
                    rect,
                    draw,
                    "",
                    label,
                    widgets::IconButtonStyle::Panel(open),
                )
                .on_hover_text(label)
                .clicked()
                {
                    panel = Some(choice);
                }
            }

            for (index, (left, right)) in [
                (row.left(), search_bounds.left() - 4.0),
                (search_bounds.right() + 4.0, panel_start - 4.0),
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
            TitleActions {
                search_changed,
                panel,
            }
        })
        .inner
}

pub(crate) fn brand(ui: &mut Ui, icon: Option<&egui::TextureHandle>) {
    let row = ui.max_rect();
    let mark = Rect::from_center_size(pos2(row.left() + 26.0, row.center().y), vec2(26.0, 26.0));
    if let Some(icon) = icon {
        ui.painter().image(
            icon.id(),
            mark,
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            theme::WHITE,
        );
    }
    let text = Rect::from_min_max(
        pos2(mark.right() + 9.0, row.center().y - 16.0),
        row.right_bottom(),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(text)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                RichText::new("CullR")
                    .font(theme::semibold(15.5))
                    .color(theme::PRIMARY),
            );
            ui.label(
                RichText::new(concat!("v", env!("CARGO_PKG_VERSION"), " • Rust Powered"))
                    .size(10.5)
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
    compact_brand: bool,
    title_icon: Option<&egui::TextureHandle>,
) -> WorkspaceActions {
    TopBottomPanel::top("workspace_toolbar")
        .exact_height(WORKSPACE_HEIGHT)
        .show_separator_line(false)
        .frame(Frame::NONE.fill(theme::PANEL))
        .show(ctx, |ui| {
            let row = ui.max_rect();
            widgets::bottom_rule(ui, row);
            let open =
                Rect::from_center_size(pos2(row.right() - 78.0, row.center().y), vec2(132.0, 34.0));
            let nav_row = if compact_brand {
                let brand_rect = Rect::from_min_size(row.min, vec2(166.0, row.height()));
                ui.scope_builder(UiBuilder::new().max_rect(brand_rect), |ui| {
                    brand(ui, title_icon);
                });
                Rect::from_min_max(pos2(brand_rect.right() + 6.0, row.top()), row.max)
            } else {
                row
            };
            let track = mode_track(nav_row, window_center_x, open.left(), root.is_some());
            widgets::surface(ui.painter(), track, 7, theme::INPUT, theme::TRACK_BORDER);

            let mut chosen = mode;
            let inner = track.shrink(3.0);
            let width = inner.width() / 4.0;
            for (index, (view, label)) in [
                (ViewMode::Grid, "Grid"),
                (ViewMode::Loupe, "Loupe"),
                (ViewMode::Compare, "Compare"),
                (ViewMode::Survey, "Survey"),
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
            let open_clicked = widgets::icon_button_at(
                ui,
                open,
                icons::draw_plus,
                "Open Folder",
                "Open Folder",
                widgets::IconButtonStyle::Standard,
            )
            .clicked();
            let folder = root.and_then(|root| {
                let crumbs = Rect::from_min_max(
                    pos2(nav_row.left() + 12.0, track.top()),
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
    let width = (right - left).min(400.0);
    let x = (window_center_x - width / 2.0).clamp(left, (right - width).max(left));
    Rect::from_min_size(pos2(x, row.center().y - 17.0), vec2(width, 34.0))
}

fn breadcrumbs(ui: &mut Ui, bounds: Rect, root: &Path) -> Option<PathBuf> {
    if bounds.width() < 48.0 {
        return None;
    }
    icons::draw_folder(
        ui.painter(),
        widgets::icon_rect(pos2(bounds.left() + 7.0, bounds.center().y), 14.0),
        theme::SECTION,
    );
    let mut x = bounds.left() + 23.0;
    let separator = 19.0;
    let available = bounds.right() - x;
    let mut parents = root
        .ancestors()
        .filter(|path| !path.as_os_str().is_empty())
        .peekable();
    let mut chosen = None;
    let mut segments = Vec::new();
    let mut used = 0.0;
    while let Some(path) = parents.next() {
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        let width = ui
            .painter()
            .layout_no_wrap(name.to_string(), FontId::proportional(13.0), theme::PRIMARY)
            .size()
            .x
            + 10.0;
        let remaining = available - used - if parents.peek().is_some() { 24.0 } else { 0.0 };
        if !segments.is_empty() && remaining < width + separator {
            let menu = Rect::from_min_size(pos2(x, bounds.top()), vec2(23.0, bounds.height()));
            ui.scope_builder(UiBuilder::new().max_rect(menu), |ui| {
                ui.spacing_mut().interact_size.x = 23.0;
                let response = ui
                    .menu_button("", |ui| {
                        for parent in std::iter::once(path).chain(parents) {
                            if ui.button(parent.display().to_string()).clicked() {
                                chosen = Some(parent.to_owned());
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text("Show parent folders");
                icons::draw_more(
                    ui.painter(),
                    widgets::icon_rect(response.rect.center(), 13.0),
                    theme::SECTION,
                );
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
            theme::PRIMARY
        } else if hovered {
            theme::BODY
        } else {
            theme::SECTION
        };
        let font = if index == 0 {
            theme::semibold(13.0)
        } else {
            FontId::proportional(13.0)
        };
        widgets::paint_text(
            ui.painter(),
            rect.shrink2(vec2(3.0, 0.0)),
            &name,
            font,
            color,
        );
        let response = ui
            .interact(rect, ui.make_persistent_id(path), Sense::click())
            .on_hover_text(path.display().to_string());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), name.as_ref())
        });
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                6,
                Stroke::new(1.0_f32, theme::ACTIVE_BORDER),
                egui::StrokeKind::Inside,
            );
        }
        if response.clicked() {
            chosen = Some(path.to_owned());
        }
        x += width;
        if index > 0 {
            icons::draw_chevron_right(
                ui.painter(),
                widgets::icon_rect(pos2(x + separator / 2.0, bounds.center().y), 10.0),
                theme::CHEVRON,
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
        SplitEdge::LeftRail => ("left_split", true, (220_u16, 340_u16), DEFAULT_LEFT, 1.0),
        SplitEdge::RightRail => ("right_split", true, (250, 360), DEFAULT_RIGHT, -1.0),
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
    let color = if response.dragged() {
        theme::PRIMARY
    } else if response.hovered() {
        theme::SECONDARY
    } else {
        theme::HAIRLINE
    };
    match edge {
        SplitEdge::LeftRail => widgets::vertical_rule(ui, rect.right(), false, rect, color),
        SplitEdge::RightRail => widgets::vertical_rule(ui, rect.left(), true, rect, color),
        SplitEdge::Filmstrip => widgets::horizontal_rule(ui, rect.top(), true, rect, color),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_modes_on_the_window_with_the_sidebar_open() {
        let row = Rect::from_min_max(pos2(248.0, 40.0), pos2(1280.0, 94.0));
        let track = mode_track(row, 640.0, 1136.0, true);
        assert_eq!(track.center().x, 640.0);
        assert_eq!(track.height(), 34.0);
    }

    #[test]
    fn keeps_modes_clear_of_breadcrumbs_and_open_folder() {
        let row = Rect::from_min_max(pos2(340.0, 40.0), pos2(960.0, 94.0));
        let track = mode_track(row, 480.0, 816.0, true);
        assert_eq!(track.left(), 416.0);
        let track = mode_track(row, 900.0, 816.0, true);
        assert_eq!(track.right(), 804.0);
    }
}
