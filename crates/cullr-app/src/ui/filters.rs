//! Composable filter and sort controls.

use cullr_core::{
    ColorLabel, Filter, FormatClass, PickStatus, Rating, RatingOp, SortDirection, SortKey,
    ViewQuery,
};
use egui::{ComboBox, Ui};

use crate::{theme, ui::photo::stars_input};

pub(crate) fn show(ui: &mut Ui, query: &mut ViewQuery) -> bool {
    let before = query.clone();
    ui.strong("Flags");
    for (flag, label) in [
        (PickStatus::Picked, "Picked"),
        (PickStatus::Unflagged, "Unflagged"),
        (PickStatus::Rejected, "Rejected"),
    ] {
        let mut selected = query.filter.flags.contains(&flag);
        if ui.checkbox(&mut selected, label).changed() {
            if selected {
                query.filter.flags.insert(flag);
            } else {
                query.filter.flags.remove(&flag);
            }
        }
    }
    ui.add_space(4.0);
    ui.strong("Rating");
    let mut op = query.filter.rating.map(|(op, _)| op);
    let mut rating = query
        .filter
        .rating
        .map_or(Rating::ZERO, |(_, rating)| rating);
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt("rating_op")
            .selected_text(op.map_or("Any", operator))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut op, None, "Any");
                for value in [RatingOp::AtLeast, RatingOp::Exactly, RatingOp::AtMost] {
                    ui.selectable_value(&mut op, Some(value), operator(value));
                }
            });
        if let Some(new) = stars_input(ui, rating, "rating_filter") {
            rating = new;
            if op.is_none() {
                op = Some(RatingOp::AtLeast);
            }
        }
    });
    query.filter.rating = op.map(|op| (op, rating));
    ui.add_space(4.0);
    ui.strong("Color labels");
    ui.horizontal_wrapped(|ui| {
        for color in ColorLabel::ALL {
            let text = egui::RichText::new("■").color(theme::label(color));
            if ui
                .selectable_label(query.filter.labels.contains(&color), text)
                .on_hover_text(color.lightroom_name())
                .clicked()
                && !query.filter.labels.remove(&color)
            {
                query.filter.labels.insert(color);
            }
        }
    });
    ui.add_space(4.0);
    ui.strong("Formats");
    ui.horizontal_wrapped(|ui| {
        for (format, name) in [
            (FormatClass::Raw, "RAW"),
            (FormatClass::Heif, "HEIF"),
            (FormatClass::Jpeg, "JPEG"),
            (FormatClass::Other, "Other"),
        ] {
            if ui
                .selectable_label(query.filter.formats.contains(&format), name)
                .clicked()
                && !query.filter.formats.remove(&format)
            {
                query.filter.formats.insert(format);
            }
        }
    });
    ui.separator();
    ui.strong("Sort by");
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt("sort_key")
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
            .small_button(if ascending { "↑" } else { "↓" })
            .on_hover_text("Reverse sort order")
            .clicked()
        {
            query.direction = if ascending {
                SortDirection::Descending
            } else {
                SortDirection::Ascending
            };
        }
    });
    if ui.button("Clear filters").clicked() {
        query.filter = Filter::default();
        query.search.clear();
    }
    *query != before
}

fn operator(op: RatingOp) -> &'static str {
    match op {
        RatingOp::AtLeast => "≥",
        RatingOp::Exactly => "=",
        RatingOp::AtMost => "≤",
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
