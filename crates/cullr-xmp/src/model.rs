//! Parsed XMP properties and conversion to library metadata.

use cullr_core::{ColorLabel, Label, LibraryMetadata, PickStatus, Rating, deduplicate_keywords};

/// Language alternatives in document order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LangAlt {
    /// Language tag and value, with an empty tag if absent.
    pub alternatives: Vec<(String, String)>,
}

impl LangAlt {
    /// Returns the first x-default value.
    pub fn x_default(&self) -> Option<&str> {
        self.alternatives
            .iter()
            .find(|(lang, _)| lang.eq_ignore_ascii_case("x-default"))
            .map(|(_, value)| value.as_str())
    }
}

/// The XMP fields Cullr understands.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct XmpData {
    /// Adobe rating, which can contain Bridge's legacy -1 value.
    pub rating: Option<i32>,
    /// Lightroom label spelling.
    pub label: Option<String>,
    /// Explicit Cullr pick flag.
    pub pick: Option<PickStatus>,
    /// Localized title.
    pub title: LangAlt,
    /// Localized caption.
    pub description: LangAlt,
    /// Flat keywords.
    pub subject: Vec<String>,
    /// Creator sequence.
    pub creator: Vec<String>,
    /// Localized copyright.
    pub rights: LangAlt,
    /// Lightroom hierarchical keywords.
    pub hierarchical_subject: Vec<String>,
}

impl XmpData {
    /// Converts sidecar values into the catalog's editable metadata.
    pub fn to_library_metadata(&self) -> LibraryMetadata {
        let rating = self
            .rating
            .and_then(|stars| u8::try_from(stars).ok())
            .and_then(|stars| Rating::try_from(stars).ok())
            .unwrap_or_default();
        let pick = self.pick.unwrap_or_else(|| {
            if self.rating == Some(-1) {
                PickStatus::Rejected
            } else {
                PickStatus::Unflagged
            }
        });
        let label = match self.label.as_deref() {
            Some(value) if !value.is_empty() => ColorLabel::from_lightroom_name(value)
                .map_or_else(|| Label::Custom(value.to_owned()), Label::Color),
            _ => Label::None,
        };
        let mut keywords = self.subject.clone();
        deduplicate_keywords(&mut keywords);
        LibraryMetadata {
            rating,
            pick,
            label,
            title: self.title.x_default().unwrap_or_default().to_owned(),
            caption: self.description.x_default().unwrap_or_default().to_owned(),
            keywords,
            creator: self
                .creator
                .first()
                .filter(|value| !value.is_empty())
                .cloned(),
            copyright: self
                .rights
                .x_default()
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
        }
    }
}
