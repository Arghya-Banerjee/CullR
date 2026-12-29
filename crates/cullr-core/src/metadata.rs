//! Editable metadata shared by all images using a sidecar.

use std::collections::HashSet;

use crate::{Label, PickStatus, Rating};

/// The editable metadata stored beside the source image.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LibraryMetadata {
    /// Star rating.
    pub rating: Rating,
    /// Pick status.
    pub pick: PickStatus,
    /// Color label.
    pub label: Label,
    /// Library title.
    pub title: String,
    /// Library caption.
    pub caption: String,
    /// Ordered library keywords.
    pub keywords: Vec<String>,
    /// Creator credit.
    pub creator: Option<String>,
    /// Copyright notice.
    pub copyright: Option<String>,
}

/// Identifies a field in an edit.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum MetadataField {
    /// Star rating.
    Rating,
    /// Pick status.
    Pick,
    /// Color label.
    Label,
    /// Library title.
    Title,
    /// Library caption.
    Caption,
    /// Ordered library keywords.
    Keywords,
    /// Creator credit.
    Creator,
    /// Copyright notice.
    Copyright,
}

/// A typed snapshot used for undo and XMP patches.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FieldValue {
    /// Star rating.
    Rating(Rating),
    /// Pick status.
    Pick(PickStatus),
    /// Color label.
    Label(Label),
    /// Library title.
    Title(String),
    /// Library caption.
    Caption(String),
    /// Ordered library keywords.
    Keywords(Vec<String>),
    /// Creator credit.
    Creator(Option<String>),
    /// Copyright notice.
    Copyright(Option<String>),
}

/// Deduplicates keywords without changing the order or first spelling.
pub fn deduplicate_keywords(keywords: &mut Vec<String>) {
    let mut seen = HashSet::new();
    keywords.retain(|word| seen.insert(word.to_lowercase()));
}

impl LibraryMetadata {
    /// Returns the current value of the chosen field.
    pub fn value(&self, field: MetadataField) -> FieldValue {
        match field {
            MetadataField::Rating => FieldValue::Rating(self.rating),
            MetadataField::Pick => FieldValue::Pick(self.pick),
            MetadataField::Label => FieldValue::Label(self.label.clone()),
            MetadataField::Title => FieldValue::Title(self.title.clone()),
            MetadataField::Caption => FieldValue::Caption(self.caption.clone()),
            MetadataField::Keywords => FieldValue::Keywords(self.keywords.clone()),
            MetadataField::Creator => FieldValue::Creator(self.creator.clone()),
            MetadataField::Copyright => FieldValue::Copyright(self.copyright.clone()),
        }
    }

    pub(crate) fn set_value(&mut self, value: FieldValue) {
        match value {
            FieldValue::Rating(value) => self.rating = value,
            FieldValue::Pick(value) => self.pick = value,
            FieldValue::Label(value) => self.label = value,
            FieldValue::Title(value) => self.title = value,
            FieldValue::Caption(value) => self.caption = value,
            FieldValue::Keywords(value) => self.keywords = value,
            FieldValue::Creator(value) => self.creator = value,
            FieldValue::Copyright(value) => self.copyright = value,
        }
    }
}

impl FieldValue {
    /// Returns the field for this value.
    pub const fn field(&self) -> MetadataField {
        match self {
            Self::Rating(_) => MetadataField::Rating,
            Self::Pick(_) => MetadataField::Pick,
            Self::Label(_) => MetadataField::Label,
            Self::Title(_) => MetadataField::Title,
            Self::Caption(_) => MetadataField::Caption,
            Self::Keywords(_) => MetadataField::Keywords,
            Self::Creator(_) => MetadataField::Creator,
            Self::Copyright(_) => MetadataField::Copyright,
        }
    }
}
