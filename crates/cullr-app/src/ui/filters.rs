//! Composable filters with counts from the active folder and sort controls.

use cullr_core::{
    ColorLabel, Filter, FormatClass, PickStatus, Rating, RatingOp, SortDirection, SortKey, ViewQuery,
};
use egui::{Align, Align2, ComboBox, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, vec2};

use crate::{theme, ui::widgets};

pub(crate) fn show(ui: &mut Ui, query: &mut ViewQuery, counts: &[usize; 6]) -> bool {
    let before = query.clone();
    ui.horizontal(|ui| {
        ui.strong("Flags");
        if query.filter != Filter::default() || !query.search.is_empty() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("Clear").on_hover_text("Clear filters and search").clicked() {
                    query.filter = Filter::default();
                    query.search.clear();
                }
            });
        }
    });
    for (flag, label) in [
        (PickStatus::Picked, "Picked"),
        (PickStatus::Unflagged, "Unflagged"),
        (PickStatus::Rejected, "Rejected"),
    ] {
        let active = query.filter.flags.contains(&flag);
        if flag_row(ui, flag, label, active) && !query.filter.flags.remove(&flag) {
            query.filter.flags.insert(flag);
        }
    }
    ui.add_space(4.0);
    ui.strong("Rating");
    rating_filter(ui, &mut query.filter, counts);
    ui.add_space(4.0);
    ui.strong("Color labels");
    ui.horizontal(|ui| {
        let width = ((ui.available_width() - 4.0 * 3.0) / 5.0).max(24.0);
        ui.spacing_mut().item_spacing.x = 3.0;
        for (color, caption) in ColorLabel::ALL.into_iter().zip(["Red", "Yellow", "Green", "Blue", "Purple"]) {
            let (column, _) = ui.allocate_exact_size(vec2(width, 44.0), Sense::hover());
            let top = Rect::from_center_size(column.center_top() + vec2(0.0, 14.0), vec2(28.0, 28.0));
            let active = query.filter.labels.contains(&color);
            let clicked = ui.scope_builder(egui::UiBuilder::new().max_rect(top), |ui| {
                widgets::dot(ui, theme::label(color), active, 20.0, caption).clicked()
            }).inner;
            ui.painter().text(
                column.center_bottom(),
                Align2::CENTER_BOTTOM,
                caption,
                FontId::proportional(10.0),
                theme::SECTION,
            );
            if clicked && !query.filter.labels.remove(&color) {
                query.filter.labels.insert(color);
            }
        }
    });
    ui.add_space(4.0);
    ui.strong("Formats");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (format, name) in [
            (FormatClass::Raw, "RAW"),
            (FormatClass::Heif, "HEIF"),
            (FormatClass::Jpeg, "JPEG"),
            (FormatClass::Other, "Other"),
        ] {
            if ui
                .add(theme::outlined_choice(
                    RichText::new(name).size(11.0),
                    query.filter.formats.contains(&format),
                ))
                .clicked()
                && !query.filter.formats.remove(&format)
            {
                query.filter.formats.insert(format);
            }
        }
    });
    ui.add_space(4.0);
    ui.strong("Sort by");
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 54.0).max(60.0);
        ComboBox::from_id_salt("sort_key")
            .width(width)
            .selected_text(sort_name(query.sort))
            .show_ui(ui, |ui| {
                for key in [
                    SortKey::CaptureTime,
                    SortKey::FileName,
                    SortKey::Rating,
                    SortKey::FileSize,
                    SortKey::Modified,
                ] {
                    ui.selectable_value(&mut query.sort, key, sort_name(key));
                }
            });
        let ascending = query.direction == SortDirection::Ascending;
        if ui
            .add(egui::Button::new(if ascending { "↑" } else { "↓" }).min_size(vec2(30.0, 30.0)))
            .on_hover_text("Reverse sort order")
            .clicked()
        {
            query.direction = if ascending { SortDirection::Descending } else { SortDirection::Ascending };
        }
    });
    *query != before
}

