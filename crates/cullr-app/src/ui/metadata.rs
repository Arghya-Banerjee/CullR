//! Batched field editing, keyword chips and autocomplete.

use std::collections::{BTreeMap, HashSet};

use cullr_core::{Catalog, Edit, ImageId, LibraryMetadata, edit};
use egui::{Key, Modifiers, RichText, TextEdit, Ui};

use crate::{icons, state::session::Session, theme, ui::widgets};

#[derive(Clone, Copy)]
enum Field {
    Title,
    Caption,
    Creator,
    Copyright,
}

impl Field {
    fn caption(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Caption => "Caption",
            Self::Creator => "Creator",
            Self::Copyright => "Copyright",
        }
    }

    fn value(self, metadata: &LibraryMetadata) -> &str {
        match self {
            Self::Title => &metadata.title,
            Self::Caption => &metadata.caption,
            Self::Creator => metadata.creator.as_deref().unwrap_or_default(),
            Self::Copyright => metadata.copyright.as_deref().unwrap_or_default(),
        }
    }

    fn edit(self, catalog: &Catalog, targets: &[ImageId], text: &str) -> Option<Edit> {
        match self {
            Self::Title => edit::set_title(catalog, targets, text),
            Self::Caption => edit::set_caption(catalog, targets, text),
            Self::Creator => edit::set_creator(catalog, targets, Some(text)),
            Self::Copyright => edit::set_copyright(catalog, targets, Some(text)),
        }
    }
}

const FIELDS: [Field; 4] = [
    Field::Title,
    Field::Caption,
    Field::Creator,
    Field::Copyright,
];

#[derive(Default)]
struct Draft {
    text: String,
    mixed: bool,
    dirty: bool,
}

#[derive(Default)]
pub(crate) struct MetadataEditor {
    pending_targets: Vec<ImageId>,
    drafts: [Draft; 4],
    keyword: String,
    suggestion: usize,
    show_suggestions: bool,
}

