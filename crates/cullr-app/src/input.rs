//! Translate eframe key events to domain shortcuts.

use cullr_core::{Key, KeyChord, Keymap};

pub(crate) fn actions(ctx: &egui::Context, map: &Keymap) -> Vec<(cullr_core::Action, bool)> {
    let typing = ctx.wants_keyboard_input();
    ctx.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| {
                let egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                else {
                    return None;
                };
                let chord = chord(*key, *modifiers)?;
                if typing
                    && !matches!(chord.key, Key::Escape)
                    && !(chord.ctrl && chord.key == Key::Letter('F'))
                {
                    return None;
                }
                let action = map.lookup(chord).or_else(|| {
                    if chord.shift
                        && matches!(chord.key, Key::Left | Key::Right | Key::Up | Key::Down)
                    {
                        map.lookup(KeyChord {
                            shift: false,
                            ..chord
                        })
                    } else {
                        None
                    }
                })?;
                Some((action, chord.shift))
            })
            .collect()
    })
}

fn chord(key: egui::Key, modifiers: egui::Modifiers) -> Option<KeyChord> {
    let key = match key {
        egui::Key::ArrowLeft => "<left>",
        egui::Key::ArrowRight => "<right>",
        egui::Key::ArrowUp => "<up>",
        egui::Key::ArrowDown => "<down>",
        egui::Key::Slash => "/",
        egui::Key::Backspace => "Backspace",
        _ => key.name(),
    };
    let key = match key {
        "<left>" => Key::Left,
        "<right>" => Key::Right,
        "<up>" => Key::Up,
        "<down>" => Key::Down,
        "OpenBracket" => Key::LeftBracket,
        "CloseBracket" => Key::RightBracket,
        "Questionmark" => Key::Question,
        name => name.parse::<KeyChord>().ok()?.key,
    };
    Some(
        KeyChord {
            key,
            ctrl: modifiers.command || modifiers.ctrl,
            shift: modifiers.shift,
            alt: modifiers.alt,
        }
        .normalized(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_platform_modifiers_and_question_mark() {
        let modifiers = egui::Modifiers {
            shift: true,
            ..egui::Modifiers::default()
        };
        assert_eq!(
            chord(egui::Key::Slash, modifiers).unwrap().key,
            Key::Question
        );
        assert_eq!(
            chord(egui::Key::ArrowRight, egui::Modifiers::default())
                .unwrap()
                .key,
            Key::Right
        );
    }
}
