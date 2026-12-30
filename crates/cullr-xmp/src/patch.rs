//! Field-level XMP write intents.

use cullr_core::{FieldChange, FieldValue, Label, PickStatus, Rating, SidecarPatchIntent};

/// A sparse set of XMP changes. An outer None leaves the field untouched.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct XmpPatch {
    /// Replacement star rating.
    pub rating: Option<Rating>,
    /// Replacement label, including clearing.
    pub label: Option<Label>,
    /// Replacement flag, including clearing.
    pub pick: Option<PickStatus>,
    /// Replacement default title, empty to clear.
    pub title: Option<String>,
    /// Replacement default caption, empty to clear.
    pub description: Option<String>,
    /// Replacement flat keyword list.
    pub subject: Option<Vec<String>>,
    /// Replacement creator, with Some(None) to clear.
    pub creator: Option<Option<String>>,
    /// Replacement default copyright, with Some(None) to clear.
    pub rights: Option<Option<String>>,
}

impl XmpPatch {
    /// Combines two write intents, preferring newer edits.
    pub fn merge(self, newer: Self) -> Self {
        Self {
            rating: newer.rating.or(self.rating),
            label: newer.label.or(self.label),
            pick: newer.pick.or(self.pick),
            title: newer.title.or(self.title),
            description: newer.description.or(self.description),
            subject: newer.subject.or(self.subject),
            creator: newer.creator.or(self.creator),
            rights: newer.rights.or(self.rights),
        }
    }

    /// Whether any property would be touched.
    pub fn is_empty(&self) -> bool {
        self.rating.is_none()
            && self.label.is_none()
            && self.pick.is_none()
            && self.title.is_none()
            && self.description.is_none()
            && self.subject.is_none()
            && self.creator.is_none()
            && self.rights.is_none()
    }
}

impl From<&FieldValue> for XmpPatch {
    fn from(value: &FieldValue) -> Self {
        let mut patch = Self::default();
        match value {
            FieldValue::Rating(value) => patch.rating = Some(*value),
            FieldValue::Label(value) => patch.label = Some(value.clone()),
            FieldValue::Pick(value) => patch.pick = Some(*value),
            FieldValue::Title(value) => patch.title = Some(value.clone()),
            FieldValue::Caption(value) => patch.description = Some(value.clone()),
            FieldValue::Keywords(value) => patch.subject = Some(value.clone()),
            FieldValue::Creator(value) => patch.creator = Some(value.clone()),
            FieldValue::Copyright(value) => patch.rights = Some(value.clone()),
        }
        patch
    }
}

impl From<&FieldChange> for XmpPatch {
    fn from(change: &FieldChange) -> Self {
        Self::from(&change.after)
    }
}

impl From<&SidecarPatchIntent> for XmpPatch {
    fn from(intent: &SidecarPatchIntent) -> Self {
        intent
            .values
            .iter()
            .map(Self::from)
            .fold(Self::default(), Self::merge)
    }
}