impl MetadataEditor {
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        session: &Session,
        targets: &[ImageId],
        recent: &mut Vec<String>,
    ) -> Vec<Edit> {
        let mut edits = Vec::new();
        if self.pending_targets != targets {
            for (draft, field) in self.drafts.iter_mut().zip(FIELDS) {
                if draft.dirty {
                    edits.extend(field.edit(&session.catalog, &self.pending_targets, &draft.text));
                }
                *draft = Draft::default();
            }
            self.pending_targets = targets.to_vec();
            self.keyword.clear();
            self.suggestion = 0;
        }
        if targets.is_empty() {
            ui.separator();
            if widgets::section_header(ui, "METADATA", true, None).open {
                ui.small("Select a photo to edit metadata");
            }
            ui.separator();
            widgets::section_header(ui, "KEYWORDS", true, None);
            return edits;
        }
        for (draft, field) in self.drafts.iter_mut().zip(FIELDS) {
            if !draft.dirty {
                let value = common(
                    targets
                        .iter()
                        .filter_map(|&id| session.catalog.metadata(id))
                        .map(|metadata| field.value(metadata)),
                );
                draft.mixed = value.is_none();
                draft.text = value.unwrap_or_default().to_owned();
            }
        }
        ui.separator();
        if widgets::section_header(ui, "METADATA", true, None).open {
            for (field, draft) in FIELDS[..2].iter().zip(&mut self.drafts[..2]) {
                edits.extend(field_ui(ui, *field, draft, &session.catalog, targets));
            }
            if widgets::section_header(ui, "More", false, None).open {
                for (field, draft) in FIELDS[2..].iter().zip(&mut self.drafts[2..]) {
                    edits.extend(field_ui(ui, *field, draft, &session.catalog, targets));
                }
            }
        }
        ui.separator();
        if widgets::section_header(ui, "KEYWORDS", true, None).open {
            let added = ui
                .horizontal_wrapped(|ui| {
                    self.chips(ui, &session.catalog, targets, &mut edits);
                    ui.vertical(|ui| self.keyword_field(ui, &session.catalog, recent))
                        .inner
                })
                .inner;
            if let Some(added) = added {
                edits.extend(edit::add_keywords(&session.catalog, targets, &added));
                for keyword in added.into_iter().rev() {
                    recent.retain(|existing| existing.to_lowercase() != keyword.to_lowercase());
                    recent.insert(0, keyword);
                }
                recent.truncate(200);
            }
        }
        edits
    }

    fn chips(&self, ui: &mut Ui, catalog: &Catalog, targets: &[ImageId], edits: &mut Vec<Edit>) {
        let words = union(targets.iter().filter_map(|&id| catalog.metadata(id)));
        for (word, count) in words.values() {
            ui.push_id(word, |ui| {
                egui::Frame::NONE
                    .fill(theme::KEYWORD_SURFACE)
                    .stroke(egui::Stroke::new(1.0_f32, theme::ACTION_BORDER))
                    .corner_radius(6)
                    .inner_margin(egui::Margin::symmetric(4, 1))
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let partial = *count < targets.len();
                            if partial {
                                if ui
                                    .button(RichText::new(word).size(11.5).color(theme::SECONDARY))
                                    .on_hover_text("Partial · click to apply to all")
                                    .clicked()
                                {
                                    edits.extend(edit::add_keywords(
                                        catalog,
                                        targets,
                                        std::slice::from_ref(word),
                                    ));
                                }
                            } else {
                                ui.label(RichText::new(word).size(11.5));
                            }
                            if widgets::icon_button(
                                ui,
                                egui::vec2(20.0, 22.0),
                                icons::draw_win_close,
                                "Remove keyword",
                            )
                            .on_hover_text(format!("Remove {word}"))
                            .clicked()
                            {
                                edits.extend(edit::remove_keyword(catalog, targets, word));
                            }
                        });
                    });
            });
        }
    }

    fn keyword_field(
        &mut self,
        ui: &mut Ui,
        catalog: &Catalog,
        recent: &[String],
    ) -> Option<Vec<String>> {
        let mut accept = false;
        let mut accept_suggestion = false;
        let id = ui.make_persistent_id("keyword_input");
        let previously_focused = ui.memory(|memory| memory.has_focus(id));
        if previously_focused {
            ui.input_mut(|input| {
                if self.show_suggestions && input.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    self.suggestion = self.suggestion.saturating_add(1);
                }
                if self.show_suggestions && input.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    self.suggestion = self.suggestion.saturating_sub(1);
                }
                if self.show_suggestions && input.consume_key(Modifiers::NONE, Key::Tab) {
                    accept_suggestion = true;
                }
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    self.show_suggestions = false;
                }
                if input.consume_key(Modifiers::NONE, Key::Enter) {
                    accept = true;
                }
            });
        }
        let border = if previously_focused {
            theme::ACCENT
        } else {
            theme::ACTION_BORDER
        };
        let response = egui::Frame::NONE
            .fill(theme::KEYWORD_SURFACE)
            .stroke(egui::Stroke::new(1.0_f32, border))
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(7, 3))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (icon, _) =
                        ui.allocate_exact_size(egui::vec2(12.0, 18.0), egui::Sense::hover());
                    icons::draw_plus(
                        ui.painter(),
                        widgets::icon_rect(icon.center(), 12.0),
                        theme::SECTION,
                    );
                    ui.add(
                        TextEdit::singleline(&mut self.keyword)
                            .id(id)
                            .hint_text(RichText::new("Add keyword").color(theme::SECONDARY))
                            .frame(false)
                            .margin(egui::Margin::ZERO)
                            .desired_width(90.0),
                    )
                })
                .inner
            })
            .inner;
        if response.changed() {
            self.suggestion = 0;
            self.show_suggestions = !self.keyword.contains(',');
        }
        let mut selected = None;
        if self.show_suggestions
            && (response.has_focus() || previously_focused)
            && !self.keyword.trim().is_empty()
        {
            let labels = suggest(
                catalog
                    .view_items(false)
                    .filter_map(|id| catalog.metadata(id))
                    .flat_map(|metadata| metadata.keywords.iter().map(String::as_str)),
                recent,
                self.keyword.trim(),
            );
            self.suggestion = self.suggestion.min(labels.len().saturating_sub(1));
            for (index, word) in labels.iter().enumerate() {
                if ui
                    .selectable_label(index == self.suggestion, word)
                    .clicked()
                {
                    selected = Some(word.clone());
                }
            }
            if accept_suggestion || accept && self.suggestion > 0 {
                selected = labels.get(self.suggestion).cloned();
            }
        }
        if let Some(word) = selected {
            self.keyword.clear();
            self.show_suggestions = false;
            response.request_focus();
            return Some(vec![word]);
        }
        if accept || self.keyword.contains(',') {
            let mut words: Vec<_> = std::mem::take(&mut self.keyword)
                .split(',')
                .map(str::trim)
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect();
            cullr_core::deduplicate_keywords(&mut words);
            self.show_suggestions = false;
            return (!words.is_empty()).then_some(words);
        }
        None
    }
}

