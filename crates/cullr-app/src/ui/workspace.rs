//! Loupe, culling toolbar, read-only photo info and status.

use cullr_core::{Action, ColorLabel, Keymap, Label, LibraryMetadata, PickStatus, Rating, ViewMode};
use egui::{
    Align, Align2, Color32, FontId, Frame, Layout, Rect, RichText, Sense, Stroke, Ui, UiBuilder,
    pos2, vec2,
};

use crate::{
    state::{
        session::Session,
        viewport::{Viewport, Zoom},
    },
    textures::Texture,
    theme,
    ui::{
        photo::{STAR_CONTROL_WIDTH, stars_input},
        widgets,
    },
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

const CONTROL_HEIGHT: f32 = 28.0;
const FLAG_GAP: f32 = 4.0;

#[derive(Clone, Copy)]
struct ControlSizes {
    flag: f32,
    dot: f32,
    auto: f32,
    gap: f32,
}

impl ControlSizes {
    const FULL: Self = Self {
        flag: 66.0,
        dot: 13.0,
        auto: 100.0,
        gap: 10.0,
    };
    const COMPACT: Self = Self {
        flag: 26.0,
        dot: 11.0,
        auto: 54.0,
        gap: 7.0,
    };

    fn width(self) -> f32 {
        3.0 * self.flag + 2.0 * FLAG_GAP
            + STAR_CONTROL_WIDTH
            + 5.0 * (self.dot + widgets::DOT_INSET)
            + self.auto
            + 3.0 * (2.0 * self.gap + 1.0)
    }
}

pub(crate) fn toolbar(
    ui: &mut Ui,
    session: &Session,
    mode: ViewMode,
    keys: &Keymap,
    auto_advance: &mut bool,
) -> Option<Action> {
    let bounds = ui.max_rect();
    let compact = bounds.width() < ControlSizes::FULL.width() + 144.0;
    let sizes = if compact { ControlSizes::COMPACT } else { ControlSizes::FULL };
    let controls_width = sizes.width().min((bounds.width() - 92.0).max(1.0));
    let controls = Rect::from_min_max(
        pos2(bounds.right() - controls_width, bounds.top()),
        bounds.right_bottom(),
    );
    let summary = Rect::from_min_max(
        bounds.min,
        pos2((controls.left() - 10.0).max(bounds.left()), bounds.bottom()),
    );
    ui.scope_builder(UiBuilder::new().max_rect(summary), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(summary));
        selection_summary(ui, session, mode);
    });
    let active = session.selection.active();
    let metadata = active.and_then(|id| session.catalog.metadata(id));
    ui.scope_builder(UiBuilder::new().max_rect(controls), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(controls));
        egui::ScrollArea::horizontal()
            .id_salt("culling_controls")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let action = ui
                        .add_enabled_ui(active.is_some(), |ui| {
                            culling_controls(ui, metadata, keys, sizes, compact)
                        })
                        .inner;
                    divider(ui, sizes.gap);
                    let text = match (compact, *auto_advance) {
                        (true, true) => "✓ Auto",
                        (true, false) => "Auto",
                        (false, true) => "✓ Auto-advance",
                        (false, false) => "Auto-advance",
                    };
                    let color = if *auto_advance { theme::PICK } else { theme::BODY };
                    let mut button = egui::Button::new(RichText::new(text).size(11.5).color(color))
                        .min_size(vec2(sizes.auto, CONTROL_HEIGHT))
                        .corner_radius(99);
                    if *auto_advance {
                        button = button.fill(theme::PICK_WELL)
                            .stroke(Stroke::new(1.0_f32, theme::PICK_BORDER));
                    }
                    if ui.add(button).on_hover_text("Auto-advance").clicked() {
                        *auto_advance = !*auto_advance;
                    }
                    action
                }).inner
            }).inner
    }).inner
}

fn selection_summary(ui: &mut Ui, session: &Session, mode: ViewMode) {
    let active = session.selection.active();
    let selected = if mode == ViewMode::Grid {
        session.selection.selected().len()
    } else if active.is_some() {
        1
    } else {
        0
    };
    let count = format!("{selected} of {} selected", session.view.len());
    let file = active.and_then(|id| session.catalog.entry(id)).map(|entry| &entry.file_name);
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(RichText::new(count).small().color(theme::SECTION));
        if let Some(file) = file {
            ui.label(RichText::new("•").small().color(theme::SECTION));
            ui.add(egui::Label::new(RichText::new(file).size(12.5).strong().color(theme::PRIMARY))
                .truncate())
                .on_hover_text(file);
        }
    });
}

