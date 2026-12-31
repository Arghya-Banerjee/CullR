//! Pixel-aligned outline and solid icons built on a 16-point drawing box.

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use crate::theme;

/// A vector icon painter suitable for the shared shell widgets.
pub(crate) type Icon = fn(&Painter, Rect, Color32);

#[derive(Clone, Copy)]
struct Glyph<'a> {
    painter: &'a Painter,
    top: Pos2,
    scale: f32,
    color: Color32,
}

impl<'a> Glyph<'a> {
    fn new(painter: &'a Painter, rect: Rect, color: Color32) -> Self {
        let size = rect.width().min(rect.height()).max(0.0);
        let dpi = painter.ctx().pixels_per_point();
        let center = rect.center();
        let top = pos2(
            ((center.x - size / 2.0) * dpi).round() / dpi,
            ((center.y - size / 2.0) * dpi).round() / dpi,
        );
        Self {
            painter,
            top,
            scale: size / 16.0,
            color,
        }
    }

    fn at(self, p: [f32; 2]) -> Pos2 {
        self.top + vec2(p[0], p[1]) * self.scale
    }

    fn stroke(self) -> Stroke {
        Stroke::new((1.5 * self.scale).max(0.9), self.color)
    }

    fn path(self, points: &[[f32; 2]]) {
        let stroke = self.stroke();
        for segment in points.windows(2) {
            self.painter
                .line_segment([self.at(segment[0]), self.at(segment[1])], stroke);
        }
        for &point in points {
            self.painter
                .circle_filled(self.at(point), stroke.width / 2.0, self.color);
        }
    }

    fn frame(self, min: [f32; 2], max: [f32; 2], radius: u8) {
        self.painter.rect_stroke(
            Rect::from_min_max(self.at(min), self.at(max)),
            radius,
            self.stroke(),
            egui::StrokeKind::Inside,
        );
    }

    fn circle(self, point: [f32; 2], radius: f32) {
        self.painter
            .circle_stroke(self.at(point), radius * self.scale, self.stroke());
    }

    fn dot(self, point: [f32; 2], radius: f32) {
        self.painter
            .circle_filled(self.at(point), radius * self.scale, self.color);
    }
}

/// Draws the search lens and handle.
pub(crate) fn draw_search(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.circle([7.0, 7.0], 4.0);
    g.path(&[[10.0, 10.0], [14.0, 14.0]]);
}

/// Draws the folder outline and tab.
pub(crate) fn draw_folder(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[
        [2.0, 5.0],
        [2.0, 13.0],
        [14.0, 13.0],
        [14.0, 5.0],
        [8.0, 5.0],
        [6.0, 3.0],
        [3.0, 3.0],
        [2.0, 4.0],
        [2.0, 5.0],
    ]);
}

/// Draws a right-facing disclosure chevron.
pub(crate) fn draw_chevron_right(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[[6.0, 3.5], [10.5, 8.0], [6.0, 12.5]]);
}

/// Draws a down-facing disclosure chevron.
pub(crate) fn draw_chevron_down(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[[3.5, 6.0], [8.0, 10.5], [12.5, 6.0]]);
}

/// Draws the four cells of the Grid mode icon.
pub(crate) fn draw_grid_2x2(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    for y in [2.0, 9.0] {
        for x in [2.0, 9.0] {
            g.frame([x, y], [x + 5.0, y + 5.0], 1);
        }
    }
}

/// Draws a focus frame for Loupe mode.
pub(crate) fn draw_loupe(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[[6.0, 2.5], [2.5, 2.5], [2.5, 6.0]]);
    g.path(&[[10.0, 2.5], [13.5, 2.5], [13.5, 6.0]]);
    g.path(&[[13.5, 10.0], [13.5, 13.5], [10.0, 13.5]]);
    g.path(&[[6.0, 13.5], [2.5, 13.5], [2.5, 10.0]]);
    g.circle([8.0, 8.0], 2.2);
}

/// Draws a reference above two smaller survey tiles.
pub(crate) fn draw_survey(painter: &Painter, rect: Rect, color: Color32) {
    let half = (rect.width() - 2.0) / 2.0;
    let height = (rect.height() - 2.0) / 2.0;
    for (offset, size) in [
        (vec2(0.0, 0.0), vec2(rect.width(), height)),
        (vec2(0.0, height + 2.0), vec2(half, height)),
        (vec2(half + 2.0, height + 2.0), vec2(half, height)),
    ] {
        painter.rect_stroke(
            Rect::from_min_size(rect.min + offset, size),
            0.0,
            Stroke::new(1.0_f32, color),
            egui::StrokeKind::Inside,
        );
    }
}

