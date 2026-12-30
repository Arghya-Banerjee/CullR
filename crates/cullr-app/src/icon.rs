//! Procedural Cullr icon, independent of external assets.

use egui::IconData;

use crate::theme;

pub(crate) fn make(size: u32) -> IconData {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    let colors = [theme::RED, theme::YELLOW, theme::GREEN, theme::BLUE, theme::PURPLE];
    for y in 0..size {
        for x in 0..size {
            let column = (x * 12 / size).saturating_sub(1) / 2;
            let stripe = y * 5 / size == 2 && x * 12 / size % 2 == 1 && column < 5;
            let color = if stripe { colors[column as usize] } else { theme::CHROME };
            pixels.extend_from_slice(&color.to_array());
        }
    }
    IconData { rgba: pixels, width: size, height: size }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_opaque_icons_at_both_sizes() {
        for size in [32, 256] {
            let icon = make(size);
            assert_eq!((icon.width, icon.height), (size, size));
            assert_eq!(icon.rgba.len(), (size * size * 4) as usize);
            assert!(icon.rgba.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255));
        }
    }
}
