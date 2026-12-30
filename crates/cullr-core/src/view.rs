//! Stable view sorting and composable filters.

use std::{cmp::Ordering, collections::HashSet};

use memchr::memmem::Finder;

use crate::{Catalog, ColorLabel, FormatClass, ImageId, Label, PickStatus, Rating};

/// Accepted pick statuses.
pub type FlagSet = HashSet<PickStatus>;
/// Accepted colors.
pub type LabelSet = HashSet<ColorLabel>;
/// Accepted format classes.
pub type FormatSet = HashSet<FormatClass>;

/// Star rating comparison.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingOp {
    /// Minimum rating.
    AtLeast,
    /// Exact rating.
    Exactly,
    /// Maximum rating.
    AtMost,
}

/// Filters composed with AND. Empty sets accept all values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    /// Pick status filter.
    pub flags: FlagSet,
    /// Rating comparison.
    pub rating: Option<(RatingOp, Rating)>,
    /// Color filter.
    pub labels: LabelSet,
    /// Format filter.
    pub formats: FormatSet,
}

/// Primary sort key.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SortKey {
    /// EXIF local capture time.
    #[default]
    CaptureTime,
    /// Natural file-name order.
    FileName,
    /// Star count.
    Rating,
    /// File size in bytes.
    FileSize,
    /// File modification time.
    Modified,
}

/// Direction for the primary key.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SortDirection {
    /// Smallest to largest.
    #[default]
    Ascending,
    /// Largest to smallest.
    Descending,
}

/// Parameters for the visible image list.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewQuery {
    /// Active filters.
    pub filter: Filter,
    /// Whitespace-separated AND tokens.
    pub search: String,
    /// Primary sort key.
    pub sort: SortKey,
    /// Primary sort direction.
    pub direction: SortDirection,
    /// Collapse RAW+JPEG pairs.
    pub grouped: bool,
}

impl Default for ViewQuery {
    fn default() -> Self {
        Self {
            filter: Filter::default(),
            search: String::new(),
            sort: SortKey::default(),
            direction: SortDirection::default(),
            grouped: true,
        }
    }
}

/// Filters and sorts the catalog into visible image IDs.
pub fn build_view(catalog: &Catalog, query: &ViewQuery) -> Vec<ImageId> {
    let search = query.search.to_lowercase();
    let terms: Vec<_> = search.split_whitespace().map(Finder::new).collect();
    let filter = &query.filter;
    let mut photos: Vec<_> = catalog.view_items(query.grouped).filter_map(|id| {
        let entry = catalog.entry(id)?;
        let metadata = catalog.metadata(id)?;
        let accepted = (filter.flags.is_empty() || filter.flags.contains(&metadata.pick))
            && (filter.formats.is_empty() || filter.formats.contains(&entry.format.class()))
            && (filter.labels.is_empty()
                || matches!(&metadata.label, Label::Color(color) if filter.labels.contains(color)))
            && filter.rating.is_none_or(|(op, rating)| match op {
                RatingOp::AtLeast => metadata.rating >= rating,
                RatingOp::Exactly => metadata.rating == rating,
                RatingOp::AtMost => metadata.rating <= rating,
            })
            && terms.iter().all(|term| term.find(entry.haystack.as_bytes()).is_some());
        accepted.then_some((entry, metadata.rating))
    }).collect();
    photos.sort_by(|&(a, ar), &(b, br)| {
        let natural = || natural_cmp(&a.sort_name, &b.sort_name);
        let primary = match query.sort {
            SortKey::CaptureTime => {
                let a = a.exif.as_ref().and_then(|exif| exif.capture_time);
                let b = b.exif.as_ref().and_then(|exif| exif.capture_time);
                // Some times sort before absent times in ascending order.
                a.is_none().cmp(&b.is_none()).then_with(|| a.cmp(&b))
            }
            SortKey::FileName => natural(),
            SortKey::Rating => ar.cmp(&br),
            SortKey::FileSize => a.size.cmp(&b.size),
            SortKey::Modified => a.modified.cmp(&b.modified),
        };
        match query.direction {
            SortDirection::Ascending => primary,
            SortDirection::Descending => primary.reverse(),
        }
        .then_with(natural)
    });
    photos.into_iter().map(|(entry, _)| entry.id).collect()
}

fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.as_bytes(), b.as_bytes());
    while let (Some(&x), Some(&y)) = (a.first(), b.first()) {
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let (a_digits, a_rest) =
                a.split_at(a.iter().take_while(|x| x.is_ascii_digit()).count());
            let (b_digits, b_rest) =
                b.split_at(b.iter().take_while(|x| x.is_ascii_digit()).count());
            let a_digits = &a_digits[a_digits.iter().take_while(|&&x| x == b'0').count()..];
            let b_digits = &b_digits[b_digits.iter().take_while(|&&x| x == b'0').count()..];
            let result = a_digits
                .len()
                .cmp(&b_digits.len())
                .then_with(|| a_digits.cmp(b_digits));
            if result != Ordering::Equal {
                return result;
            }
            (a, b) = (a_rest, b_rest);
        } else {
            let result = x.cmp(&y);
            if result != Ordering::Equal {
                return result;
            }
            (a, b) = (&a[1..], &b[1..]);
        }
    }
    a.len().cmp(&b.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LibraryMetadata, catalog::test_photo};

    #[test]
    fn natural_sort_counts_numeric_runs() {
        assert_eq!(natural_cmp("dsc2.jpg", "dsc10.jpg"), Ordering::Less);
        assert_eq!(natural_cmp("a0002z", "a2z"), Ordering::Equal);
    }

    #[test]
    fn combines_filters_with_search_tokens() {
        let mut catalog = Catalog::default();
        let target = test_photo(&mut catalog, "DSC2.jpg");
        let other = test_photo(&mut catalog, "DSC10.jpg");
        let rating = Rating::try_from(3).unwrap();
        catalog.set_metadata_from_disk(
            catalog.entry(target).unwrap().sidecar,
            LibraryMetadata {
                title: "Golden portrait".into(),
                pick: PickStatus::Picked,
                rating,
                label: Label::Color(ColorLabel::Red),
                ..LibraryMetadata::default()
            },
        );
        assert_eq!(build_view(&catalog, &ViewQuery::default()), [target, other]);
        let mut query = ViewQuery {
            filter: Filter {
                flags: [PickStatus::Picked].into(),
                rating: Some((RatingOp::AtLeast, rating)),
                labels: [ColorLabel::Red].into(),
                formats: [FormatClass::Jpeg].into(),
            },
            search: "golden PORTRAIT".into(),
            ..ViewQuery::default()
        };
        assert_eq!(build_view(&catalog, &query), [target]);
        query.search.push_str(" absent");
        assert!(build_view(&catalog, &query).is_empty());
    }
}
