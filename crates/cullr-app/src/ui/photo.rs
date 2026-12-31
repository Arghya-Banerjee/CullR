//! Virtualized photo lists and the shared zero-radius tile painter.

use cullr_core::{ImageId, Label, PickStatus, Rating, SessionId, ViewMode};
use egui::{
    Align, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, ScrollArea, Sense, Shape, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use crate::{
    state::session::Session,
    textures::{Texture, Textures},
    theme,
};

mod geometry;

use geometry::Geometry;

pub(crate) struct Shown {
    pub(crate) visible: Vec<ImageId>,
    pub(crate) overscan: Vec<ImageId>,
    pub(crate) columns: usize,
    pub(crate) open: bool,
    pub(crate) strip_choice: Option<ImageId>,
}

pub(crate) fn grid(
    ui: &mut Ui,
    session: &mut Session,
    textures: &Textures,
    size: f32,
    dim: f32,
    keep_active: bool,
) -> Shown {
    let size = size.min(ui.available_width()).max(1.0);
    let columns = geometry::columns(ui.available_width(), size);
    if session.view.is_empty() {
        let message = if session.root.is_none() {
            "Open a folder to start culling"
        } else if session.indexing {
            "Indexing photos…"
        } else if session.total == 0 {
            "No supported photos in this folder"
        } else {
            "No photos match the current filters"
        };
        ui.centered_and_justified(|ui| {
            ui.label(egui::RichText::new(message).color(theme::SECONDARY));
        });
        return Shown {
            visible: Vec::new(),
            overscan: Vec::new(),
            columns,
            open: false,
            strip_choice: None,
        };
    }
    gallery(
        ui,
        session,
        textures,
        Gallery {
            size,
            columns,
            dim,
            keep_active,
            strip: None,
        },
    )
}

pub(crate) fn filmstrip(
    ui: &mut Ui,
    session: &mut Session,
    textures: &Textures,
    size: f32,
    dim: f32,
    keep_active: bool,
    mode: StripMode,
) -> Shown {
    gallery(
        ui,
        session,
        textures,
        Gallery {
            size,
            columns: 1,
            dim,
            keep_active,
            strip: Some(mode),
        },
    )
}

#[derive(Clone, Copy)]
pub(crate) enum StripMode {
    Browse,
    Compare(Option<(ImageId, ImageId)>),
    Survey,
}

#[derive(Clone, Copy)]
pub(crate) struct FilmstripDrag {
    session: SessionId,
    id: ImageId,
}

impl FilmstripDrag {
    pub(crate) fn over(ui: &Ui, area: Rect, session: &Session) -> Option<Self> {
        if !ui.rect_contains_pointer(area) {
            return None;
        }
        let payload = *egui::DragAndDrop::payload::<Self>(ui.ctx())?;
        (session.id == Some(payload.session) && session.catalog.entry(payload.id).is_some())
            .then_some(payload)
    }

    pub(crate) fn release(self, ui: &Ui) -> Option<ImageId> {
        if !ui.input(|input| input.pointer.any_released()) {
            return None;
        }
        egui::DragAndDrop::take_payload::<Self>(ui.ctx())?;
        Some(self.id)
    }
}

#[derive(Clone, Copy)]
struct Gallery {
    size: f32,
    columns: usize,
    dim: f32,
    keep_active: bool,
    strip: Option<StripMode>,
}

fn gallery(ui: &mut Ui, session: &mut Session, textures: &Textures, options: Gallery) -> Shown {
    let Gallery {
        size,
        columns,
        keep_active,
        ..
    } = options;
    let strip = options.strip.is_some();
    let survey = matches!(options.strip, Some(StripMode::Survey));
    let draggable = matches!(
        options.strip,
        Some(StripMode::Compare(_) | StripMode::Survey)
    );
    let mut shown = Shown {
        visible: Vec::new(),
        overscan: Vec::new(),
        columns,
        open: false,
        strip_choice: None,
    };
    theme::scrollbars(ui, strip);
    let axis = if strip {
        ScrollArea::horizontal()
    } else {
        ScrollArea::vertical()
    };
    let geometry = Geometry::new(size, columns, strip);
    let groups = if strip {
        session.view.len()
    } else {
        session.view.len().div_ceil(columns)
    };
    let step = geometry.step();
    let total = geometry.extent(groups);
    let mut click = None;

    axis.id_salt(if strip {
        "filmstrip_scroll"
    } else {
        "grid_scroll"
    })
    .auto_shrink([false; 2])
    .show_viewport(ui, |ui, viewport| {
        if strip {
            let padding = ((ui.available_height() - total.y) / 2.0 - 2.0).max(0.0);
            ui.add_space(padding);
        }
        let (rect, response) = ui.allocate_exact_size(total, Sense::click());
        let range = if strip {
            viewport.left()..viewport.right()
        } else {
            viewport.top()..viewport.bottom()
        };
        let start = ((range.start / step).floor().max(0.0) as usize).min(groups);
        let end = ((range.end / step).ceil().max(0.0) as usize).clamp(start, groups);
        for group in start.saturating_sub(2)..(end + 2).min(groups) {
            let (first, end_index) = if strip {
                (group, group + 1)
            } else {
                (
                    group * columns,
                    ((group + 1) * columns).min(session.view.len()),
                )
            };
            for index in first..end_index {
                let id = session.view[index];
                if (start..end).contains(&group) {
                    shown.visible.push(id);
                } else {
                    shown.overscan.push(id);
                }
                let bounds = geometry.cell(rect.min, index);
                if strip {
                    if draggable && let Some(session) = session.id {
                        let photo = ui.interact(
                            bounds,
                            ui.make_persistent_id(("filmstrip_photo", id.0)),
                            Sense::click_and_drag(),
                        );
                        photo.dnd_set_drag_payload(FilmstripDrag { session, id });
                        if photo.clicked() || photo.double_clicked() {
                            click = Some((
                                id,
                                photo.double_clicked(),
                                ui.input(|input| input.modifiers),
                            ));
                        }
                    }
                    let hovered = ui.rect_contains_pointer(bounds);
                    strip_tile(
                        ui.painter(),
                        bounds,
                        options,
                        session,
                        id,
                        textures.thumb(id),
                        hovered,
                    );
                } else {
                    tile(
                        ui.painter(),
                        bounds,
                        geometry.image_height,
                        options.dim,
                        session,
                        id,
                        textures.thumb(id),
                    );
                }
                if let Some(StripMode::Compare(Some((select, candidate)))) = options.strip {
                    let marker = if id == select {
                        Some("S")
                    } else if id == candidate {
                        Some("C")
                    } else {
                        None
                    };
                    if let Some(marker) = marker {
                        ui.painter().rect_filled(
                            Rect::from_min_size(bounds.min + vec2(2.0, 2.0), vec2(15.0, 15.0)),
                            0.0,
                            theme::MATTE,
                        );
                        ui.painter().text(
                            bounds.min + vec2(9.5, 9.5),
                            Align2::CENTER_CENTER,
                            marker,
                            FontId::proportional(10.0),
                            theme::PRIMARY,
                        );
                    }
                }
            }
        }
        if keep_active
            && let Some(index) = session
                .active(if survey {
                    ViewMode::Survey
                } else {
                    ViewMode::Grid
                })
                .and_then(|id| session.view.iter().position(|&item| item == id))
        {
            let bounds = geometry.cell(rect.min, index);
            if !ui.clip_rect().contains_rect(bounds) {
                ui.scroll_to_rect(bounds, Some(Align::Center));
            }
        }
        if !draggable
            && (response.clicked() || response.double_clicked())
            && let Some(pointer) = response.interact_pointer_pos()
            && let Some(index) = geometry.index_at(rect.min, pointer)
            && let Some(&id) = session.view.get(index)
        {
            click = Some((
                id,
                response.double_clicked(),
                ui.input(|input| input.modifiers),
            ));
        }
    });
    if let Some((id, double, modifiers)) = click {
        shown.strip_choice = strip.then_some(id);
        if survey {
            if modifiers.command || modifiers.ctrl {
                session.survey.add(id);
            } else {
                session.survey.focus(id);
            }
            ui.ctx().request_repaint();
            return shown;
        }
        if modifiers.shift {
            session.selection.shift_click(id, &session.view);
        } else if modifiers.command || modifiers.ctrl {
            session.selection.ctrl_click(id);
        } else {
            session.selection.click(id);
        }
        shown.open = double;
    }
    shown
}

fn strip_tile(
    painter: &Painter,
    bounds: Rect,
    options: Gallery,
    session: &Session,
    id: ImageId,
    texture: Option<&Texture>,
    hovered: bool,
) {
    let (active, selected) = if matches!(options.strip, Some(StripMode::Survey)) {
        (
            session.survey.active() == Some(id),
            session.survey.contains(id),
        )
    } else {
        (
            session.selection.active() == Some(id),
            session.selection.selected_contains(id),
        )
    };
    let rejected = session
        .catalog
        .metadata(id)
        .is_some_and(|meta| meta.pick == PickStatus::Rejected);
    let prominence = if active || hovered || selected {
        1.0
    } else {
        0.86
    };
    let alpha = if rejected {
        options.dim * prominence
    } else {
        prominence
    };
    painter.rect_filled(bounds, 4, theme::INPUT);
    if let Some(texture) = texture {
        texture.paint_rounded(painter, fit(bounds.shrink(1.0), texture.pixels), alpha);
    }
    let (width, border) = if active {
        (2.0_f32, theme::ACCENT)
    } else if hovered || selected {
        (1.0, theme::SECTION)
    } else {
        (1.0, theme::HAIRLINE)
    };
    painter.rect_stroke(bounds, 4, Stroke::new(width, border), StrokeKind::Inside);
}

fn tile(
    painter: &Painter,
    tile: Rect,
    image_height: f32,
    dim: f32,
    session: &Session,
    id: ImageId,
    texture: Option<&Texture>,
) {
    let Some(entry) = session.catalog.entry(id) else {
        return;
    };
    let Some(metadata) = session.catalog.metadata(id) else {
        return;
    };
    let active = session.selection.active() == Some(id);
    let selected = session.selection.selected_contains(id);
    let alpha = if metadata.pick == PickStatus::Rejected {
        dim
    } else {
        1.0
    };
    let frame = Rect::from_min_max(tile.min, pos2(tile.right(), tile.top() + image_height));
    painter.rect_filled(
        tile,
        0.0,
        if selected {
            theme::ELEVATED
        } else {
            theme::PANEL
        },
    );
    painter.rect_filled(frame, 0.0, theme::CHROME);
    if let Some(texture) = texture {
        texture.paint(painter, fit(frame, texture.pixels), alpha);
    } else if let Some(reason) = &entry.decode_failed {
        let message = if reason.starts_with("install ") {
            reason.as_str()
        } else {
            "Decode Failed"
        };
        clipped_text(
            painter,
            frame.shrink(5.0),
            message,
            theme::SECONDARY,
            Align2::CENTER_CENTER,
        );
    }
    let caption = Rect::from_min_max(pos2(tile.left() + 5.0, frame.bottom()), tile.max);
    let caption_painter = painter.with_clip_rect(caption);
    let swatch = match &metadata.label {
        Label::Color(color) => Some(theme::label(*color).gamma_multiply(alpha)),
        _ => None,
    };
    let stars_y = caption.bottom() - 19.0;
    let stars_rect = Rect::from_min_size(
        pos2(caption.left(), stars_y),
        vec2((caption.width() - 30.0).clamp(1.0, 72.0), 13.0),
    );
    stars(&caption_painter, stars_rect, metadata.rating, alpha);
    let marker_y = stars_rect.center().y;
    let paired = session.query.grouped && entry.companion.is_some() && caption.width() >= 136.0;
    let name_width = (caption.width() - if paired { 60.0 } else { 5.0 }).max(1.0);
    clipped_text(
        &caption_painter,
        Rect::from_min_size(caption.min, vec2(name_width, 21.0)),
        &entry.file_name,
        theme::PRIMARY,
        Align2::LEFT_CENTER,
    );
    if paired {
        caption_painter.text(
            pos2(caption.right() - 6.0, caption.top() + 10.5),
            Align2::RIGHT_CENTER,
            "RAW+JPG",
            FontId::proportional(10.0),
            theme::SECONDARY,
        );
    }
    let flag_x = caption.right() - if swatch.is_some() { 29.0 } else { 15.0 };
    flag(
        &caption_painter,
        pos2(flag_x, marker_y),
        metadata.pick,
        alpha,
    );
    if let Some(color) = swatch {
        caption_painter.rect_filled(
            Rect::from_center_size(pos2(caption.right() - 11.0, marker_y), vec2(9.0, 9.0)),
            0.0,
            color,
        );
    }
    if let Some(color) = swatch {
        let bar = Rect::from_min_max(pos2(tile.left(), tile.bottom() - 1.0), tile.max);
        painter.rect_filled(bar, 0.0, color);
    }
    let (width, border) = if active {
        (2.0_f32, theme::ACCENT)
    } else if selected {
        (1.0_f32, theme::SECONDARY)
    } else {
        (1.0_f32, theme::HAIRLINE)
    };
    painter.rect_stroke(tile, 0.0, Stroke::new(width, border), StrokeKind::Inside);
}

pub(crate) fn clipped_text(
    painter: &Painter,
    area: Rect,
    text: &str,
    color: Color32,
    align: Align2,
) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        FontId::proportional(11.0),
        color,
    );
    job.wrap.max_width = area.width();
    job.wrap.max_rows = 1;
    let galley = painter.layout_job(job);
    let anchor = align.align_size_within_rect(galley.size(), area).min;
    painter.with_clip_rect(area).galley(anchor, galley, color);
}

