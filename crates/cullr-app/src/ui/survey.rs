//! Paged survey canvas, shortlist controls, and tile-sized preview requests.

use cullr_core::{ImageId, PickStatus, Product};
use egui::{Align2, FontId, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::{
    bridge::SurveyRequest,
    icons,
    state::{layout, session::Session},
    textures::{Texture, Textures},
    theme,
    ui::{
        compare,
        photo::{FilmstripDrag, fit, stars},
        widgets,
    },
};

const GAP: f32 = 6.0;
const CAPTION: f32 = 24.0;

pub(crate) struct Shown {
    pub(crate) request: SurveyRequest,
    pub(crate) columns: usize,
    pub(crate) compare: bool,
}

pub(crate) fn show(ui: &mut Ui, session: &mut Session, textures: &Textures) -> Shown {
    let available = ui.available_size();
    let canvas = vec2(available.x, (available.y - 34.0).max(1.0));
    let mut max_columns = (canvas.x / 160.0).floor().clamp(1.0, 4.0) as usize;
    let mut max_rows = (canvas.y / 135.0).floor().clamp(1.0, 3.0) as usize;
    if max_columns == 1
        && max_rows == 1
        && session.survey.reference().is_some()
        && session.survey.len() > 1
    {
        if canvas.x >= 1.35 * canvas.y {
            max_columns = 2;
        } else {
            max_rows = 2;
        }
    }
    let capacity = max_columns * max_rows;
    let mut page = session.survey.page(capacity);
    let mut compare = false;
    let changed = widgets::scroll(
        ui,
        egui::ScrollArea::horizontal()
            .id_salt("survey_controls")
            .auto_shrink([false, true]),
        |ui| {
            ui.horizontal(|ui| {
                let focus = session.survey.active();
                let can_restore = session.survey.can_restore();
                let pinned = focus.is_some() && focus == session.survey.reference();
                let mut changed = false;
                if page.count > 1 {
                    if ui
                        .add_enabled(page.previous.is_some(), egui::Button::new("Previous"))
                        .clicked()
                        && let Some(id) = page.previous
                    {
                        session.survey.focus(id);
                        changed = true;
                    }
                    ui.label(format!("{} / {}", page.index + 1, page.count));
                    if ui
                        .add_enabled(page.next.is_some(), egui::Button::new("Next"))
                        .clicked()
                        && let Some(id) = page.next
                    {
                        session.survey.focus(id);
                        changed = true;
                    }
                    ui.separator();
                }
                if ui
                    .add_enabled(
                        focus.is_some(),
                        egui::Button::new(if pinned { "Unpin" } else { "Pin reference" }),
                    )
                    .clicked()
                    && let Some(id) = focus
                {
                    session.survey.toggle_reference(id);
                    changed = true;
                }
                if ui
                    .add_enabled(focus.is_some(), egui::Button::new("Remove"))
                    .on_hover_text("Remove from Survey")
                    .clicked()
                    && let Some(id) = focus
                {
                    session.survey.remove(id);
                    changed = true;
                }
                if ui
                    .add_enabled(can_restore, egui::Button::new("Restore"))
                    .on_hover_text("Restore the last photo removed from Survey")
                    .clicked()
                {
                    session.survey.restore();
                    changed = true;
                }
                compare = ui
                    .add_enabled(
                        session.survey.compare_pair().is_some(),
                        egui::Button::new("Compare"),
                    )
                    .clicked();
                if ui
                    .add_enabled(
                        session.selection.selected().len() > 0,
                        egui::Button::new("Use selection"),
                    )
                    .on_hover_text("Start a new Survey from the Grid selection")
                    .clicked()
                {
                    session
                        .survey
                        .start_selection(&session.selection, &session.view);
                    changed = true;
                }
                changed
            })
            .inner
        },
    );
    if changed {
        ui.ctx().request_repaint();
        page = session.survey.page(capacity);
    }

    let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let drag = FilmstripDrag::over(ui, area, session);
    if let Some(id) = drag.and_then(|payload| payload.release(ui)) {
        session.survey.add(id);
        page = session.survey.page(capacity);
        ui.ctx().request_repaint();
    }

    let bounds = area.shrink(3.0);
    let count = page.photos.len();
    let columns = columns(bounds.size(), count, max_columns, max_rows);
    let rows = count.div_ceil(columns).max(1);
    let size = tile_size(bounds.size(), columns, rows);
    let bucket = layout::bucket(size.x.max(size.y), ui.ctx().pixels_per_point());
    let mut focus = None;
    for (index, &id) in page.photos.iter().enumerate() {
        let row = index / columns;
        let column = index % columns;
        let row_count = (count - row * columns).min(columns);
        let inset = (columns - row_count) as f32 * (size.x + GAP) / 2.0;
        let origin = bounds.min
            + vec2(
                inset + column as f32 * (size.x + GAP),
                row as f32 * (size.y + GAP),
            );
        let rect = Rect::from_min_size(origin, size);
        tile(
            ui,
            rect,
            session,
            id,
            textures
                .get(id, Product::Thumb(bucket))
                .or_else(|| compare::texture(textures, id)),
        );
        if ui
            .interact(
                rect,
                ui.make_persistent_id(("survey_photo", id.0)),
                Sense::click(),
            )
            .clicked()
        {
            focus = Some(id);
        }
    }
    if let Some(id) = focus {
        session.survey.focus(id);
        ui.ctx().request_repaint();
    }
    if count == 0 {
        ui.painter().text(
            area.center(),
            Align2::CENTER_CENTER,
            if session.root.is_some() {
                "Drop photos here or Ctrl-click them in the Filmstrip"
            } else {
                "Open a folder to start culling"
            },
            FontId::proportional(13.0),
            theme::SECONDARY,
        );
    }
    if drag.is_some() {
        ui.painter().rect_stroke(
            area,
            0.0,
            Stroke::new(2.0_f32, theme::ACCENT),
            StrokeKind::Inside,
        );
    }

    Shown {
        request: SurveyRequest {
            focused: session.survey.active(),
            photos: page.photos,
            bucket,
        },
        columns,
        compare,
    }
}

fn columns(size: Vec2, count: usize, max_columns: usize, max_rows: usize) -> usize {
    let mut best = 1;
    let mut best_scale = 0.0;
    for columns in 1..=count.min(max_columns) {
        let rows = count.div_ceil(columns);
        if rows <= max_rows {
            let tile = tile_size(size, columns, rows);
            let scale = (tile.x / 1.35).min((tile.y - CAPTION).max(0.0));
            if scale >= best_scale {
                best = columns;
                best_scale = scale;
            }
        }
    }
    best
}

fn tile_size(size: Vec2, columns: usize, rows: usize) -> Vec2 {
    vec2(
        ((size.x + GAP) / columns as f32 - GAP).max(1.0),
        ((size.y + GAP) / rows as f32 - GAP).max(1.0),
    )
}

fn tile(ui: &Ui, rect: Rect, session: &Session, id: ImageId, texture: Option<&Texture>) {
    let Some(entry) = session.catalog.entry(id) else {
        return;
    };
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, theme::PANEL);
    let photo_area = Rect::from_min_max(
        rect.min,
        pos2(rect.right(), (rect.bottom() - CAPTION).max(rect.top())),
    );
    painter.rect_filled(photo_area, 0.0, theme::CHROME);
    if let Some(texture) = texture {
        if photo_area.width() > 4.0 && photo_area.height() > 4.0 {
            texture.paint(&painter, fit(photo_area.shrink(2.0), texture.pixels), 1.0);
        }
    } else if entry.decode_failed.is_some() {
        painter.text(
            photo_area.center(),
            Align2::CENTER_CENTER,
            "Decode Failed",
            FontId::proportional(12.0),
            theme::SECONDARY,
        );
    }

    let reference = session.survey.reference() == Some(id);
    let focused = session.survey.active() == Some(id);
    let caption = Rect::from_min_max(photo_area.left_bottom(), rect.max).shrink2(vec2(6.0, 0.0));
    let star_width = (caption.width() / 3.0).clamp(1.0, 65.0);
    let has_flag_space = caption.width() >= 104.0;
    let name_left = caption.min + vec2(if has_flag_space { 16.0 } else { 0.0 }, 0.0);
    widgets::paint_text(
        &painter,
        Rect::from_min_max(
            name_left,
            caption.right_bottom() - vec2(star_width + 4.0, 0.0),
        ),
        &entry.file_name,
        FontId::proportional(12.0),
        theme::PRIMARY,
    );
    if let Some(metadata) = session.catalog.metadata(id) {
        if has_flag_space {
            let (draw, color): (icons::Icon, _) = match metadata.pick {
                PickStatus::Picked => (icons::draw_check_circle_filled, theme::GREEN),
                PickStatus::Rejected => (icons::draw_x_circle_filled, theme::RED),
                PickStatus::Unflagged => (icons::draw_flag_outline, theme::UNFLAG),
            };
            draw(
                &painter,
                widgets::icon_rect(caption.left_center() + vec2(6.0, 0.0), 12.0),
                color,
            );
        }
        stars(
            &painter,
            Rect::from_min_size(
                caption.right_center() - vec2(star_width, 6.5),
                vec2(star_width, 13.0),
            ),
            metadata.rating,
            1.0,
        );
    }
    if reference {
        let badge = Rect::from_min_size(photo_area.min + vec2(5.0, 5.0), vec2(66.0, 20.0));
        painter.rect_filled(badge, 0.0, theme::MATTE);
        painter.text(
            badge.center(),
            Align2::CENTER_CENTER,
            "Reference",
            FontId::proportional(11.0),
            theme::PRIMARY,
        );
    }
    if focused || reference {
        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(
                if focused { 2.0_f32 } else { 1.0 },
                if reference {
                    theme::ACCENT
                } else {
                    theme::PRIMARY
                },
            ),
            StrokeKind::Inside,
        );
    }
}
