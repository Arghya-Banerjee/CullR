//! Zoom-and-pan geometry in normalized image coordinates.

use egui::{Pos2, Rect, Vec2, pos2, vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Zoom {
    #[default]
    Fit,
    Fill,
    One,
    Custom(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Viewport {
    pub(crate) zoom: Zoom,
    pub(crate) center: Vec2,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            zoom: Zoom::Fit,
            center: vec2(0.5, 0.5),
        }
    }
}

impl Viewport {
    pub(crate) fn scale(self, area: Rect, dims: Vec2, dpi: f32) -> f32 {
        let ratios = area.size() / dims.max(Vec2::splat(1.0));
        match self.zoom {
            Zoom::Fit => ratios.x.min(ratios.y),
            Zoom::Fill => ratios.x.max(ratios.y),
            Zoom::One => dpi.recip(),
            Zoom::Custom(zoom) => zoom / dpi,
        }
        .max(0.0001)
    }

    pub(crate) fn image_rect(self, area: Rect, dims: Vec2, dpi: f32) -> Rect {
        let size = dims * self.scale(area, dims, dpi);
        let center = clamped(self.center, area.size(), size);
        Rect::from_min_size(area.center() - center * size, size)
    }

    pub(crate) fn zoom_at(&mut self, area: Rect, dims: Vec2, dpi: f32, cursor: Pos2, zoom: Zoom) {
        let before = self.image_rect(area, dims, dpi);
        let desired = (cursor - before.min) / before.size().max(Vec2::splat(0.0001));
        self.zoom = zoom;
        let size = dims * self.scale(area, dims, dpi);
        self.center = clamped(
            desired - (cursor - area.center()) / size.max(Vec2::splat(0.0001)),
            area.size(),
            size,
        );
    }

    pub(crate) fn toggle(&mut self, area: Rect, dims: Vec2, dpi: f32, cursor: Pos2) {
        let zoom = if self.zoom == Zoom::Fit {
            Zoom::One
        } else {
            Zoom::Fit
        };
        self.zoom_at(area, dims, dpi, cursor, zoom);
    }

    pub(crate) fn wheel(&mut self, area: Rect, dims: Vec2, dpi: f32, cursor: Pos2, wheel: f32) {
        let minimum = Self::default().scale(area, dims, dpi) * dpi;
        let current = self.scale(area, dims, dpi) * dpi;
        let scale = (current * 1.15f32.powf(wheel)).clamp(minimum.min(1.0), 8.0);
        self.zoom_at(area, dims, dpi, cursor, Zoom::Custom(scale));
    }

    pub(crate) fn pan(&mut self, area: Rect, dims: Vec2, dpi: f32, delta: Vec2) {
        let size = dims * self.scale(area, dims, dpi);
        self.center = clamped(
            self.center - delta / size.max(Vec2::splat(0.0001)),
            area.size(),
            size,
        );
    }

    pub(crate) fn anchor(&self, area: Rect, pointer: Option<Pos2>) -> Pos2 {
        pointer
            .filter(|point| area.contains(*point))
            .unwrap_or_else(|| area.center())
    }
}

fn clamped(center: Vec2, area: Vec2, image: Vec2) -> Vec2 {
    let visible = area / image.max(Vec2::splat(0.0001));
    let x = (visible.x * 0.5).clamp(0.0, 0.5);
    let y = (visible.y * 0.5).clamp(0.0, 0.5);
    let clamped = pos2(center.x.clamp(x, 1.0 - x), center.y.clamp(y, 1.0 - y));
    clamped.to_vec2()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_size_is_one_physical_pixel() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let dims = vec2(2400.0, 1600.0);
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            let view = Viewport {
                zoom: Zoom::One,
                ..Viewport::default()
            };
            assert!((view.scale(area, dims, dpi) * dpi - 1.0).abs() < 0.0001);
        }
    }
}