fn flag_row(ui: &mut Ui, flag: PickStatus, label: &str, active: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), active, label)
    });
    if active || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 6, if active { theme::ELEVATED } else { theme::HOVER });
    }
    let center = rect.left_center() + vec2(11.0, 0.0);
    let (glyph, color) = match flag {
        PickStatus::Picked => ("✓", theme::PICK),
        PickStatus::Unflagged => ("⚑", theme::UNFLAG),
        PickStatus::Rejected => ("×", theme::REJECT),
    };
    if flag != PickStatus::Unflagged {
        ui.painter().circle_filled(center, 7.0, color);
    }
    ui.painter().text(
        center, Align2::CENTER_CENTER, glyph, FontId::proportional(12.0),
        if flag == PickStatus::Unflagged { color } else { theme::STATUS },
    );
    ui.painter().text(
        rect.left_center() + vec2(24.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        if active { theme::PRIMARY } else { theme::SECONDARY },
    );
    if active {
        ui.painter().circle_stroke(
            rect.right_center() - vec2(8.0, 0.0), 3.0, Stroke::new(1.0_f32, theme::SECTION),
        );
        ui.painter().circle_filled(rect.right_center() - vec2(8.0, 0.0), 1.6, theme::SECTION);
    }
    response.clicked()
}

fn rating_filter(ui: &mut Ui, filter: &mut Filter, counts: &[usize; 6]) {
    let (mut op, mut rating) = filter.rating.unwrap_or((RatingOp::AtLeast, Rating::ZERO));
    let mut active = filter.rating.is_some();
    ui.horizontal(|ui| {
        ComboBox::from_id_salt("rating_op")
            .selected_text(operator(op))
            .width(84.0)
            .show_ui(ui, |ui| {
                for value in [RatingOp::AtLeast, RatingOp::Exactly, RatingOp::AtMost] {
                    if ui.selectable_value(&mut op, value, operator(value)).changed() {
                        active = true;
                    }
                }
            });
        if ui.add(theme::outlined_choice(RichText::new("Any"), !active)).clicked() {
            active = false;
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for stars in [1u8, 2, 3, 4, 5, 0] {
            let Ok(value) = Rating::try_from(stars) else {
                continue;
            };
            let count = counts[usize::from(stars)];
            let is_selected = active && rating == value;
            let number = if stars == 0 { "0".to_owned() } else { format!("★ {stars}") };
            let mut text = egui::text::LayoutJob::default();
            text.append(&number, 0.0, egui::text::TextFormat {
                font_id: FontId::proportional(12.0),
                color: if stars == 0 { theme::SECONDARY } else { theme::STAR },
                ..Default::default()
            });
            text.append(&count.to_string(), 5.0, egui::text::TextFormat {
                font_id: FontId::monospace(10.0),
                color: theme::SECTION,
                ..Default::default()
            });
            let mut button = egui::Button::new(text).min_size(vec2(43.0, 24.0));
            if is_selected {
                button = button
                    .fill(theme::ELEVATED)
                    .stroke(Stroke::new(1.0_f32, theme::ACTIVE_BORDER));
            }
            if ui.add(button)
                .on_hover_text(format!("{count} photos rated exactly {stars} in this folder"))
                .clicked()
            {
                if !active && value == Rating::ZERO {
                    op = RatingOp::Exactly;
                }
                active = !is_selected;
                rating = value;
            }
        }
    });
    filter.rating = active.then_some((op, rating));
}

fn operator(op: RatingOp) -> &'static str {
    match op {
        RatingOp::AtLeast => "At least",
        RatingOp::Exactly => "Exactly",
        RatingOp::AtMost => "At most",
    }
}

fn sort_name(key: SortKey) -> &'static str {
    match key {
        SortKey::CaptureTime => "Capture time",
        SortKey::FileName => "File name",
        SortKey::Rating => "Rating",
        SortKey::FileSize => "File size",
        SortKey::Modified => "Modified",
    }
}
