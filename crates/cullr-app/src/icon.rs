//! Embedded artwork for the running Cullr window.

use egui::IconData;

pub(crate) fn load() -> Option<IconData> {
    match eframe::icon_data::from_png_bytes(include_bytes!("../assets/cullr.png")) {
        Ok(icon) => Some(icon),
        Err(error) => {
            tracing::warn!(%error, "could not decode the embedded window icon");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_icon_has_transparent_and_opaque_pixels() {
        let Some(icon) = load() else {
            panic!("the bundled icon must decode");
        };
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        let (pixels, _) = icon.rgba.as_chunks::<4>();
        assert_eq!(pixels[0][3], 0);
        assert!(pixels.iter().any(|pixel| pixel[3] == 255));
    }
}