fn culling_controls(
    ui: &mut Ui,
    metadata: Option<&LibraryMetadata>,
    keys: &Keymap,
    sizes: ControlSizes,
    compact: bool,
) -> Option<Action> {
    let rating = metadata.map_or(Rating::ZERO, |meta| meta.rating);
    let pick = metadata.map_or(PickStatus::Unflagged, |meta| meta.pick);
    let label = metadata.and_then(|meta| match &meta.label {
        Label::Color(color) => Some(*color),
        _ => None,
    });
    let mut action = None;
    for (index, (flag, text, command)) in [
        (PickStatus::Picked, "Pick", Action::Pick),
        (PickStatus::Rejected, "Reject", Action::Reject),
        (PickStatus::Unflagged, "Unflag", Action::Unflag),
    ].into_iter().enumerate() {
        if index > 0 {
            ui.add_space(FLAG_GAP);
        }
        let chord = keys.bindings().filter(|&(_, bound)| bound == command)
            .map(|(chord, _)| chord.to_string()).min();
        let glyph = chord.as_deref().filter(|key| key.len() == 1);
        let response = flag_button(ui, flag, pick == flag, text, glyph, sizes, compact);
        if response.on_hover_text(chord.map_or_else(|| text.to_owned(), |key| format!("{text} · {key}")))
            .clicked()
        {
            action = Some(command);
        }
    }
    divider(ui, sizes.gap);
    if let Some(rating) = stars_input(ui, rating, "Set star rating") {
        action = Some(Action::SetRating(rating));
    }
    divider(ui, sizes.gap);
    for color in ColorLabel::ALL {
        if widgets::dot(ui, theme::label(color), label == Some(color), sizes.dot, color.lightroom_name())
            .clicked()
        {
            action = Some(Action::ToggleLabel(color));
        }
    }
    action
}

fn divider(ui: &mut Ui, gap: f32) {
    ui.add_space(gap);
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, 18.0), Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), Stroke::new(1.0_f32, theme::TOOL_RULE));
    ui.add_space(gap);
}

fn flag_button(
    ui: &mut Ui,
    flag: PickStatus,
    active: bool,
    label: &str,
    key: Option<&str>,
    sizes: ControlSizes,
    compact: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(sizes.flag, CONTROL_HEIGHT), Sense::click());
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
            ui.painter(), Rect::from_center_size(center, vec2(18.0, 18.0)), 4, well, border,
        );
        ui.painter().text(
            center, Align2::CENTER_CENTER, key.unwrap_or(fallback),
            FontId::monospace(11.0), semantic,
        );
    }
    if !compact {
        let x = if key.is_some() { rect.left() + 27.0 } else { rect.left() + 8.0 };
        ui.painter().text(
            egui::pos2(x, rect.center().y), Align2::LEFT_CENTER, label,
            FontId::proportional(12.5), theme::PRIMARY,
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
        ui.spacing_mut().item_spacing.x = 5.0;
        let (column, _) = ui.allocate_exact_size(vec2(84.0, 17.0), Sense::hover());
        ui.painter().text(
            column.left_center(),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.5),
            theme::FIELD_LABEL,
        );
        ui.add(egui::Label::new(RichText::new(value).size(12.5).color(theme::BODY)).truncate())
            .on_hover_text(value);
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
        ui.allocate_ui_with_layout(vec2(width, 26.0), Layout::left_to_right(Align::Center), |ui| {
            let Some(root) = &session.root else {
                return;
            };
            let path = root.display().to_string();
            let count = format!("{} photos", session.total);
            let detail = if session.indexing {
                "Indexing…".to_owned()
            } else if session.loaded_metadata < session.total {
                format!("Reading metadata {} / {}", session.loaded_metadata, session.total)
            } else if session.view.len() != session.total {
                format!("{} shown", session.view.len())
            } else {
                String::new()
            };
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let measure = |text: &str| ui.painter()
                    .layout_no_wrap(text.to_owned(), FontId::proportional(11.0), theme::SECTION)
                    .size().x;
                let count_width = measure(&count) + measure("•") + 12.0;
                let detail_width = if detail.is_empty() { 0.0 } else { measure(&detail) + 12.0 };
                let path_width = measure(&path).min((width - count_width - detail_width).max(1.0));
                ui.add_sized(
                    vec2(path_width, 16.0),
                    egui::Label::new(RichText::new(&path).small().color(theme::SECTION)).truncate(),
                ).on_hover_text(path);
                ui.label(RichText::new("•").small().color(theme::SECTION));
                ui.label(RichText::new(count).small().color(theme::SECTION));
                if !detail.is_empty() {
                    ui.add(egui::Label::new(RichText::new(detail).small().color(theme::MUTED)).truncate());
                }
            });
        });
    });
}

pub(crate) fn background(color: Color32) -> Frame {
    Frame::NONE.fill(color)
}
