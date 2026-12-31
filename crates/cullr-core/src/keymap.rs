//! Key chord parsing and application shortcut bindings.

use std::collections::HashMap;
use std::{fmt, str::FromStr};

use crate::{Action, ColorLabel, Rating};

/// Supported physical and symbolic key inputs.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Key {
    /// ASCII letter.
    Letter(char),
    /// Top-row digit.
    Digit(u8),
    /// Function key from 1 through 12.
    Function(u8),
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Tab.
    Tab,
    /// Space.
    Space,
    /// Enter.
    Enter,
    /// Escape.
    Escape,
    /// Delete.
    Delete,
    /// Backspace.
    Backspace,
    /// Left bracket.
    LeftBracket,
    /// Right bracket.
    RightBracket,
    /// Question mark.
    Question,
    /// Slash.
    Slash,
}

/// Key with optional Ctrl, Shift and Alt modifiers.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct KeyChord {
    /// The shortcut key.
    pub key: Key,
    /// Ctrl modifier.
    pub ctrl: bool,
    /// Shift modifier.
    pub shift: bool,
    /// Alt modifier.
    pub alt: bool,
}

impl KeyChord {
    /// Constructs a chord without modifiers.
    pub const fn plain(key: Key) -> Self {
        Self {
            key,
            ctrl: false,
            shift: false,
            alt: false,
        }
    }

    /// Normalizes Shift+Slash and a platform-reported question mark to the same symbol.
    pub fn normalized(mut self) -> Self {
        match self.key {
            Key::Letter(value) => self.key = Key::Letter(value.to_ascii_uppercase()),
            Key::Slash if self.shift => {
                self.key = Key::Question;
                self.shift = false;
            }
            Key::Question => self.shift = false,
            _ => {}
        }
        self
    }
}

/// A shortcut string is missing a valid key or modifier.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("invalid key chord")]
pub struct InvalidChord;

impl FromStr for KeyChord {
    type Err = InvalidChord;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let mut parts = input.split('+').map(str::trim);
        let key = parts.next_back().ok_or(InvalidChord)?.to_ascii_uppercase();
        let key = match key.as_str() {
            "LEFT" => Key::Left,
            "RIGHT" => Key::Right,
            "UP" => Key::Up,
            "DOWN" => Key::Down,
            "TAB" => Key::Tab,
            "SPACE" => Key::Space,
            "ENTER" => Key::Enter,
            "ESCAPE" => Key::Escape,
            "DELETE" => Key::Delete,
            "BACKSPACE" => Key::Backspace,
            "[" => Key::LeftBracket,
            "]" => Key::RightBracket,
            "?" => Key::Question,
            "/" => Key::Slash,
            "SLASH" => Key::Slash,
            _ => match key.as_bytes() {
                [letter] if letter.is_ascii_uppercase() => Key::Letter(char::from(*letter)),
                [digit] if digit.is_ascii_digit() => Key::Digit(*digit - b'0'),
                [b'F', ..] => {
                    let number = key[1..].parse().map_err(|_| InvalidChord)?;
                    if !(1..=12).contains(&number) {
                        return Err(InvalidChord);
                    }
                    Key::Function(number)
                }
                _ => return Err(InvalidChord),
            },
        };
        let mut chord = Self::plain(key);
        for modifier in parts {
            let flag = match modifier.to_ascii_lowercase().as_str() {
                "ctrl" => &mut chord.ctrl,
                "shift" => &mut chord.shift,
                "alt" => &mut chord.alt,
                _ => return Err(InvalidChord),
            };
            if *flag {
                return Err(InvalidChord);
            }
            *flag = true;
        }
        Ok(chord.normalized())
    }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            key,
            ctrl,
            shift,
            alt,
        } = self.normalized();
        for (enabled, name) in [(ctrl, "Ctrl+"), (shift, "Shift+"), (alt, "Alt+")] {
            if enabled {
                f.write_str(name)?;
            }
        }
        match key {
            Key::Letter(letter) => write!(f, "{letter}"),
            Key::Digit(digit) => write!(f, "{digit}"),
            Key::Function(number) => write!(f, "F{number}"),
            Key::Left => f.write_str("Left"),
            Key::Right => f.write_str("Right"),
            Key::Up => f.write_str("Up"),
            Key::Down => f.write_str("Down"),
            Key::Tab => f.write_str("Tab"),
            Key::Space => f.write_str("Space"),
            Key::Enter => f.write_str("Enter"),
            Key::Escape => f.write_str("Escape"),
            Key::Delete => f.write_str("Delete"),
            Key::Backspace => f.write_str("Backspace"),
            Key::LeftBracket => f.write_str("["),
            Key::RightBracket => f.write_str("]"),
            Key::Question => f.write_str("?"),
            Key::Slash => f.write_str("/"),
        }
    }
}