/// Draws the two Compare panes.
pub(crate) fn draw_compare_split(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.frame([2.0, 3.0], [14.0, 13.0], 2);
    g.path(&[[8.0, 3.0], [8.0, 13.0]]);
}

/// Draws two circular arrows for a manual refresh.
pub(crate) fn draw_refresh(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[
        [2.5, 7.0],
        [3.5, 4.5],
        [5.5, 3.0],
        [8.0, 2.5],
        [10.5, 3.0],
        [12.5, 4.5],
        [13.5, 6.5],
    ]);
    g.path(&[[13.5, 3.5], [13.5, 6.5], [10.5, 6.5]]);
    g.path(&[
        [13.5, 9.0],
        [12.5, 11.5],
        [10.5, 13.0],
        [8.0, 13.5],
        [5.5, 13.0],
        [3.5, 11.5],
        [2.5, 9.5],
    ]);
    g.path(&[[2.5, 12.5], [2.5, 9.5], [5.5, 9.5]]);
}

/// Draws a centered plus.
pub(crate) fn draw_plus(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[[3.5, 8.0], [12.5, 8.0]]);
    g.path(&[[8.0, 3.5], [8.0, 12.5]]);
}

/// Draws a diagonal pushpin.
pub(crate) fn draw_pin(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[
        [9.0, 2.5],
        [13.5, 7.0],
        [11.0, 7.5],
        [9.0, 11.0],
        [5.0, 7.0],
        [8.5, 5.0],
        [9.0, 2.5],
    ]);
    g.path(&[[7.0, 9.0], [2.5, 13.5]]);
}

/// Draws the history clock.
pub(crate) fn draw_clock(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.circle([8.0, 8.0], 5.8);
    g.path(&[[8.0, 4.5], [8.0, 8.0], [11.0, 8.0]]);
}

/// Draws the drive chassis and its status dot.
pub(crate) fn draw_hard_drive(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[[2.0, 10.0], [4.0, 4.0], [12.0, 4.0], [14.0, 10.0]]);
    g.frame([2.0, 9.0], [14.0, 13.0], 2);
    g.dot([11.0, 11.0], 0.7);
}

/// Draws a filled pick indicator.
pub(crate) fn draw_check_circle_filled(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.dot([8.0, 8.0], 7.0);
    Glyph {
        color: theme::MATTE,
        ..g
    }
    .path(&[[4.5, 8.0], [7.0, 10.5], [11.6, 5.2]]);
}

/// Draws the unflagged pennant and pole.
pub(crate) fn draw_flag_outline(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[
        [3.5, 14.0],
        [3.5, 2.5],
        [12.5, 4.0],
        [11.0, 7.0],
        [3.5, 7.0],
    ]);
}

/// Draws a filled reject indicator.
pub(crate) fn draw_x_circle_filled(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.dot([8.0, 8.0], 7.0);
    let cut = Glyph {
        color: theme::MATTE,
        ..g
    };
    cut.path(&[[5.1, 5.1], [10.9, 10.9]]);
    cut.path(&[[10.9, 5.1], [5.1, 10.9]]);
}

/// Draws paired ascending and descending arrows.
pub(crate) fn draw_sort_arrows(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[[5.0, 13.0], [5.0, 3.0]]);
    g.path(&[[2.3, 5.7], [5.0, 3.0], [7.7, 5.7]]);
    g.path(&[[11.0, 3.0], [11.0, 13.0]]);
    g.path(&[[8.3, 10.3], [11.0, 13.0], [13.7, 10.3]]);
}

/// Draws a centered checkmark.
pub(crate) fn draw_check(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[[3.0, 8.1], [6.5, 11.8], [13.2, 4.4]]);
}

/// Draws a thumbnail frame with a landscape motif.
pub(crate) fn draw_image(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.frame([2.0, 3.0], [14.0, 13.0], 2);
    g.dot([5.5, 6.0], 0.9);
    g.path(&[
        [3.0, 12.0],
        [7.3, 8.5],
        [9.2, 10.1],
        [11.0, 7.7],
        [13.0, 10.0],
    ]);
}

