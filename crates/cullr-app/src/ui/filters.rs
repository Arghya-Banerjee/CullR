//! Composable filters and sort controls.

use cullr_core::{
    ColorLabel, Filter, FormatClass, PickStatus, Rating, RatingOp, SortDirection, SortKey,
    ViewQuery,
};
use egui::{Align, Align2, ComboBox, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, vec2};

use crate::{icons, theme, ui::widgets};

pub(crate) fn show(ui: &mut Ui, query: &mut ViewQuery) -> bool {
    let before = query.clone();
    ui.strong("Flags");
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
    rating_filter(ui, &mut query.filter);
    ui.add_space(4.0);
    ui.strong("Color labels");
    ui.horizontal(|ui| {
        let width = ((ui.available_width() - 4.0 * 3.0) / 5.0).max(24.0);
        ui.spacing_mut().item_spacing.x = 3.0;
        for (color, caption) in ColorLabel::ALL
            .into_iter()
            .zip(["Red", "Yellow", "Green", "Blue", "Purple"])
        {
            let (column, _) = ui.allocate_exact_size(vec2(width, 44.0), Sense::hover());
            let top =
                Rect::from_center_size(column.center_top() + vec2(0.0, 15.0), vec2(30.0, 30.0));
            let active = query.filter.labels.contains(&color);
            let clicked = ui
                .scope_builder(egui::UiBuilder::new().max_rect(top), |ui| {
                    widgets::dot(ui, theme::label(color), active, 22.0, 30.0, caption).clicked()
                })
                .inner;
            ui.painter().text(
                column.center_bottom(),
                Align2::CENTER_BOTTOM,
                caption,
                FontId::proportional(11.0),
                theme::SECTION,
            );
            if clicked && !query.filter.labels.remove(&color) {
                query.filter.labels.insert(color);
            }
        }
    });
    ui.add_space(4.0);
    ui.strong("Formats");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.spacing_mut().button_padding.x = 4.0;
        let width = ((ui.available_width() - 12.0) / 4.0).max(1.0);
        for (format, name) in [
            (FormatClass::Raw, "RAW"),
            (FormatClass::Heif, "HEIF"),
            (FormatClass::Jpeg, "JPEG"),
            (FormatClass::Other, "Other"),
        ] {
            let button = theme::outlined_choice(
                RichText::new(name).size(11.5),
                query.filter.formats.contains(&format),
            );
            if ui.add_sized(vec2(width, 28.0), button).clicked()
                && !query.filter.formats.remove(&format)
            {
                query.filter.formats.insert(format);
            }
        }
    });
    ui.add_space(4.0);
    ui.strong("Sort by");
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 30.0;
        let width = (ui.available_width() - 54.0).max(60.0);
        ComboBox::from_id_salt("sort_key")
            .width(width)
            .selected_text(sort_name(query.sort))
            .icon(dropdown_icon)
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
        let label = if ascending {
            "Ascending · reverse sort order"
        } else {
            "Descending · reverse sort order"
        };
        let (_, button) = ui.allocate_space(vec2(30.0, 30.0));
        if widgets::icon_button_at(
            ui,
            button,
            icons::draw_sort_arrows,
            "",
            label,
            widgets::IconButtonStyle::Standard,
        )
        .on_hover_text(label)
        .clicked()
        {
            query.direction = if ascending {
                SortDirection::Descending
            } else {
                SortDirection::Ascending
            };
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
        ui.painter().rect_filled(
            rect,
            6,
            if active {
                theme::ELEVATED
            } else {
                theme::HOVER
            },
        );
    }
    let (icon, tint): (icons::Icon, _) = match flag {
        PickStatus::Picked => (icons::draw_check_circle_filled, theme::GREEN),
        PickStatus::Unflagged => (icons::draw_flag_outline, theme::UNFLAG),
        PickStatus::Rejected => (icons::draw_x_circle_filled, theme::RED),
    };
    icon(
        ui.painter(),
        widgets::icon_rect(rect.left_center() + vec2(11.0, 0.0), 15.0),
        tint,
    );
    widgets::paint_text(
        ui.painter(),
        Rect::from_min_max(rect.min + vec2(24.0, 0.0), rect.max - vec2(15.0, 0.0)),
        label,
        FontId::proportional(12.5),
        if active {
            theme::PRIMARY
        } else {
            theme::SECONDARY
        },
    );
    if active {
        ui.painter().circle_stroke(
            rect.right_center() - vec2(8.0, 0.0),
            3.0,
            Stroke::new(1.0_f32, theme::SECTION),
        );
        ui.painter()
            .circle_filled(rect.right_center() - vec2(8.0, 0.0), 1.6, theme::SECTION);
    }
    response.clicked()
}

fn rating_filter(ui: &mut Ui, filter: &mut Filter) {
    let (previous_op, rating) = filter.rating.unwrap_or((RatingOp::AtLeast, Rating::ZERO));
    let mut op = previous_op;
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 24.0;
        ui.label(RichText::new("RATING").font(theme::semibold(11.0)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ComboBox::from_id_salt("rating_op")
                .selected_text(operator(op))
                .icon(dropdown_icon)
                .width(54.0)
                .show_ui(ui, |ui| {
                    for value in [RatingOp::Exactly, RatingOp::AtMost, RatingOp::AtLeast] {
                        if ui
                            .selectable_value(&mut op, value, operator(value))
                            .clicked()
                        {
                            ui.close();
                        }
                    }
                });
        });
    });
    if op != previous_op {
        filter.rating = Some((op, rating));
    }

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let width = ((ui.available_width() - 8.0) / 5.0).clamp(1.0, 36.0);
        for (index, label) in ["1 star", "2 stars", "3 stars", "4 stars", "5 stars"]
            .into_iter()
            .enumerate()
        {
            let Ok(value) = Rating::try_from(index as u8 + 1) else {
                continue;
            };
            let filled = filter
                .rating
                .is_some_and(|(_, threshold)| value.stars() <= threshold.stars());
            let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    ui.is_enabled(),
                    filled,
                    label,
                )
            });
            let star = widgets::icon_rect(rect.center(), (width - 3.0).clamp(1.0, 22.0));
            if filled {
                icons::draw_star_filled(ui.painter(), star, theme::YELLOW);
            } else {
                let tint = if response.hovered() || response.has_focus() {
                    theme::PRIMARY
                } else {
                    theme::SECONDARY
                };
                icons::draw_star_outline(ui.painter(), star, tint);
            }
            if response.double_clicked() && filter.rating == Some((op, value)) {
                filter.rating = Some((op, Rating::ZERO));
            } else if response.clicked() {
                filter.rating = Some((op, value));
            }
        }
    });

    if let Some((_, rating)) = filter.rating {
        ui.horizontal(|ui| {
            if rating == Rating::ZERO {
                ui.label("0 stars");
            }
            if ui.small_button("Clear rating").clicked() {
                filter.rating = None;
            }
        });
    }
}

fn dropdown_icon(ui: &Ui, rect: Rect, visuals: &egui::style::WidgetVisuals, _open: bool) {
    icons::draw_chevron_down(
        ui.painter(),
        widgets::icon_rect(rect.center(), 11.0),
        visuals.fg_stroke.color,
    );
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
