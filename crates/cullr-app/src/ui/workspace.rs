//! Loupe, culling toolbar, read-only photo info and status.

use cullr_core::{Action, ColorLabel, Keymap, Label, PickStatus, Rating, ViewMode};
use egui::{Align, Align2, Color32, FontId, Frame, Layout, Rect, RichText, Sense, Stroke, Ui, vec2};

use crate::{
    state::{
        session::Session,
        viewport::{Viewport, Zoom},
    },
    textures::Texture,
    theme,
    ui::{photo::stars_input, widgets},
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
    session: &Session,
    mode: ViewMode,
    keys: &Keymap,
    auto_advance: &mut bool,
) -> Option<Action> {
    let active = session.selection.active();
    let metadata = active.and_then(|id| session.catalog.metadata(id));
    let rating = metadata.map_or(Rating::ZERO, |meta| meta.rating);
    let pick = metadata.map_or(PickStatus::Unflagged, |meta| meta.pick);
    let label = metadata.and_then(|meta| match &meta.label {
        Label::Color(color) => Some(*color),
        _ => None,
    });
    let total = session.view.len();
    let count = if mode == ViewMode::Grid {
        session.selection.selected().len()
    } else if active.is_some() {
        1
    } else {
        0
    };
    let file = active
        .and_then(|id| session.catalog.entry(id))
        .map(|entry| entry.file_name.as_str());
    let width = ui.available_width();
    let compact = width < 700.0;
    let selection_width = (width - if compact { 430.0 } else { 592.0 }).max(82.0);
    egui::ScrollArea::horizontal()
        .id_salt("culling_controls")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let text = file.map_or_else(
                    || format!("{count} of {total} selected"),
                    |file| format!("{count} of {total} selected • {file}"),
                );
                ui.add_sized(
                    vec2(selection_width, 26.0),
                    egui::Label::new(RichText::new(&text).small().color(theme::SECTION))
                        .truncate(),
                )
                .on_hover_text(text);
                ui.separator();
                let mut action = None;
                ui.add_enabled_ui(active.is_some(), |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (flag, text, command) in [
                            (PickStatus::Picked, "Pick", Action::Pick),
                            (PickStatus::Rejected, "Reject", Action::Reject),
                            (PickStatus::Unflagged, "Unflag", Action::Unflag),
                        ] {
                            let chord = keys.bindings()
                                .filter(|&(_, bound)| bound == command)
                                .map(|(chord, _)| chord.to_string())
                                .min();
                            let glyph = chord.as_deref().filter(|key| key.len() == 1);
                            if flag_button(ui, flag, pick == flag, text, glyph, compact)
                                .on_hover_text(chord.map_or_else(|| text.to_owned(), |key| format!("{text} · {key}")))
                                .clicked()
                            {
                                action = Some(command);
                            }
                        }
                        ui.separator();
                        if let Some(rating) = Frame::NONE
                            .fill(theme::INPUT)
                            .stroke(Stroke::new(1.0_f32, theme::CONTROL_BORDER))
                            .corner_radius(6)
                            .inner_margin(egui::Margin::symmetric(4, 4))
                            .show(ui, |ui| stars_input(ui, rating, "Set star rating"))
                            .inner
                        {
                            action = Some(Action::SetRating(rating));
                        }
                        ui.separator();
                        for color in ColorLabel::ALL {
                            if widgets::dot(
                                ui, theme::label(color), label == Some(color), if compact { 11.0 } else { 13.0 }, color.lightroom_name(),
                            ).clicked() {
                                action = Some(Action::ToggleLabel(color));
                            }
                        }
                    });
                });
                ui.separator();
                let auto_label = if compact && *auto_advance {
                    RichText::new("✓ Auto").color(theme::PICK)
                } else if compact {
                    RichText::new("Auto")
                } else if *auto_advance {
                    RichText::new("✓ Auto-advance").color(theme::PICK)
                } else {
                    RichText::new("Auto-advance")
                };
                let mut auto = egui::Button::new(auto_label.size(11.5))
                    .min_size(vec2(if compact { 53.0 } else { 96.0 }, 26.0));
                if *auto_advance {
                    auto = auto.fill(theme::PICK_WELL).stroke(Stroke::new(1.0_f32, theme::PICK_BORDER));
                }
                if ui.add(auto).on_hover_text("Auto-advance").clicked() {
                    *auto_advance = !*auto_advance;
                }
                action
            }).inner
        }).inner
}

