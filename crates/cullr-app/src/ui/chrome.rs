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
    ui::{photo, widgets},
};

pub(crate) fn title(ctx: &Context, search: &mut String, focus_search: bool) -> bool {
    let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
    TopBottomPanel::top("titlebar_row")
        .exact_height(CHROME_HEIGHT)
        .frame(Frame::NONE.fill(theme::CHROME))
        .show(ctx, |ui| {
            let row = ui.max_rect();
            widgets::bottom_rule(ui, row);
            let search_bounds = Rect::from_center_size(
                row.center(),
                vec2((row.width() * 0.38).min(400.0), 26.0),
            );
            let search_edit = TextEdit::singleline(search)
                .id(Id::new("photo_search"))
                .hint_text("Search photos…")
                .margin(Margin {
                    left: 26,
                    ..Margin::symmetric(6, 4)
                })
                .desired_width(search_bounds.width() - 32.0);
            let response = ui.put(search_bounds, search_edit).on_hover_text(
                "Search file names, titles, captions, and keywords",
            );
            let lens = pos2(response.rect.left() + 11.0, response.rect.center().y - 1.0);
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
    let tile = Rect::from_center_size(
        pos2(row.left() + 31.0, row.center().y),
        vec2(34.0, 34.0),
    );
    if let Some(icon) = icon {
        ui.put(tile, egui::Image::new((icon.id(), tile.size())));
    } else {
        ui.painter().rect_filled(tile, 8, theme::ACCENT);
    }
    let text = Rect::from_min_max(
        pos2(tile.right() + 9.0, row.center().y - 15.0),
        pos2(row.right() - 30.0, row.bottom()),
    );
    ui.scope_builder(
        UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new("CullR").size(15.5).strong().color(theme::PRIMARY));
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
    pub(crate) filters: bool,
}

pub(crate) fn workspace(ctx: &Context, mode: ViewMode, root: Option<&Path>) -> WorkspaceActions {
    TopBottomPanel::top("workspace_toolbar")
        .exact_height(WORKSPACE_HEIGHT)
        .frame(Frame::NONE.fill(theme::PANEL))
        .show(ctx, |ui| {
            let row = ui.max_rect();
            widgets::bottom_rule(ui, row);
            let track = Rect::from_center_size(row.center(), vec2(256.0, 32.0));
            widgets::surface(ui.painter(), track, 6, theme::INPUT, theme::CONTROL_BORDER);
            let mut actions = WorkspaceActions {
                mode,
                open: false,
                filters: false,
                folder: None,
            };
            for (index, (view, label)) in [
                (Some(ViewMode::Grid), "Grid"),
                (Some(ViewMode::Loupe), "Loupe"),
                (Some(ViewMode::Compare), "Compare"),
                (None, "Filter"),
            ]
            .into_iter()
            .enumerate()
            {
                let rect = Rect::from_min_size(
                    track.min + vec2(3.0 + index as f32 * 63.0, 3.0),
                    vec2(61.0, 26.0),
                );
                if widgets::segment(ui, rect, label, view == Some(mode)).clicked() {
                    if let Some(view) = view {
                        actions.mode = view;
                    } else {
                        actions.filters = true;
                    }
                }
            }
            let open = Rect::from_center_size(
                pos2(row.right() - 68.0, row.center().y),
                vec2(112.0, 30.0),
            );
            actions.open = ui
                .put(open, egui::Button::new("+ Open Folder").min_size(open.size()))
                .clicked();
            if let Some(root) = root {
                let crumbs = Rect::from_min_max(
                    pos2(row.left() + 12.0, row.center().y - 14.0),
                    pos2(track.left() - 10.0, row.center().y + 14.0),
                );
                actions.folder = breadcrumbs(ui, crumbs, root);
            }
            actions
        })
        .inner
}

fn breadcrumbs(ui: &mut Ui, bounds: Rect, root: &Path) -> Option<PathBuf> {
    if bounds.width() < 64.0 {
        return None;
    }
    widgets::folder(ui.painter(), pos2(bounds.left() + 7.0, bounds.center().y));
    let mut x = bounds.left() + 20.0;
    let available = bounds.right() - x;
    let mut parents = root.ancestors().filter(|path| !path.as_os_str().is_empty()).peekable();
    let mut chosen = None;
    let mut segments = Vec::new();
    let mut used = 0.0;
    while let Some(path) = parents.next() {
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
        let width = ui.painter().layout_no_wrap(
            name.to_string(), FontId::proportional(11.0), theme::PRIMARY,
        ).size().x + 10.0;
        let remaining = available - used - if parents.peek().is_some() { 24.0 } else { 0.0 };
        if !segments.is_empty() && remaining < width + 11.0 {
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
        let gap = if segments.is_empty() { 0.0 } else { 11.0 };
        let width = width.min((remaining - gap).max(1.0));
        segments.push((path, name, width));
        used += width + gap;
    }
    for (index, (path, name, width)) in segments.into_iter().enumerate().rev() {
        let rect = Rect::from_min_size(pos2(x, bounds.top()), vec2(width, bounds.height()));
        let response = ui.interact(rect, ui.make_persistent_id(path), Sense::click())
            .on_hover_text(path.display().to_string());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &*name));
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, 6, theme::HOVER);
        }
        let color = if index == 0 || response.hovered() { theme::PRIMARY } else { theme::SECTION };
        photo::clipped_text(ui.painter(), rect.shrink2(vec2(3.0, 0.0)), &name, color, Align2::CENTER_CENTER);
        if response.clicked() {
            chosen = Some(path.to_owned());
        }
        x += width;
        if index > 0 {
            ui.painter().text(
                pos2(x + 5.5, bounds.center().y), Align2::CENTER_CENTER, "›",
                FontId::proportional(12.0), theme::MUTED,
            );
            x += 11.0;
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