fn field_ui(
    ui: &mut Ui,
    field: Field,
    draft: &mut Draft,
    catalog: &Catalog,
    targets: &[ImageId],
) -> Option<Edit> {
    ui.label(
        RichText::new(field.caption())
            .size(12.5)
            .color(theme::FIELD_LABEL),
    );
    let hint = if draft.mixed {
        "Mixed values"
    } else {
        match field {
            Field::Title => "Enter title",
            Field::Caption => "Enter caption",
            Field::Creator | Field::Copyright => "",
        }
    };
    let hint = RichText::new(hint).color(theme::MUTED);
    let margin = egui::Margin::symmetric(8, 7);
    let response = if matches!(field, Field::Caption) {
        widgets::scroll(
            ui,
            egui::ScrollArea::vertical()
                .id_salt("caption")
                .max_height(76.0),
            |ui| {
                ui.add_sized(
                    egui::vec2(ui.available_width(), 76.0),
                    TextEdit::multiline(&mut draft.text)
                        .hint_text(hint)
                        .desired_width(f32::INFINITY)
                        .desired_rows(4)
                        .margin(margin),
                )
            },
        )
    } else {
        ui.add_sized(
            egui::vec2(ui.available_width(), 30.0),
            TextEdit::singleline(&mut draft.text)
                .margin(margin)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        )
    };
    draft.dirty |= response.changed();
    let commit = response.lost_focus()
        || response.has_focus()
            && ui.input(|input| {
                input.key_pressed(Key::Enter)
                    && (!matches!(field, Field::Caption) || input.modifiers.command)
            });
    if draft.dirty && commit {
        draft.dirty = false;
        field.edit(catalog, targets, &draft.text)
    } else {
        None
    }
}

fn common<'a>(mut values: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let first = values.next().unwrap_or_default();
    values.all(|value| value == first).then_some(first)
}

fn union<'a>(
    metadata: impl Iterator<Item = &'a LibraryMetadata>,
) -> BTreeMap<String, (String, usize)> {
    let mut words = BTreeMap::new();
    for record in metadata {
        let mut seen = HashSet::new();
        for keyword in &record.keywords {
            let key = keyword.to_lowercase();
            if seen.insert(key.clone()) {
                words.entry(key).or_insert_with(|| (keyword.clone(), 0)).1 += 1;
            }
        }
    }
    words
}

fn suggest<'a>(
    catalog: impl Iterator<Item = &'a str>,
    recent: &'a [String],
    query: &str,
) -> Vec<String> {
    let query = query.to_lowercase();
    let mut entries = BTreeMap::new();
    for (index, display) in recent.iter().map(String::as_str).chain(catalog).enumerate() {
        let key = display.to_lowercase();
        if key.contains(&query) {
            let rank = (
                !key.starts_with(&query),
                if index < recent.len() {
                    index
                } else {
                    usize::MAX
                },
            );
            entries
                .entry(key)
                .or_insert_with(|| (rank, display.to_owned()));
        }
    }
    let mut entries: Vec<_> = entries.into_values().collect();
    entries.sort_by_key(|(rank, _)| *rank);
    entries.into_iter().take(8).map(|(_, word)| word).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_prefix_and_mru_before_substrings() {
        let recent = vec!["Forest".to_owned(), "Rain forest".to_owned()];
        assert_eq!(
            suggest(["FORGE", "forest"].into_iter(), &recent, "for"),
            ["Forest", "FORGE", "Rain forest"]
        );
    }

    #[test]
    fn tracks_mixed_values_and_keyword_presence() {
        assert_eq!(common(["one", "one"].into_iter()), Some("one"));
        assert_eq!(common(["one", "two"].into_iter()), None);
        let a = LibraryMetadata {
            keywords: vec!["Forest".into(), "Bird".into()],
            ..LibraryMetadata::default()
        };
        let b = LibraryMetadata {
            keywords: vec!["forest".into()],
            ..LibraryMetadata::default()
        };
        let values = union([&a, &b].into_iter());
        assert_eq!(values["forest"], ("Forest".into(), 2));
        assert_eq!(values["bird"], ("Bird".into(), 1));
    }
}
