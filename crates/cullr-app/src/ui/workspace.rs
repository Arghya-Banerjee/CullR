//! Loupe, culling toolbar, read-only photo info and status.

use egui::{Align, Align2, FontId, Frame, Layout, Rect, RichText, Sense, Ui, vec2};

use crate::{
    icons,
    state::{
        session::Session,
        viewport::{Viewport, Zoom},
    },
    textures::Texture,
    theme,
    ui::widgets,
};

pub(crate) mod toolbar;

pub(crate) fn loupe(
    ui: &mut Ui,
    viewport: &mut Viewport,
    texture: Option<&Texture>,
    fallback: &str,
    click_zoom: bool,
) -> Rect {
    let (area, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(area, 0.0, theme::MATTE);
    let Some(texture) = texture else {
        if !fallback.is_empty() {
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                fallback,
                FontId::proportional(13.0),
                theme::SECONDARY,
            );
        }
        return area;
    };
    let dpi = ui.ctx().pixels_per_point();
    let dims = vec2(
        texture.dimensions.0.max(1) as f32,
        texture.dimensions.1.max(1) as f32,
    );
    if response.hovered() {
        let wheel = ui.input(|input| input.smooth_scroll_delta.y);
        if wheel.abs() > 0.1 {
            let cursor = viewport.anchor(area, response.hover_pos());
            viewport.wheel(area, dims, dpi, cursor, wheel / 40.0);
        }
    }
    if response.dragged() {
        viewport.pan(area, dims, dpi, response.drag_motion());
    } else if click_zoom && response.clicked() {
        let cursor = viewport.anchor(area, response.interact_pointer_pos());
        viewport.toggle(area, dims, dpi, cursor);
    }
    let rect = viewport.image_rect(area, dims, dpi);
    texture.paint(&painter, rect, 1.0);
    let scarce =
        rect.width() * dpi > texture.pixels.0 as f32 + 1.0 && texture.pixels != texture.dimensions;
    let note = if !texture.final_quality {
        Some("Preview")
    } else if scarce {
        Some("Loading 1:1…")
    } else {
        None
    };
    if let Some(note) = note {
        painter.text(
            area.right_bottom() - vec2(12.0, 12.0),
            Align2::RIGHT_BOTTOM,
            note,
            FontId::proportional(11.0),
            theme::SECONDARY,
        );
    }
    area
}

pub(crate) fn zoom_buttons(ui: &mut Ui, viewport: &mut Viewport) {
    for (zoom, label) in [(Zoom::Fit, "Fit"), (Zoom::Fill, "Fill"), (Zoom::One, "1:1")] {
        ui.selectable_value(&mut viewport.zoom, zoom, label);
    }
}

pub(crate) fn info(ui: &mut Ui, session: &Session) {
    let Some(entry) = session
        .selection
        .active()
        .and_then(|id| session.catalog.entry(id))
    else {
        ui.small("Select a photo to see file details");
        return;
    };
    ui.add(
        egui::Label::new(RichText::new(&entry.file_name).font(theme::semibold(13.5))).truncate(),
    )
    .on_hover_text(&entry.file_name);
    let mut summary = format!(
        "{:?} • {:.1} MB",
        entry.format,
        entry.size as f64 / 1_000_000.0
    );
    let Some(exif) = &entry.exif else {
        ui.label(RichText::new(summary).size(11.5).color(theme::SECTION));
        return;
    };
    if exif.dimensions != (0, 0) {
        use std::fmt::Write as _;
        let (width, height) = exif.dimensions;
        let _ = write!(summary, " • {width} × {height}");
    }
    ui.add(egui::Label::new(RichText::new(&summary).size(11.5).color(theme::SECTION)).truncate())
        .on_hover_text(summary);
    egui::Grid::new("file_camera_values")
        .num_columns(2)
        .spacing(vec2(8.0, 0.0))
        .show(ui, |ui| {
            for (key, value) in [
                ("Make", &exif.make),
                ("Camera", &exif.model),
                ("Lens", &exif.lens),
            ] {
                if let Some(value) = value {
                    row(ui, key, value, false);
                }
            }
            if let Some(value) = exif.focal_length_mm {
                row(ui, "Focal length", &format!("{value:.1} mm"), true);
            }
            if let Some(value) = exif.aperture {
                row(ui, "Aperture", &format!("f/{value:.1}"), true);
            }
            if let Some(value) = exif.exposure {
                row(ui, "Exposure", &value.to_string(), true);
            }
            if let Some(value) = exif.iso {
                row(ui, "ISO", &value.to_string(), true);
            }
            if let Some(value) = exif.capture_time {
                row(ui, "Capture time", &value.to_string(), true);
            }
        });
}

