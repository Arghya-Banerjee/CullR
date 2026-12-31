//! Embedded artwork for the running Cullr window.

use egui::{ColorImage, IconData};

pub(crate) fn load() -> Option<IconData> {
    match eframe::icon_data::from_png_bytes(include_bytes!("../assets/cullr.png")) {
        Ok(icon) => Some(icon),
        Err(error) => {
            tracing::warn!(%error, "could not decode the embedded window icon");
            None
        }
    }
}

/// Reuse the aperture silhouette as a white mark for the orange brand badge.
pub(crate) fn brand_mark(icon: &IconData) -> ColorImage {
    let mut rgba = icon.rgba.clone();
    let (pixels, _) = rgba.as_chunks_mut::<4>();
    for pixel in pixels {
        pixel[..3].fill(255);
    }
    ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_mark_preserves_the_aperture_alpha() {
        let icon = load().expect("the embedded icon decodes");
        let mark = brand_mark(&icon);
        let (source_pixels, _) = icon.rgba.as_chunks::<4>();
        assert!(
            mark.pixels
                .iter()
                .zip(source_pixels)
                .all(|(pixel, source)| pixel.a() == source[3])
        );
        assert!(mark.pixels.contains(&egui::Color32::WHITE));
    }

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
