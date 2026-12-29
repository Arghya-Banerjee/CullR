//! Session-scoped identifiers.

/// Stable slot of an image within its folder session.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ImageId(pub u32);

impl ImageId {
    /// Returns the catalog slot.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// Identifies a folder session across engine messages.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SessionId(pub u64);
