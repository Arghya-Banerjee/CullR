//! Culling decisions independent of ratings.

/// The pick or reject status of a photo.
#[derive(
    Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Deserialize, serde::Serialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum PickStatus {
    /// No decision.
    #[default]
    Unflagged,
    /// Selected for keeping.
    Picked,
    /// Marked for rejection.
    Rejected,
}
