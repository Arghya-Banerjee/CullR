//! Loupe, culling toolbar, read-only photo info and status.

use cullr_core::{Action, ColorLabel, Label, LibraryMetadata, PickStatus, Rating};
use egui::{Align, Align2, Color32, FontId, Frame, Layout, Rect, RichText, Sense, Ui, vec2};

use crate::{
    state::{
        session::Session,
        viewport::{Viewport, Zoom},
    },
    textures::Texture,
    theme,
    ui::photo::stars_input,
};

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

pub(crate) fn toolbar(
    ui: &mut Ui,
    selected: usize,
    metadata: Option<&LibraryMetadata>,
    auto_advance: &mut bool,
) -> Option<Action> {
    let rating = metadata.map_or(Rating::ZERO, |meta| meta.rating);
    let pick = metadata.map_or(PickStatus::Unflagged, |meta| meta.pick);
    let label = metadata.and_then(|meta| match &meta.label {
        Label::Color(color) => Some(*color),
        _ => None,
    });
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        let mut action = None;
        ui.label(RichText::new(format!("{selected} selected")).color(theme::SECONDARY));
        ui.separator();
        for (flag, text, command) in [
            (PickStatus::Picked, "Pick", Action::Pick),
            (PickStatus::Rejected, "Reject", Action::Reject),
            (PickStatus::Unflagged, "Unflag", Action::Unflag),
        ] {
            if ui
                .add(theme::outlined_choice(RichText::new(text), pick == flag))
                .clicked()
            {
                action = Some(command);
            }
        }
        ui.separator();
        if let Some(rating) = stars_input(ui, rating, "Set star rating") {
            action = Some(Action::SetRating(rating));
        }
        ui.separator();
        for color in ColorLabel::ALL {
            let swatch = RichText::new("■").color(theme::label(color)).size(13.0);
            if ui
                .add(theme::outlined_choice(swatch, label == Some(color)))
                .on_hover_text(color.lightroom_name())
                .clicked()
            {
                action = Some(Action::ToggleLabel(color));
            }
        }
        ui.separator();
        ui.checkbox(auto_advance, "Auto-advance");

        action
    })
    .inner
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
        ui.label(RichText::new("Select a photo to see file details").color(theme::SECONDARY));
        return;
    };
    row(ui, "File", &entry.file_name);
    row(ui, "Format", &format!("{:?}", entry.format));
    row(
        ui,
        "File size",
        &format!("{:.1} MB", entry.size as f64 / 1_000_000.0),
    );
    if let Some(exif) = &entry.exif {
        if exif.dimensions != (0, 0) {
            row(
                ui,
                "Dimensions",
                &format!("{} × {}", exif.dimensions.0, exif.dimensions.1),
            );
        }
        for (key, value) in [
            ("Make", &exif.make),
            ("Camera", &exif.model),
            ("Lens", &exif.lens),
        ] {
            if let Some(value) = value {
                row(ui, key, value);
            }
        }
        if let Some(value) = exif.focal_length_mm {
            row(ui, "Focal length", &format!("{value:.1} mm"));
        }
        if let Some(value) = exif.aperture {
            row(ui, "Aperture", &format!("f/{value:.1}"));
        }
        if let Some(value) = exif.exposure {
            row(ui, "Exposure", &value.to_string());
        }
        if let Some(value) = exif.iso {
            row(ui, "ISO", &value.to_string());
        }
        if let Some(value) = exif.capture_time {
            row(ui, "Capture time", &value.to_string());
        }
    }
}

fn row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(
            vec2(76.0, 16.0),
            egui::Label::new(RichText::new(label).color(theme::SECONDARY)).truncate(),
        );
        ui.add(egui::Label::new(value).truncate()).on_hover_text(value);
    });
}

pub(crate) fn banner(ui: &mut Ui, message: &str) -> bool {
    Frame::NONE
        .fill(theme::ELEVATED)
        .show(ui, |ui| {
            ui.set_min_height(26.0);
            ui.horizontal_centered(|ui| {
                ui.label(message);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.small_button("×").clicked()
                })
                .inner
            })
            .inner
        })
        .inner
}

pub(crate) fn photo_status(ui: &mut Ui, session: &Session, pending: usize, read_only: bool) {
    ui.horizontal_centered(|ui| {
        if let Some(root) = &session.root {
            let path = root.display().to_string();
            let width = (ui.available_width() * 0.45).min(540.0);
            ui.add_sized(
                vec2(width, 16.0),
                egui::Label::new(RichText::new(&path).color(theme::SECONDARY)).truncate(),
            )
            .on_hover_text(path);
        }
        ui.label(format!("{} photos", session.view.len()));
        if session.view.len() < session.total
            && session.query.filter != cullr_core::Filter::default()
        {
            ui.label("Filtered");
        }
        if session.indexing {
            ui.label("Indexing…");
        } else if session.loaded_metadata < session.total {
            ui.label(format!(
                "Reading metadata {} / {}",
                session.loaded_metadata, session.total
            ));
        }
        let selected = session.selection.selected().len();
        if selected > 1 {
            ui.label(format!("{selected} selected"));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let status = if read_only {
                "XMP read-only"
            } else if pending > 0 {
                "Saving…"
            } else {
                "XMP synced"
            };
            ui.label(RichText::new(status).color(theme::SECONDARY));
        });
    });
}

pub(crate) fn background(color: Color32) -> Frame {
    Frame::NONE.fill(color)
}
