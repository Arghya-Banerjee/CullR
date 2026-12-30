//! Standard and custom Lightroom color labels.

/// A color from Lightroom’s default label set.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorLabel {
    /// Red label.
    Red,
    /// Yellow label.
    Yellow,
    /// Green label.
    Green,
    /// Blue label.
    Blue,
    /// Purple label.
    Purple,
}

impl ColorLabel {
    /// Colors in shortcut order.
    pub const ALL: [Self; 5] = [
        Self::Red,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Purple,
    ];

    /// Returns the label used by Lightroom’s default label set.
    pub const fn lightroom_name(self) -> &'static str {
        match self {
            Self::Red => "Red",
            Self::Yellow => "Yellow",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::Purple => "Purple",
        }
    }

    /// Recognizes a default label without regard to ASCII case.
    pub fn from_lightroom_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|color| color.lightroom_name().eq_ignore_ascii_case(name))
    }
}

/// A photo’s color label as stored in its sidecar.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub enum Label {
    /// No assigned label.
    #[default]
    None,
    /// Known Lightroom color.
    Color(ColorLabel),
    /// Name from a custom label set.
    Custom(String),
}

/// Clears the pressed color if already active, or assigns it.
pub fn toggle_label(current: &Label, pressed: ColorLabel) -> Label {
    if *current == Label::Color(pressed) {
        Label::None
    } else {
        Label::Color(pressed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_active_color() {
        let color = toggle_label(&Label::None, ColorLabel::Purple);
        assert_eq!(color, Label::Color(ColorLabel::Purple));
        assert_eq!(toggle_label(&color, ColorLabel::Purple), Label::None);
        assert_eq!(
            ColorLabel::from_lightroom_name("pUrPlE"),
            Some(ColorLabel::Purple)
        );
    }
}