fn flag_button(
    ui: &mut Ui,
    flag: PickStatus,
    active: bool,
    label: &str,
    key: Option<&str>,
    compact: bool,
) -> egui::Response {
    let width = if compact { 25.0 } else { 72.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), active, label)
    });
    let (semantic, well, border) = match flag {
        PickStatus::Picked => (theme::PICK, theme::PICK_WELL, theme::PICK_BORDER),
        PickStatus::Rejected => (theme::REJECT, theme::REJECT_WELL, theme::REJECT_BORDER),
        PickStatus::Unflagged => (theme::UNFLAG, theme::UNFLAG_WELL, theme::UNFLAG_BORDER),
    };
    let fill = if response.hovered() { theme::HOVER } else if active { well } else { theme::CONTROL };
    widgets::surface(
        ui.painter(), rect, 6, fill,
        if active || response.has_focus() { border } else { theme::CONTROL_BORDER },
    );
    let center = if compact { rect.center() } else { rect.left_center() + vec2(14.0, 0.0) };
    let fallback = match flag {
        PickStatus::Picked => "✓",
        PickStatus::Rejected => "×",
        PickStatus::Unflagged => "○",
    };
    if compact || key.is_some() {
        widgets::surface(
            ui.painter(), Rect::from_center_size(center, vec2(17.0, 17.0)), 4, well, border,
        );
        ui.painter().text(
            center, Align2::CENTER_CENTER, key.unwrap_or(fallback),
            FontId::monospace(10.5), semantic,
        );
    }
    if !compact {
        let x = if key.is_some() { rect.left() + 27.0 } else { rect.left() + 8.0 };
        ui.painter().text(
            egui::pos2(x, rect.center().y), Align2::LEFT_CENTER, label,
            FontId::proportional(12.0), theme::PRIMARY,
        );
    }
    response
}

pub(crate) fn zoom_buttons(ui: &mut Ui, viewport: &mut Viewport) {
    for (zoom, label) in [(Zoom::Fit, "Fit"), (Zoom::Fill, "Fill"), (Zoom::One, "1:1")] {
        ui.selectable_value(&mut viewport.zoom, zoom, label);
    }
}

pub(crate) fn info(ui: &mut Ui, session: &Session) {
    let Some(entry) = session.selection.active().and_then(|id| session.catalog.entry(id)) else {
        ui.small("Select a photo to see file details");
        return;
    };
    ui.add(egui::Label::new(RichText::new(&entry.file_name).size(13.5).strong()).truncate())
        .on_hover_text(&entry.file_name);
    let mut summary = format!("{:?} • {:.1} MB", entry.format, entry.size as f64 / 1_000_000.0);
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
    for (key, value) in [("Make", &exif.make), ("Camera", &exif.model), ("Lens", &exif.lens)] {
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

fn row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(
            vec2(79.0, 17.0),
            egui::Label::new(RichText::new(label).color(theme::SECONDARY)).truncate(),
        );
        ui.add(egui::Label::new(RichText::new(value).small()).truncate()).on_hover_text(value);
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

pub(crate) fn photo_status(
    ui: &mut Ui,
    session: &Session,
    pending: usize,
    read_only: bool,
    failed: bool,
    filmstrip_collapsed: &mut bool,
) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let (status, color) = if read_only {
            ("Read-only", theme::REJECT)
        } else if failed {
            ("Write failed", theme::REJECT)
        } else if pending > 0 {
            ("Saving…", theme::STAR)
        } else if session.root.is_some() {
            ("Synced", theme::PICK)
        } else {
            ("Idle", theme::MUTED)
        };
        ui.label(RichText::new(status).small().color(color));
        let (mark, _) = ui.allocate_exact_size(vec2(6.0, 12.0), Sense::hover());
        ui.painter().circle_filled(mark.center(), 2.5, color);
        ui.label(RichText::new("XMP").small().color(theme::SECTION));
        ui.separator();
        let toggle = if *filmstrip_collapsed { "▴" } else { "▾" };
        let hint = if *filmstrip_collapsed { "Show filmstrip" } else { "Hide filmstrip" };
        if ui.small_button(toggle).on_hover_text(hint).clicked() {
            *filmstrip_collapsed = !*filmstrip_collapsed;
        }
        let width = ui.available_width().max(0.0);
        ui.allocate_ui_with_layout(vec2(width, 22.0), Layout::left_to_right(Align::Center), |ui| {
            let Some(root) = &session.root else {
                return;
            };
            let path = root.display().to_string();
            let count = format!("• {} photos", session.total);
            let detail = if session.indexing {
                "Indexing…".to_owned()
            } else if session.loaded_metadata < session.total {
                format!("Reading metadata {} / {}", session.loaded_metadata, session.total)
            } else if session.view.len() != session.total {
                format!("{} shown", session.view.len())
            } else {
                String::new()
            };
            let path_width = (ui.available_width() - if detail.is_empty() { 80.0 } else { 250.0 })
                .clamp(0.0, 620.0);
            ui.add_sized(
                vec2(path_width, 16.0),
                egui::Label::new(RichText::new(&path).small().color(theme::SECTION)).truncate(),
            ).on_hover_text(path);
            ui.label(RichText::new(count).small().color(theme::SECTION));
            if !detail.is_empty() {
                ui.label(RichText::new(detail).small().color(theme::MUTED));
            }
        });
    });
}

pub(crate) fn background(color: Color32) -> Frame {
    Frame::NONE.fill(color)
}
