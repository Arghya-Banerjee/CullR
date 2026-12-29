//! Decode products shared between the application and engine.

/// Thumbnail size class.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ThumbBucket {
    /// A 256-pixel long edge.
    S256,
    /// A 512-pixel long edge.
    M512,
    /// A 1024-pixel long edge.
    L1024,
}

impl ThumbBucket {
    /// Returns the maximum long edge.
    pub const fn long_edge(self) -> u32 {
        match self {
            Self::S256 => 256,
            Self::M512 => 512,
            Self::L1024 => 1024,
        }
    }
}

/// Decoded pixel product requested by the viewer.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Product {
    /// Virtualized thumbnail.
    Thumb(ThumbBucket),
    /// Image fitted to this long edge.
    Display(u32),
    /// Original resolution.
    Full,
}