fn row(ui: &mut Ui, label: &str, value: &str, tabular: bool) {
    let (column, _) = ui.allocate_exact_size(vec2(82.0, 20.0), Sense::hover());
    widgets::paint_text(
        ui.painter(),
        column,
        label,
        FontId::proportional(12.0),
        theme::FIELD_LABEL,
    );
    let font = if tabular {
        FontId::monospace(11.5)
    } else {
        FontId::proportional(12.5)
    };
    ui.add(egui::Label::new(RichText::new(value).font(font).color(theme::EXIF_VALUE)).truncate())
        .on_hover_text(value);
    ui.end_row();
}

pub(crate) fn banner(ui: &mut Ui, message: &str) -> bool {
    Frame::NONE
        .fill(theme::ELEVATED)
        .show(ui, |ui| {
            ui.set_min_height(26.0);
            ui.horizontal_centered(|ui| {
                ui.label(message);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::icon_button(
                        ui,
                        vec2(24.0, 24.0),
                        icons::draw_win_close,
                        "Dismiss notification",
                    )
                    .clicked()
                })
                .inner
            })
            .inner
        })
        .inner
}

pub(crate) fn photo_status(
    ui: &mut Ui,
    session: &Session,
    pending: usize,
    read_only: bool,
    failed: bool,
) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let (status, color, draw): (&str, _, Option<icons::Icon>) = if read_only {
            ("Read-only", theme::REJECT, Some(icons::draw_win_close))
        } else if failed {
            ("Write failed", theme::REJECT, Some(icons::draw_win_close))
        } else if pending > 0 {
            ("Saving…", theme::STAR, Some(icons::draw_clock))
        } else if session.root.is_some() {
            ("Synced", theme::PICK, Some(icons::draw_check))
        } else {
            ("Idle", theme::MUTED, None)
        };
        ui.label(RichText::new(status).size(11.5).color(color));
        let (mark, _) = ui.allocate_exact_size(vec2(11.0, 14.0), Sense::hover());
        if let Some(draw) = draw {
            draw(ui.painter(), widgets::icon_rect(mark.center(), 11.0), color);
        }
        ui.label(RichText::new("XMP").size(11.5).color(theme::SECTION));
        let width = ui.available_width().max(0.0);
        ui.allocate_ui_with_layout(
            vec2(width, 28.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                let Some(root) = &session.root else {
                    return;
                };
                let path = root.display().to_string();
                let count = format!("{} photos", session.total);
                let detail = if session.indexing {
                    "Indexing…".to_owned()
                } else if session.loaded_metadata < session.total {
                    format!(
                        "Reading metadata {} / {}",
                        session.loaded_metadata, session.total
                    )
                } else if session.view.len() != session.total {
                    format!("{} shown", session.view.len())
                } else {
                    String::new()
                };
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let measure = |text: &str| {
                        ui.painter()
                            .layout_no_wrap(
                                text.to_owned(),
                                FontId::proportional(11.5),
                                theme::SECTION,
                            )
                            .size()
                            .x
                    };
                    let count_width = measure(&count) + measure("•") + 12.0;
                    let detail_width = if detail.is_empty() {
                        0.0
                    } else {
                        measure(&detail) + 12.0
                    };
                    let path_width =
                        measure(&path).min((width - count_width - detail_width).max(1.0));
                    ui.add_sized(
                        vec2(path_width, 16.0),
                        egui::Label::new(RichText::new(&path).size(11.5).color(theme::SECTION))
                            .truncate(),
                    )
                    .on_hover_text(path);
                    ui.label(RichText::new("•").small().color(theme::SECTION));
                    ui.label(RichText::new(count).size(11.5).color(theme::SECTION));
                    if !detail.is_empty() {
                        ui.add(
                            egui::Label::new(RichText::new(detail).small().color(theme::MUTED))
                                .truncate(),
                        );
                    }
                });
            },
        );
    });
}
