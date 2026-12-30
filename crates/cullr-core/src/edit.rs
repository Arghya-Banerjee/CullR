//! Build one edit per user action with at most one change per sidecar.

use std::collections::HashSet;

use crate::{
    Catalog, ColorLabel, Edit, FieldChange, FieldValue, ImageId, LibraryMetadata, PickStatus,
    Rating, deduplicate_keywords,
};

fn build(
    catalog: &Catalog,
    targets: &[ImageId],
    label: &'static str,
    value: impl Fn(&LibraryMetadata) -> FieldValue,
) -> Option<Edit> {
    let mut seen = HashSet::new();
    let changes: Vec<_> = targets
        .iter()
        .filter_map(|&id| {
            let sidecar = catalog.entry(id)?.sidecar;
            if !seen.insert(sidecar) {
                return None;
            }
            let metadata = &catalog.sidecar(sidecar)?.metadata;
            let after = value(metadata);
            let field = after.field();
            let before = metadata.value(field);
            (before != after).then_some(FieldChange {
                sidecar,
                field,
                before,
                after,
            })
        })
        .collect();
    (!changes.is_empty()).then_some(Edit { label, changes })
}

/// Set a star rating.
pub fn set_rating(catalog: &Catalog, targets: &[ImageId], rating: Rating) -> Option<Edit> {
    build(catalog, targets, "Rate", |_| FieldValue::Rating(rating))
}

/// Set a pick status.
pub fn set_pick(catalog: &Catalog, targets: &[ImageId], pick: PickStatus) -> Option<Edit> {
    build(catalog, targets, "Flag", |_| FieldValue::Pick(pick))
}

/// Toggle a color on each target.
pub fn toggle_label(catalog: &Catalog, targets: &[ImageId], color: ColorLabel) -> Option<Edit> {
    build(catalog, targets, "Color label", |metadata| {
        FieldValue::Label(crate::toggle_label(&metadata.label, color))
    })
}

/// Set or clear a title.
pub fn set_title(catalog: &Catalog, targets: &[ImageId], title: &str) -> Option<Edit> {
    build(catalog, targets, "Title", |_| {
        FieldValue::Title(title.to_owned())
    })
}

/// Set or clear a caption.
pub fn set_caption(catalog: &Catalog, targets: &[ImageId], caption: &str) -> Option<Edit> {
    build(catalog, targets, "Caption", |_| {
        FieldValue::Caption(caption.to_owned())
    })
}

/// Set or clear the creator credit.
pub fn set_creator(catalog: &Catalog, targets: &[ImageId], creator: Option<&str>) -> Option<Edit> {
    build(catalog, targets, "Creator", |_| {
        FieldValue::Creator(creator.filter(|value| !value.is_empty()).map(str::to_owned))
    })
}

/// Set or clear a copyright notice.
pub fn set_copyright(
    catalog: &Catalog,
    targets: &[ImageId],
    copyright: Option<&str>,
) -> Option<Edit> {
    build(catalog, targets, "Copyright", |_| {
        FieldValue::Copyright(
            copyright
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
        )
    })
}

/// Adds keywords while retaining the first spelling.
pub fn add_keywords(catalog: &Catalog, targets: &[ImageId], keywords: &[String]) -> Option<Edit> {
    build(catalog, targets, "Add keywords", |metadata| {
        let mut updated = metadata.keywords.clone();
        updated.extend_from_slice(keywords);
        deduplicate_keywords(&mut updated);
        FieldValue::Keywords(updated)
    })
}

/// Removes a keyword by case-insensitive equality.
pub fn remove_keyword(catalog: &Catalog, targets: &[ImageId], keyword: &str) -> Option<Edit> {
    let key = keyword.to_lowercase();
    build(catalog, targets, "Remove keyword", |metadata| {
        let mut updated = metadata.keywords.clone();
        updated.retain(|word| word.to_lowercase() != key);
        FieldValue::Keywords(updated)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Direction, Label, catalog::test_photo};

    #[test]
    fn edits_twins_once_and_ignores_no_op() {
        let mut catalog = Catalog::default();
        let raw = test_photo(&mut catalog, "test.nef");
        let jpg = test_photo(&mut catalog, "test.jpg");
        assert!(set_rating(&catalog, &[raw, jpg], Rating::ZERO).is_none());
        let edit = toggle_label(&catalog, &[raw, jpg], ColorLabel::Green).unwrap();
        assert_eq!(edit.changes.len(), 1);
        assert_eq!(catalog.apply(&edit).len(), 1);
        assert_eq!(catalog.metadata(raw), catalog.metadata(jpg));
        catalog.apply_edit(&edit, Direction::Backward);
        assert_eq!(catalog.metadata(jpg).unwrap().label, Label::None);
    }
}
