//! Validated star ratings.

/// An invalid numeric rating.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("rating {0} is outside 0..=5")]
pub struct InvalidRating(pub u8);

/// A star rating in the range zero through five.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Rating(u8);

impl Rating {
    /// A cleared rating.
    pub const ZERO: Self = Self(0);

    /// Returns the number of stars.
    pub const fn stars(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for Rating {
    type Error = InvalidRating;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if value <= 5 {
            Ok(Self(value))
        } else {
            Err(InvalidRating(value))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rating_bounds() {
        for stars in 0..=5 {
            assert_eq!(Rating::try_from(stars).unwrap().stars(), stars);
        }
        assert!(Rating::try_from(6).is_err());
        assert!(Rating::try_from(u8::MAX).is_err());
    }
}
