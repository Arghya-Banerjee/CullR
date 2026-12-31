//! Composable filters with counts from the active folder and sort controls.

use cullr_core::{
    ColorLabel, Filter, FormatClass, PickStatus, Rating, RatingOp, SortDirection, SortKey,
    ViewQuery,
};
use egui::{
    Align, Align2, ComboBox, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, pos2, vec2,
};

use crate::{icons, theme, ui::widgets};

pub(crate) fn show(ui: &mut Ui, query: &mut ViewQuery, counts: &[usize; 6]) -> bool {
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
    rating_filter(ui, &mut query.filter, counts);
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

fn rating_filter(ui: &mut Ui, filter: &mut Filter, counts: &[usize; 6]) {
    let (mut op, mut rating) = filter.rating.unwrap_or((RatingOp::AtLeast, Rating::ZERO));
    let mut active = filter.rating.is_some();
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 24.0;
        ui.label(RichText::new("RATING").font(theme::semibold(11.0)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mode = if active && rating == Rating::ZERO {
                if op == RatingOp::Exactly {
                    "Unrated".to_owned()
                } else {
                    format!("{} 0", operator(op))
                }
            } else {
                operator(op).to_owned()
            };
            ComboBox::from_id_salt("rating_op")
                .selected_text(mode)
                .icon(dropdown_icon)
                .width(74.0)
                .show_ui(ui, |ui| {
                    for value in [RatingOp::AtLeast, RatingOp::Exactly, RatingOp::AtMost] {
                        if ui.selectable_label(op == value, operator(value)).clicked() {
                            op = value;
                            active = true;
                            ui.close();
                        }
                    }
                    if ui
                        .selectable_label(
                            active && op == RatingOp::Exactly && rating == Rating::ZERO,
                            format!("Unrated · {}", counts[0]),
                        )
                        .clicked()
                    {
                        op = RatingOp::Exactly;
                        rating = Rating::ZERO;
                        active = true;
                        ui.close();
                    }
                });
        });
    });

    let width = ((ui.available_width() - 8.0) / 3.0).max(1.0);
    let all = counts.iter().sum();
    for row in [[None, Some(1_u8), Some(2)], [Some(3), Some(4), Some(5)]] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for stars in row {
                let value = stars.and_then(|stars| Rating::try_from(stars).ok());
                let selected = value.map_or(!active, |value| active && rating == value);
                let (title, count) = stars.map_or_else(
                    || ("Any".to_owned(), all),
                    |stars| (stars.to_string(), counts[usize::from(stars)]),
                );
                if rating_chip(ui, width, &title, count, stars.is_some(), selected) {
                    if let Some(value) = value {
                        active = !selected;
                        rating = value;
                    } else {
                        active = false;
                    }
                }
            }
        });
    }
    filter.rating = active.then_some((op, rating));
}

fn rating_chip(
    ui: &mut Ui,
    width: f32,
    title: &str,
    count: usize,
    has_stars: bool,
    selected: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    let fill = if selected {
        theme::ELEVATED
    } else if response.hovered() {
        theme::HOVER
    } else {
        theme::CONTROL
    };
    let border = if selected || response.has_focus() {
        theme::ACTIVE_BORDER
    } else {
        theme::CONTROL_BORDER
    };
    widgets::surface(ui.painter(), rect, 6, fill, border);
    let mut text = egui::text::LayoutJob::default();
    text.append(
        title,
        0.0,
        egui::text::TextFormat {
            font_id: FontId::proportional(12.0),
            color: if has_stars { theme::STAR } else { theme::BODY },
            ..Default::default()
        },
    );
    text.append(
        &count.to_string(),
        4.0,
        egui::text::TextFormat {
            font_id: FontId::monospace(11.0),
            color: theme::MUTED,
            ..Default::default()
        },
    );
    let icon_width = if has_stars { 15.0 } else { 0.0 };
    text.wrap.max_rows = 1;
    text.wrap.max_width = (width - 6.0 - icon_width).max(1.0);
    let galley = ui.painter().layout_job(text);
    let x = rect.center().x - (galley.size().x + icon_width) / 2.0;
    let center = rect.center().y;
    if has_stars {
        icons::draw_star_filled(
            ui.painter(),
            widgets::icon_rect(pos2(x + 5.5, center), 11.0),
            theme::STAR,
        );
    }
    let position = pos2(x + icon_width, center - galley.size().y / 2.0);
    ui.painter()
        .with_clip_rect(rect)
        .galley(position, galley, theme::BODY);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            title,
        )
    });
    response
        .on_hover_text(format!("{title} · {count} photos in this folder"))
        .clicked()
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
