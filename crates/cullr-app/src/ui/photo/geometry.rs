//! Shared tile placement, virtualization extents, and pointer mapping.

use egui::{Pos2, Rect, Vec2, vec2};

const GRID_GAP: f32 = 10.0;
const STRIP_GAP: f32 = 6.0;
const GRID_CAPTION: f32 = 40.0;

pub(super) fn columns(available: f32, tile_width: f32) -> usize {
    ((available + GRID_GAP) / (tile_width + GRID_GAP))
        .floor()
        .max(1.0) as usize
}

pub(super) struct Geometry {
    columns: usize,
    strip: bool,
    tile_size: Vec2,
    pitch: Vec2,
    gap: f32,
    pub(super) image_height: f32,
}

impl Geometry {
    pub(super) fn new(width: f32, columns: usize, strip: bool) -> Self {
        let (image_height, caption, gap) = if strip {
            (width, 0.0, STRIP_GAP)
        } else {
            ((width * 0.8).round(), GRID_CAPTION, GRID_GAP)
        };
        let tile_size = vec2(width, image_height + caption);
        Self {
            columns,
            strip,
            tile_size,
            pitch: tile_size + vec2(gap, gap),
            gap,
            image_height,
        }
    }

    pub(super) fn step(&self) -> f32 {
        if self.strip {
            self.pitch.x
        } else {
            self.pitch.y
        }
    }

    pub(super) fn extent(&self, groups: usize) -> Vec2 {
        if self.strip {
            vec2(
                (self.pitch.x * groups as f32 - self.gap).max(0.0),
                self.tile_size.y,
            )
        } else {
            vec2(
                self.pitch.x * self.columns as f32 - self.gap,
                (self.pitch.y * groups as f32 - self.gap).max(0.0),
            )
        }
    }

    pub(super) fn cell(&self, origin: Pos2, index: usize) -> Rect {
        let (column, row) = if self.strip {
            (index, 0)
        } else {
            (index % self.columns, index / self.columns)
        };
        Rect::from_min_size(
            origin + vec2(self.pitch.x * column as f32, self.pitch.y * row as f32),
            self.tile_size,
        )
    }

    pub(super) fn index_at(&self, origin: Pos2, pointer: Pos2) -> Option<usize> {
        let offset = pointer - origin;
        let column = (offset.x / self.pitch.x) as usize;
        let row = (offset.y / self.pitch.y) as usize;
        if !self.strip && column >= self.columns {
            return None;
        }
        let index = if self.strip {
            column
        } else {
            row * self.columns + column
        };
        self.cell(origin, index).contains(pointer).then_some(index)
    }
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    #[test]
    fn grid_gutters_are_excluded_from_hit_testing_and_column_count() {
        assert_eq!(columns(389.0, 190.0), 1);
        assert_eq!(columns(390.0, 190.0), 2);

        let grid = Geometry::new(190.0, 2, false);
        let origin = pos2(8.0, 12.0);
        let first = grid.cell(origin, 0);
        assert_eq!(grid.index_at(origin, first.center()), Some(0));
        assert_eq!(
            grid.index_at(origin, grid.cell(origin, 3).center()),
            Some(3)
        );
        let column_gap = pos2(first.right() + 3.0, first.center().y);
        let row_gap = pos2(first.center().x, first.bottom() + 3.0);
        assert_eq!(grid.index_at(origin, column_gap), None);
        assert_eq!(grid.index_at(origin, row_gap), None);
        assert_eq!(grid.extent(2).x, 390.0);
    }

    #[test]
    fn filmstrip_tracks_its_horizontal_pitch() {
        let strip = Geometry::new(60.0, 1, true);
        let origin = pos2(6.0, 6.0);
        assert_eq!(strip.step(), 66.0);
        assert_eq!(strip.extent(3), vec2(192.0, 60.0));
        assert_eq!(
            strip.index_at(origin, strip.cell(origin, 2).center()),
            Some(2)
        );
        assert_eq!(strip.index_at(origin, origin + vec2(62.0, 20.0)), None);
    }
}
