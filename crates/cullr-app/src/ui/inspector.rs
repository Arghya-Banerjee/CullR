//! Navigator, display histogram and in-image EXIF overlay.

use cullr_core::{ExifSummary, ImageId};
use cullr_decode::Histogram;
use egui::{
    Align2, FontId, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2,
};

use crate::{
    state::{
        session::Session,
        viewport::{Viewport, Zoom},
    },
    textures::Texture,
    theme,
    ui::{photo, workspace},
};

pub(crate) fn navigator(
    ui: &mut Ui,
    texture: Option<&Texture>,
    viewport: &mut Viewport,
    loupe: Rect,
) {
    ui.horizontal(|ui| workspace::zoom_buttons(ui, viewport));
    let Some(texture) = texture else { return };
    let (canvas, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 160.0), Sense::click_and_drag());
    let area = photo::fit(canvas, texture.pixels);
    let painter = ui.painter().with_clip_rect(canvas);
    painter.rect_filled(canvas, 0.0, theme::MATTE);
    texture.paint(&painter, area, 1.0);
    if (response.clicked() || response.dragged())
        && area.is_positive()
        && let Some(pos) = response.interact_pointer_pos()
    {
        viewport.center = ((pos - area.min) / area.size()).clamp(vec2(0.0, 0.0), vec2(1.0, 1.0));
    }
    if viewport.zoom != Zoom::Fit && loupe.is_positive() {
        let original = vec2(texture.dimensions.0 as f32, texture.dimensions.1 as f32);
        let image_rect = viewport.image_rect(loupe, original, ui.ctx().pixels_per_point());
        let focus = loupe.intersect(image_rect);
        if image_rect.is_positive() && focus.is_positive() {
            let rect = Rect::from_min_max(
                area.min + (focus.min - image_rect.min) / image_rect.size() * area.size(),
                area.min + (focus.max - image_rect.min) / image_rect.size() * area.size(),
            );
            painter.rect_stroke(
                rect,
                0.0,
                Stroke::new(1.0_f32, theme::PRIMARY),
                StrokeKind::Inside,
            );
        }
    }
}

pub(crate) fn histogram(ui: &mut Ui, histogram: Option<&Histogram>, exif: Option<&ExifSummary>) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 100.0), Sense::hover());
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(area, 6, theme::INPUT);
    let plot = area.shrink(4.0);
    for division in 1..4_u8 {
        let x = plot.left() + plot.width() * f32::from(division) / 4.0;
        painter.vline(x, plot.y_range(), Stroke::new(1.0_f32, theme::CHART_RULE));
    }
    if let Some(histogram) = histogram {
        // Label colors double as channel colors in the histogram.
        let high = [
            &histogram.red,
            &histogram.green,
            &histogram.blue,
            &histogram.luma,
        ]
        .into_iter()
        .flatten()
        .copied()
        .max()
        .unwrap_or(1)
        .max(1) as f32;
        let point = |bins: &[u32; 256], index: usize| {
            let previous = bins[index.saturating_sub(1)] as f32;
            let current = bins[index] as f32;
            let next = bins[(index + 1).min(255)] as f32;
            let level = (previous + 2.0 * current + next) / (4.0 * high);
            pos2(
                plot.left() + plot.width() * index as f32 / 255.0,
                plot.bottom() - plot.height() * level,
            )
        };
        for (bins, color) in [
            (&histogram.luma, theme::SECONDARY),
            (&histogram.red, theme::RED),
            (&histogram.green, theme::GREEN),
            (&histogram.blue, theme::BLUE),
        ] {
            let mut mesh = Mesh::default();
            let tint = color.gamma_multiply(0.24);
            for index in 0..bins.len() {
                let top = point(bins, index);
                mesh.colored_vertex(top, tint);
                mesh.colored_vertex(pos2(top.x, plot.bottom()), tint);
                if index > 0 {
                    let previous = (index as u32 - 1) * 2;
                    mesh.add_triangle(previous, previous + 1, previous + 2);
                    mesh.add_triangle(previous + 1, previous + 3, previous + 2);
                }
            }
            painter.add(Shape::mesh(mesh));
            painter.add(Shape::line(
                (0..bins.len()).map(|index| point(bins, index)).collect(),
                Stroke::new(1.0_f32, color.gamma_multiply(0.7)),
            ));
        }
    }
    ui.painter().rect_stroke(
        area,
        6,
        Stroke::new(1.0_f32, theme::HAIRLINE),
        StrokeKind::Inside,
    );
    ui.add_space(8.0);
    if let Some(exif) = exif {
        let exposure = exposure(exif);
        if !exposure.is_empty() {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&exposure)
                        .monospace()
                        .size(11.0)
                        .color(theme::READOUT),
                )
                .truncate(),
            )
            .on_hover_text(exposure);
        }
    }
    ui.add_space(5.0);
}

fn exposure(exif: &ExifSummary) -> String {
    let mut values = Vec::new();
    if let Some(iso) = exif.iso {
        values.push(format!("ISO {iso}"));
    }
    if let Some(mm) = exif.focal_length_mm {
        values.push(format!("{mm:.1} mm"));
    }
    if let Some(f) = exif.aperture {
        values.push(format!("f/{f:.1}"));
    }
    if let Some(shutter) = exif.exposure {
        values.push(shutter.to_string());
    }
    values.join(" • ")
}

pub(crate) fn overlay(painter: &Painter, area: Rect, session: &Session, id: ImageId) {
    let Some(entry) = session.catalog.entry(id) else {
        return;
    };
    let image = entry.exif.as_ref();
    let mut first = entry.file_name.clone();
    if let Some((w, h)) = image
        .map(|exif| exif.dimensions)
        .filter(|&(w, h)| w != 0 && h != 0)
    {
        first.push_str(&format!(" · {w} × {h}"));
    }
    let mut second = Vec::new();
    if let Some(exif) = image {
        second.extend(
            [exif.model.as_deref(), exif.lens.as_deref()]
                .into_iter()
                .flatten()
                .map(str::to_owned),
        );
        let values = exposure(exif);
        if !values.is_empty() {
            second.push(values);
        }
        if let Some(time) = exif.capture_time {
            second.push(time.to_string());
        }
    }
    let second = second.join(" · ");
    let size = vec2(
        area.width().min(500.0) - 12.0,
        if second.is_empty() { 26.0 } else { 43.0 },
    );
    if size.x <= 0.0 {
        return;
    }
    let box_rect = Rect::from_min_size(area.min + vec2(6.0, 6.0), size);
    let painter = painter.with_clip_rect(box_rect.intersect(area));
    painter.rect_filled(box_rect, 0.0, theme::MATTE.gamma_multiply(0.8));
    painter.text(
        pos(box_rect, 7.0, 4.0),
        Align2::LEFT_TOP,
        first,
        FontId::proportional(12.0),
        theme::PRIMARY,
    );
    if let Some(metadata) = session.catalog.metadata(id) {
        photo::stars(
            &painter,
            Rect::from_min_size(pos(box_rect, size.x - 72.0, 5.0), vec2(66.0, 13.0)),
            metadata.rating,
            1.0,
        );
    }
    if !second.is_empty() {
        painter.text(
            pos(box_rect, 7.0, 23.0),
            Align2::LEFT_TOP,
            second,
            FontId::proportional(11.0),
            theme::PRIMARY,
        );
    }
}

fn pos(rect: Rect, x: f32, y: f32) -> Pos2 {
    rect.min + vec2(x, y)
}
