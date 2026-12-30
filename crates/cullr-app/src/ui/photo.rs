//! Virtualized photo lists and the shared zero-radius tile painter.

use cullr_core::{ImageId, Label, PickStatus, Rating};
use egui::{
    Align, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, ScrollArea, Sense, Shape, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use crate::{
    state::session::Session,
    textures::{Texture, Textures},
    theme,
};

const GRID_CAPTION: f32 = 34.0;
const STRIP_CAPTION: f32 = 16.0;

pub(crate) struct Shown {
    pub(crate) visible: Vec<ImageId>,
    pub(crate) overscan: Vec<ImageId>,
    pub(crate) columns: usize,
    pub(crate) open: bool,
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
    let columns = (ui.available_width() / size).floor().max(1.0) as usize;
    gallery(
        ui,
        session,
        textures,
        Gallery {
            size,
            columns,
            dim,
            keep_active,
            strip: false,
            markers: None,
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
    markers: Option<(ImageId, ImageId)>,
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
            strip: true,
            markers,
        },
    )
}

#[derive(Clone, Copy)]
struct Gallery {
    size: f32,
    columns: usize,
    dim: f32,
    keep_active: bool,
    strip: bool,
    markers: Option<(ImageId, ImageId)>,
}

fn gallery(ui: &mut Ui, session: &mut Session, textures: &Textures, options: Gallery) -> Shown {
    let Gallery {
        size,
        columns,
        keep_active,
        strip,
        markers,
        ..
    } = options;
    let mut shown = Shown {
        visible: Vec::new(),
        overscan: Vec::new(),
        columns,
        open: false,
    };
    let axis = if strip {
        ScrollArea::horizontal()
    } else {
        ScrollArea::vertical()
    };
    let row_height = size + if strip { STRIP_CAPTION } else { GRID_CAPTION };
    let groups = if strip {
        session.view.len()
    } else {
        session.view.len().div_ceil(columns)
    };
    let step = if strip { size } else { row_height };
    let total = if strip {
        vec2(size * groups as f32, row_height)
    } else {
        vec2(size * columns as f32, row_height * groups as f32)
    };
    let mut click = None;

    axis.id_salt(if strip {
        "filmstrip_scroll"
    } else {
        "grid_scroll"
    })
    .auto_shrink([false; 2])
    .show_viewport(ui, |ui, viewport| {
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
                let bounds = cell(rect.min, index, columns, size, row_height, strip);
                tile(
                    ui.painter(),
                    bounds,
                    &options,
                    session,
                    id,
                    textures.thumb(id),
                );
                if let Some((select, candidate)) = markers {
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
                .selection
                .active()
                .and_then(|id| session.view.iter().position(|&item| item == id))
        {
            let bounds = cell(rect.min, index, columns, size, row_height, strip);
            if !ui.clip_rect().contains_rect(bounds) {
                ui.scroll_to_rect(bounds, Some(Align::Center));
            }
        }
        if (response.clicked() || response.double_clicked())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let x = ((pointer.x - rect.left()) / size).max(0.0) as usize;
            let y = ((pointer.y - rect.top()) / row_height).max(0.0) as usize;
            let index = if strip {
                x
            } else {
                y * columns + x.min(columns - 1)
            };
            if let Some(&id) = session.view.get(index) {
                click = Some((
                    id,
                    response.double_clicked(),
                    ui.input(|input| input.modifiers),
                ));
            }
        }
    });
    if let Some((id, double, modifiers)) = click {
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

fn cell(
    origin: Pos2,
    index: usize,
    columns: usize,
    size: f32,
    row_height: f32,
    strip: bool,
) -> Rect {
    let (x, y) = if strip {
        (index, 0)
    } else {
        (index % columns, index / columns)
    };
    Rect::from_min_size(
        origin + vec2(size * x as f32, row_height * y as f32),
        vec2(size, row_height),
    )
}

fn tile(
    painter: &Painter,
    rect: Rect,
    gallery: &Gallery,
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
        gallery.dim
    } else {
        1.0
    };
    let tile = rect.shrink(1.0);
    let frame = Rect::from_min_max(
        tile.min,
        pos2(tile.right(), tile.top() + gallery.size - 2.0),
    );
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
    let caption = Rect::from_min_max(pos2(tile.left() + 4.0, frame.bottom()), tile.max);
    if !gallery.strip {
        let name = Rect::from_min_size(caption.min, vec2((caption.width() - 4.0).max(1.0), 17.0));
        clipped_text(
            painter,
            name,
            &entry.file_name,
            if active {
                theme::PRIMARY
            } else {
                theme::SECONDARY
            },
            Align2::LEFT_CENTER,
        );
        if session.query.grouped && entry.companion.is_some() && caption.width() >= 96.0 {
            painter.text(
                pos2(caption.right() - 4.0, caption.bottom() - 8.0),
                Align2::RIGHT_CENTER,
                "RAW+JPG",
                FontId::proportional(9.0),
                theme::SECONDARY,
            );
        }
    }
    let stars_rect = Rect::from_min_size(
        pos2(caption.left(), caption.bottom() - 14.0),
        vec2(60.0, 12.0),
    );
    stars(painter, stars_rect, metadata.rating, alpha);
    let flag_start = pos2(stars_rect.right() + 5.0, stars_rect.center().y);
    flag(painter, flag_start, metadata.pick, alpha);
    if let Label::Color(color) = &metadata.label {
        let bar = Rect::from_min_max(pos2(tile.left(), tile.bottom() - 3.0), tile.max);
        painter.rect_filled(bar, 0.0, theme::label(*color).gamma_multiply(alpha));
    }
    if active {
        painter.rect_stroke(
            tile,
            0.0,
            Stroke::new(1.0_f32, theme::PRIMARY),
            StrokeKind::Inside,
        );
    }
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

pub(crate) fn stars_input(ui: &mut Ui, value: Rating, label: &str) -> Option<Rating> {
    let (rect, response) = ui.allocate_exact_size(vec2(79.0, 17.0), Sense::click());
    stars(ui.painter(), rect, value, 1.0);
    let response = response.on_hover_text(label);
    if response.clicked()
        && let Some(position) = response.interact_pointer_pos()
    {
        let index = ((position.x - rect.left()) / (rect.width() / 5.0))
            .floor()
            .clamp(0.0, 4.0) as u8
            + 1;
        return Rating::try_from(if index == value.stars() { 0 } else { index }).ok();
    }
    None
}

pub(crate) fn stars(painter: &Painter, bounds: Rect, rating: Rating, alpha: f32) {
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
            let color = theme::PRIMARY.gamma_multiply(alpha);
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
                Stroke::new(1.0_f32, theme::SECONDARY.gamma_multiply(alpha)),
            ));
        }
    }
}

fn flag(painter: &Painter, origin: Pos2, value: PickStatus, alpha: f32) {
    if value == PickStatus::Unflagged {
        return;
    }
    let stroke = Stroke::new(1.0_f32, theme::PRIMARY.gamma_multiply(alpha));
    painter.line_segment([origin + vec2(0.0, -5.0), origin + vec2(0.0, 5.0)], stroke);
    painter.line_segment([origin + vec2(0.0, -5.0), origin + vec2(7.0, -3.0)], stroke);
    painter.line_segment([origin + vec2(7.0, -3.0), origin + vec2(0.0, 0.0)], stroke);
    if value == PickStatus::Rejected {
        painter.line_segment([origin + vec2(2.0, 4.0), origin + vec2(8.0, -4.0)], stroke);
    }
}