/// Draws a reset arrow.
pub(crate) fn draw_clear(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[[3.0, 3.0], [3.0, 7.0], [7.0, 7.0]]);
    g.path(&[
        [3.0, 7.0],
        [5.0, 4.0],
        [8.0, 3.0],
        [11.5, 4.0],
        [13.0, 7.0],
        [12.3, 10.7],
        [9.5, 13.0],
        [6.0, 12.8],
    ]);
}

/// Draws a horizontal ellipsis for hidden breadcrumbs.
pub(crate) fn draw_more(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    for x in [4.0, 8.0, 12.0] {
        g.dot([x, 8.0], 0.95);
    }
}

/// Draws the minimize dash.
pub(crate) fn draw_win_min(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[[3.5, 8.0], [12.5, 8.0]]);
}

/// Draws the maximize window outline.
pub(crate) fn draw_win_max(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.frame([3.5, 3.5], [12.5, 12.5], 1);
}

/// Draws overlapping window outlines.
pub(crate) fn draw_win_restore(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.frame([3.0, 5.5], [10.5, 13.0], 1);
    g.path(&[
        [5.5, 5.5],
        [5.5, 3.0],
        [13.0, 3.0],
        [13.0, 10.5],
        [10.5, 10.5],
    ]);
}

/// Draws the close or clear cross.
pub(crate) fn draw_win_close(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    g.path(&[[4.0, 4.0], [12.0, 12.0]]);
    g.path(&[[12.0, 4.0], [4.0, 12.0]]);
}

/// Draws a solid five-point star.
pub(crate) fn draw_star_filled(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    let points = star_points(g);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(g.at([8.0, 8.0]), color);
    for point in points {
        mesh.colored_vertex(point, color);
    }
    for index in 0..10_u32 {
        mesh.add_triangle(0, index + 1, (index + 1) % 10 + 1);
    }
    painter.add(Shape::mesh(mesh));
}

/// Draws an outline five-point star.
pub(crate) fn draw_star_outline(painter: &Painter, rect: Rect, color: Color32) {
    let g = Glyph::new(painter, rect, color);
    painter.add(Shape::closed_line(star_points(g).to_vec(), g.stroke()));
}

fn star_points(g: Glyph<'_>) -> [Pos2; 10] {
    std::array::from_fn(|index| {
        let angle = index as f32 * std::f32::consts::TAU / 10.0 - std::f32::consts::FRAC_PI_2;
        let radius = if index.is_multiple_of(2) { 7.2 } else { 3.2 };
        g.at([8.0 + angle.cos() * radius, 8.0 + angle.sin() * radius])
    })
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Bottom,
    Right,
}

fn panel(painter: &Painter, rect: Rect, color: Color32, side: Side, open: bool) {
    let g = Glyph::new(painter, rect, color);
    g.frame([1.8, 3.0], [14.2, 13.0], 2);
    let (start, end, min, max) = match side {
        Side::Left => ([6.0, 3.3], [6.0, 12.7], [2.5, 3.7], [6.0, 12.3]),
        Side::Bottom => ([2.1, 9.2], [13.9, 9.2], [2.5, 9.2], [13.5, 12.3]),
        Side::Right => ([10.0, 3.3], [10.0, 12.7], [10.0, 3.7], [13.5, 12.3]),
    };
    if open {
        painter.rect_filled(Rect::from_min_max(g.at(min), g.at(max)), 0, color);
    }
    g.path(&[start, end]);
}

/// Draws the left panel in its collapsed state.
pub(crate) fn draw_panel_left(painter: &Painter, rect: Rect, color: Color32) {
    panel(painter, rect, color, Side::Left, false);
}

/// Draws the left panel in its visible state.
pub(crate) fn draw_panel_left_open(painter: &Painter, rect: Rect, color: Color32) {
    panel(painter, rect, color, Side::Left, true);
}

/// Draws the bottom panel in its collapsed state.
pub(crate) fn draw_panel_bottom(painter: &Painter, rect: Rect, color: Color32) {
    panel(painter, rect, color, Side::Bottom, false);
}

/// Draws the bottom panel in its visible state.
pub(crate) fn draw_panel_bottom_open(painter: &Painter, rect: Rect, color: Color32) {
    panel(painter, rect, color, Side::Bottom, true);
}

/// Draws the right panel in its collapsed state.
pub(crate) fn draw_panel_right(painter: &Painter, rect: Rect, color: Color32) {
    panel(painter, rect, color, Side::Right, false);
}

/// Draws the right panel in its visible state.
pub(crate) fn draw_panel_right_open(painter: &Painter, rect: Rect, color: Color32) {
    panel(painter, rect, color, Side::Right, true);
}
