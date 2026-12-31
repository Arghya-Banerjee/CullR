//! Selection summary, centered culling controls, and the auto-advance toggle.

use cullr_core::{Action, ColorLabel, Keymap, Label, LibraryMetadata, PickStatus, Rating, ViewMode};
use egui::{Align2, FontId, Rect, Response, RichText, Sense, Stroke, Ui, UiBuilder, pos2, vec2};

use crate::{
    state::session::Session,
    theme,
    ui::{
        photo::{STAR_CONTROL_WIDTH, stars_input},
        widgets,
    },
};

const CONTROL_HEIGHT: f32 = 30.0;
const FLAG_GAP: f32 = 6.0;
const COLOR_INSET: f32 = 1.0;
const ZONE_GAP: f32 = 8.0;
const FULL_AUTO_WIDTH: f32 = 132.0;
const COMPACT_AUTO_WIDTH: f32 = 70.0;

#[derive(Clone, Copy)]
struct ControlSizes {
    flag_widths: [f32; 3],
    dot: f32,
    dot_slot: f32,
    divider_gap: f32,
}

impl ControlSizes {
    const FULL: Self = Self {
        flag_widths: [70.0, 83.0, 84.0],
        dot: 16.0,
        dot_slot: 23.0,
        divider_gap: 12.0,
    };
    const COMPACT: Self = Self {
        flag_widths: [30.0; 3],
        dot: 13.0,
        dot_slot: 20.0,
        divider_gap: 6.0,
    };

    fn width(self) -> f32 {
        self.flag_widths.iter().sum::<f32>()
            + 2.0 * FLAG_GAP
            + STAR_CONTROL_WIDTH
            + 5.0 * self.dot_slot + 2.0 * COLOR_INSET
            + 2.0 * (2.0 * self.divider_gap + 1.0)
    }
}

struct Zones {
    summary: Rect,
    controls: Rect,
    advance: Rect,
}

fn zones(bounds: Rect, content_width: f32) -> Zones {
    let minimum_side = COMPACT_AUTO_WIDTH.min(bounds.width() * 0.25);
    let max_controls = (bounds.width() - 2.0 * (minimum_side + ZONE_GAP)).max(0.0);
    let controls = Rect::from_center_size(
        bounds.center(),
        vec2(content_width.min(max_controls), bounds.height()),
    );
    Zones {
        summary: Rect::from_min_max(
            bounds.min,
            pos2((controls.left() - ZONE_GAP).max(bounds.left()), bounds.bottom()),
        ),
        controls,
        advance: Rect::from_min_max(
            pos2((controls.right() + ZONE_GAP).min(bounds.right()), bounds.top()),
            bounds.max,
        ),
    }
}

/// Paint the toolbar and return an edit action when the user applies a culling control.
pub(crate) fn show(
    ui: &mut Ui,
    session: &Session,
    mode: ViewMode,
    keys: &Keymap,
    auto_advance: &mut bool,
) -> Option<Action> {
    let bounds = ui.max_rect();
    let compact = bounds.width() < ControlSizes::FULL.width()
        + 2.0 * (COMPACT_AUTO_WIDTH + ZONE_GAP);
    let sizes = if compact {
        ControlSizes::COMPACT
    } else {
        ControlSizes::FULL
    };
    let zones = zones(bounds, sizes.width());
    ui.scope_builder(UiBuilder::new().max_rect(zones.summary), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(zones.summary));
        selection_summary(ui, session, mode);
    });

    let active = session.selection.active();
    let metadata = active.and_then(|id| session.catalog.metadata(id));
    let action = ui
        .scope_builder(UiBuilder::new().max_rect(zones.controls), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(zones.controls));
            egui::ScrollArea::horizontal()
                .id_salt("culling_controls")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_enabled_ui(active.is_some(), |ui| {
                            culling_controls(ui, metadata, keys, sizes, compact)
                        })
                        .inner
                    })
                    .inner
                })
                .inner
        })
        .inner;
    if advance_button(ui, zones.advance, *auto_advance).clicked() {
        *auto_advance = !*auto_advance;
    }
    action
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
    let total = session.view.len();
    let count = format!("{selected} of {total} selected");
    let file = active
        .and_then(|id| session.catalog.entry(id))
        .map(|entry| entry.file_name.as_str());
    let width = ui.available_width();
    let count_width = ui
        .painter()
        .layout_no_wrap(count.clone(), FontId::proportional(12.0), theme::SECTION)
        .size()
        .x;
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if width < count_width {
            ui.label(RichText::new(format!("{selected}/{total}")).size(12.0).color(theme::SECTION))
                .on_hover_text(file.map_or_else(|| count.clone(), |file| format!("{count} • {file}")));
            return;
        }
        let count = ui.label(RichText::new(count).size(12.0).color(theme::SECTION));
        if width < count_width + 22.0 {
            if let Some(file) = file {
                count.on_hover_text(file);
            }
            return;
        }
        if let Some(file) = file {
            ui.label(RichText::new("•").size(12.0).color(theme::CHEVRON));
            let filename = RichText::new(file).size(12.5).strong().color(theme::PRIMARY);
            ui.add(egui::Label::new(filename).truncate()).on_hover_text(file);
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
    ]
    .into_iter()
    .enumerate()
    {
        if index > 0 {
            ui.add_space(FLAG_GAP);
        }
        let chord = keys
            .bindings()
            .filter(|&(_, bound)| bound == command)
            .map(|(chord, _)| chord.to_string())
            .min();
        let glyph = chord.as_deref().filter(|key| key.len() == 1);
        let response = flag_button(ui, flag, pick == flag, text, glyph, sizes.flag_widths[index], compact);
        let hint = chord.map_or_else(|| text.to_owned(), |key| format!("{text} · {key}"));
        if response.on_hover_text(hint).clicked() {
            action = Some(command);
        }
    }
    divider(ui, sizes.divider_gap);
    if let Some(rating) = stars_input(ui, rating, "Set star rating") {
        action = Some(Action::SetRating(rating));
    }
    divider(ui, sizes.divider_gap);
    ui.add_space(COLOR_INSET);
    for color in ColorLabel::ALL {
        let response = widgets::dot(
            ui,
            theme::label(color),
            label == Some(color),
            sizes.dot,
            sizes.dot_slot,
            color.lightroom_name(),
        );
        if response.clicked() {
            action = Some(Action::ToggleLabel(color));
        }
    }
    ui.add_space(COLOR_INSET);
    action
}