const DEFAULTS: &[(Action, &str)] = &[
    (Action::NextPhoto, "Right"),
    (Action::PrevPhoto, "Left"),
    (Action::GridUp, "Up"),
    (Action::GridDown, "Down"),
    (Action::Pick, "P"),
    (Action::Reject, "X"),
    (Action::Unflag, "U"),
    (Action::ViewLoupe, "E"),
    (Action::ViewGrid, "G"),
    (Action::ViewCompare, "C"),
    (Action::ViewSurvey, "N"),
    (Action::SurveyRemove, "Backspace"),
    (Action::SurveyRestore, "Shift+Backspace"),
    (Action::ToggleZoom, "Z"),
    (Action::ToggleZoom, "Space"),
    (Action::GrowThumbnails, "]"),
    (Action::ShrinkThumbnails, "["),
    (Action::ToggleFocusMode, "Tab"),
    (Action::ToggleExifOverlay, "I"),
    (Action::OpenFolder, "Ctrl+O"),
    (Action::Undo, "Ctrl+Z"),
    (Action::Redo, "Ctrl+Y"),
    (Action::Redo, "Ctrl+Shift+Z"),
    (Action::Delete, "Delete"),
    (Action::ShowShortcutHelp, "?"),
    (Action::SelectAll, "Ctrl+A"),
    (Action::FocusSearch, "Ctrl+F"),
    (Action::OpenSelected, "Enter"),
    (Action::Escape, "Escape"),
    (Action::TogglePerformanceOverlay, "F12"),
];

/// Mapping of normalized chords to actions.
#[derive(Clone, Debug)]
pub struct Keymap {
    bindings: HashMap<KeyChord, Action>,
}

impl Default for Keymap {
    fn default() -> Self {
        let mut bindings = HashMap::new();
        for &(action, chord) in DEFAULTS {
            if let Ok(chord) = chord.parse() {
                bindings.insert(chord, action);
            }
        }
        for stars in 0..=5 {
            if let Ok(rating) = Rating::try_from(stars) {
                bindings.insert(
                    KeyChord::plain(Key::Digit(stars)),
                    Action::SetRating(rating),
                );
            }
        }
        for (key, color) in (6..=9).zip(ColorLabel::ALL) {
            bindings.insert(KeyChord::plain(Key::Digit(key)), Action::ToggleLabel(color));
        }
        Self { bindings }
    }
}

impl Keymap {
    /// Resolves a chord, including the Shift+Slash spelling of question mark.
    pub fn lookup(&self, chord: KeyChord) -> Option<Action> {
        self.bindings.get(&chord.normalized()).copied()
    }

    /// Lists the active bindings.
    pub fn bindings(&self) -> impl Iterator<Item = (KeyChord, Action)> + '_ {
        self.bindings
            .iter()
            .map(|(&chord, &action)| (chord, action))
    }

    /// Applies custom bindings and returns diagnostics for invalid or conflicting entries.
    pub fn from_overrides(overrides: &toml::Table) -> (Self, Vec<String>) {
        let mut map = Self::default();
        let mut warnings = Vec::new();
        let mut requests = Vec::new();
        for (name, raw) in overrides {
            let Some(action) = Action::from_config_name(name) else {
                warnings.push(format!("unknown shortcut action {name}"));
                continue;
            };
            let Some(raw) = raw.as_str() else {
                warnings.push(format!("shortcut for {name} must be a string"));
                continue;
            };
            let chord = if raw.is_empty() {
                None
            } else if let Ok(chord) = raw.parse() {
                Some(chord)
            } else {
                warnings.push(format!("invalid shortcut for {name}: {raw}"));
                continue;
            };
            requests.push((action, chord));
            map.bindings.retain(|_, bound| *bound != action);
        }
        for (action, chord) in requests {
            if let Some(chord) = chord
                && let Some(displaced) = map.bindings.insert(chord, action)
            {
                warnings.push(format!(
                    "{chord} reassigned from {}",
                    displaced.config_name()
                ));
            }
        }
        (map, warnings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_default_chords_resolve() {
        let keymap = Keymap::default();
        for &(action, text) in DEFAULTS {
            let chord: KeyChord = text.parse().unwrap();
            assert_eq!(keymap.lookup(chord), Some(action));
            assert_eq!(chord.to_string().parse(), Ok(chord));
        }
        assert_eq!(
            keymap.lookup("Shift+Slash".parse().unwrap()),
            Some(Action::ShowShortcutHelp)
        );
        assert_eq!(
            "Shift+Delete".parse::<KeyChord>().unwrap().to_string(),
            "Shift+Delete"
        );
        assert!("Ctrl+Ctrl+Z".parse::<KeyChord>().is_err());
    }
}

#[cfg(test)]
mod overrides_tests {
    use super::*;

    #[test]
    fn applies_shortcuts_in_file_order_and_keeps_invalid_defaults() {
        let overrides: toml::Table = toml::from_str(
            "view_loupe = \"A\"\nview_grid = \"A\"\nundo = \"\"\nredo = \"unknown\"",
        )
        .unwrap();
        let (map, warnings) = Keymap::from_overrides(&overrides);
        assert_eq!(map.lookup("A".parse().unwrap()), Some(Action::ViewGrid));
        assert_eq!(map.lookup("Ctrl+Z".parse().unwrap()), None);
        assert_eq!(map.lookup("Ctrl+Y".parse().unwrap()), Some(Action::Redo));
        assert_eq!(warnings.len(), 2);
    }
}