pub(crate) fn fit(area: Rect, (width, height): (u32, u32)) -> Rect {
    let size = vec2(width.max(1) as f32, height.max(1) as f32);
    let scale = (area.width() / size.x).min(area.height() / size.y).max(0.0);
    Rect::from_center_size(area.center(), size * scale)
}

pub(crate) const STAR_CONTROL_WIDTH: f32 = 111.0;

pub(crate) fn stars_input(ui: &mut Ui, value: Rating, label: &str) -> Option<Rating> {
    let (well, response) = ui.allocate_exact_size(vec2(STAR_CONTROL_WIDTH, 28.0), Sense::click());
    let border = if response.hovered() || response.has_focus() {
        theme::ACTIVE_BORDER
    } else {
        theme::TRACK_BORDER
    };
    ui.painter().rect_filled(well, 6, theme::INPUT);
    ui.painter()
        .rect_stroke(well, 6, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let left = well.left() + 8.0;
    let star_at = |x: f32| ((x - left) / 19.0).floor().clamp(0.0, 4.0) as u8 + 1;
    let preview = response.hover_pos().map(|position| star_at(position.x));
    let count = preview.unwrap_or(value.stars());
    for index in 0..5_u8 {
        let center = pos2(left + 9.5 + f32::from(index) * 19.0, well.center().y);
        let rect = crate::ui::widgets::icon_rect(center, 15.0);
        if index < count {
            crate::icons::draw_star_filled(
                ui.painter(),
                rect,
                if preview.is_some() {
                    theme::STAR_HOVER
                } else {
                    theme::STAR
                },
            );
        } else {
            crate::icons::draw_star_outline(ui.painter(), rect, theme::STAR_OUTLINE);
        }
    }
    let response = response.on_hover_text(label);
    if response.clicked()
        && let Some(position) = response.interact_pointer_pos()
    {
        let index = star_at(position.x);
        return Rating::try_from(if index == value.stars() { 0 } else { index }).ok();
    }
    None
}

pub(crate) fn stars(painter: &Painter, bounds: Rect, rating: Rating, alpha: f32) {
    paint_stars(
        painter,
        bounds,
        rating,
        alpha,
        theme::PRIMARY,
        theme::SECONDARY,
    );
}

fn paint_stars(
    painter: &Painter,
    bounds: Rect,
    rating: Rating,
    alpha: f32,
    filled: Color32,
    outline: Color32,
) {
    let spacing = bounds.width() / 5.0;
    let radius = (spacing * 0.42).min(bounds.height() / 2.0);
    for index in 0..5u8 {
        let center = pos2(
            bounds.left() + (f32::from(index) + 0.5) * spacing,
            bounds.center().y,
        );
        let points: [Pos2; 10] = std::array::from_fn(|point| {
            let angle = point as f32 * std::f32::consts::TAU / 10.0 - std::f32::consts::FRAC_PI_2;
            let radius = if point.is_multiple_of(2) {
                radius
            } else {
                radius * 0.45
            };
            center + vec2(angle.cos(), angle.sin()) * radius
        });
        if index < rating.stars() {
            let color = filled.gamma_multiply(alpha);
            let mut mesh = Mesh::default();
            mesh.colored_vertex(center, color);
            for point in points {
                mesh.colored_vertex(point, color);
            }
            for point in 0..10u32 {
                mesh.add_triangle(0, point + 1, (point + 1) % 10 + 1);
            }
            painter.add(Shape::mesh(mesh));
        } else {
            painter.add(Shape::closed_line(
                points.to_vec(),
                Stroke::new(1.0_f32, outline.gamma_multiply(alpha)),
            ));
        }
    }
}

fn flag(painter: &Painter, origin: Pos2, value: PickStatus, alpha: f32) {
    let color = if value == PickStatus::Picked {
        theme::GREEN
    } else if value == PickStatus::Rejected {
        theme::RED
    } else {
        theme::SECONDARY
    };
    let stroke = Stroke::new(1.0_f32, color.gamma_multiply(alpha));
    painter.line_segment([origin + vec2(0.0, -5.0), origin + vec2(0.0, 5.0)], stroke);
    painter.line_segment([origin + vec2(0.0, -5.0), origin + vec2(7.0, -3.0)], stroke);
    painter.line_segment([origin + vec2(7.0, -3.0), origin + vec2(0.0, 0.0)], stroke);
    if value == PickStatus::Rejected {
        painter.line_segment([origin + vec2(2.0, 4.0), origin + vec2(8.0, -4.0)], stroke);
    }
}