fn divider(ui: &mut Ui, gap: f32) {
    ui.add_space(gap);
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, 20.0), Sense::hover());
    ui.painter()
        .vline(rect.center().x, rect.y_range(), Stroke::new(1.0_f32, theme::TOOL_RULE));
    ui.add_space(gap);
}

fn flag_button(
    ui: &mut Ui,
    flag: PickStatus,
    active: bool,
    label: &str,
    key: Option<&str>,
    width: f32,
    compact: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), active, label)
    });
    let (semantic, well, border, fallback) = match flag {
        PickStatus::Picked => (theme::PICK_KEY, theme::PICK_WELL, theme::PICK_BORDER, "✓"),
        PickStatus::Rejected => (theme::REJECT, theme::REJECT_WELL, theme::REJECT_BORDER, "×"),
        PickStatus::Unflagged => (theme::UNFLAG, theme::UNFLAG_WELL, theme::UNFLAG_BORDER, "○"),
    };
    let fill = if response.hovered() {
        theme::HOVER
    } else if active {
        well
    } else {
        theme::ACTION_CONTROL
    };
    let outline = if active || response.has_focus() { border } else { theme::ACTION_BORDER };
    widgets::surface(ui.painter(), rect, 6, fill, outline);
    let center = if compact { rect.center() } else { rect.left_center() + vec2(19.0, 0.0) };
    if compact || key.is_some() {
        widgets::surface(
            ui.painter(),
            Rect::from_center_size(center, vec2(18.0, 18.0)),
            4,
            well,
            border,
        );
        let glyph = RichText::new(key.unwrap_or(fallback)).monospace().size(11.0)
            .strong().color(semantic);
        let galley = egui::WidgetText::from(glyph)
            .into_galley(ui, None, 18.0, egui::TextStyle::Monospace);
        ui.painter().galley(center - galley.size() / 2.0, galley, semantic);
    }
    if !compact {
        let x = rect.left() + if key.is_some() { 34.0 } else { 10.0 };
        ui.painter().text(
            pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.5),
            theme::BODY,
        );
    }
    response
}

fn advance_button(ui: &mut Ui, area: Rect, active: bool) -> Response {
    let full = area.width() >= FULL_AUTO_WIDTH;
    let width = (if full { FULL_AUTO_WIDTH } else { COMPACT_AUTO_WIDTH }).min(area.width());
    let rect = Rect::from_center_size(
        area.right_center() - vec2(width / 2.0, 0.0),
        vec2(width, CONTROL_HEIGHT),
    );
    let mut label = egui::text::LayoutJob::default();
    label.append(
        if full {
            "Auto-advance"
        } else if width >= 54.0 {
            "Auto"
        } else if active {
            "✓"
        } else {
            "A"
        },
        0.0,
        egui::text::TextFormat {
            font_id: FontId::proportional(12.5),
            color: if active { theme::PRIMARY } else { theme::UNFLAG },
            ..Default::default()
        },
    );
    if active && width >= 54.0 {
        label.append(
            "✓",
            6.0,
            egui::text::TextFormat {
                font_id: FontId::proportional(12.5),
                color: theme::PICK,
                ..Default::default()
            },
        );
    }
    let (fill, border) = if active {
        (theme::AUTO_WELL, theme::AUTO_BORDER)
    } else {
        (theme::ACTION_CONTROL, theme::ACTION_BORDER)
    };
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.spacing_mut().button_padding.x = if width >= 54.0 { 12.0 } else { 5.0 };
        ui.put(
            rect,
            egui::Button::new(label)
                .min_size(rect.size())
                .corner_radius(6)
                .fill(fill)
                .stroke(Stroke::new(1.0_f32, border)),
        )
        .on_hover_text("Auto-advance")
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_the_culling_group_between_equal_side_zones() {
        let bounds = Rect::from_min_size(pos2(240.0, 0.0), vec2(1000.0, 36.0));
        let size = ControlSizes::FULL.width();
        let zones = zones(bounds, size);

        assert_eq!(zones.controls.center().x, bounds.center().x);
        assert_eq!(zones.controls.width(), size);
        assert_eq!(zones.summary.width(), zones.advance.width());
        assert_eq!(zones.summary.left(), bounds.left());
        assert_eq!(zones.advance.right(), bounds.right());
    }

    #[test]
    fn keeps_side_zones_clear_when_controls_need_to_scroll() {
        let bounds = Rect::from_min_size(pos2(320.0, 0.0), vec2(248.0, 36.0));
        let size = ControlSizes::COMPACT.width();
        let zones = zones(bounds, size);

        assert_eq!(zones.controls.center().x, bounds.center().x);
        assert!(zones.controls.width() < size);
        assert_eq!(zones.summary.right() + ZONE_GAP, zones.controls.left());
        assert_eq!(zones.controls.right() + ZONE_GAP, zones.advance.left());
    }
}
