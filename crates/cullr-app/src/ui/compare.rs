//! Two-pane photo comparison with normalized pan and zoom.

use cullr_core::{ImageId, Product};
use egui::{Align2, FontId, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use crate::{
    state::{session::Session, viewport::Viewport},
    textures::{Texture, Textures},
    theme,
    ui::{inspector, photo::FilmstripDrag, workspace},
};

#[derive(Clone, Copy, Eq, PartialEq)]
enum Pane {
    Select,
    Candidate,
}

pub(crate) struct Compare {
    pub(crate) select: Option<ImageId>,
    pub(crate) candidate: Option<ImageId>,
    pub(crate) synchronized: bool,
    focus: Pane,
    select_view: Viewport,
    candidate_view: Viewport,
}

impl Default for Compare {
    fn default() -> Self {
        Self {
            select: None,
            candidate: None,
            synchronized: true,
            focus: Pane::Select,
            select_view: Viewport::default(),
            candidate_view: Viewport::default(),
        }
    }
}

impl Compare {
    pub(crate) fn start(&mut self, active: Option<ImageId>, items: &[ImageId], viewport: Viewport) {
        self.select = active.or_else(|| items.first().copied());
        self.candidate = adjacent(items, self.select, None, 1);
        self.focus = Pane::Select;
        self.select_view = viewport;
        self.candidate_view = viewport;
    }

    pub(crate) fn start_pair(
        &mut self,
        (select, candidate): (ImageId, ImageId),
        active: Option<ImageId>,
        viewport: Viewport,
    ) {
        self.select = Some(select);
        self.candidate = Some(candidate);
        self.select_view = viewport;
        self.candidate_view = viewport;
        self.focus = if active == Some(select) {
            Pane::Select
        } else {
            Pane::Candidate
        };
    }

    pub(crate) fn reconcile(&mut self, items: &[ImageId], retain: impl Fn(ImageId) -> bool) {
        if self.select.is_none_or(|id| !retain(id)) {
            self.select = items
                .first()
                .copied()
                .or_else(|| self.candidate.filter(|&id| retain(id)));
        }
        if self
            .candidate
            .is_none_or(|id| Some(id) == self.select || !retain(id))
        {
            self.candidate = adjacent(items, self.select, None, 1);
        }
    }

    pub(crate) fn move_candidate(&mut self, items: &[ImageId], direction: isize) {
        self.candidate = adjacent(items, self.select, self.candidate, direction).or(self.candidate);
        if self.candidate.is_some() {
            self.focus = Pane::Candidate;
        }
    }

    pub(crate) fn choose_candidate(&mut self, id: ImageId) {
        if Some(id) == self.select {
            self.focus = Pane::Select;
        } else {
            self.candidate = Some(id);
            self.focus = Pane::Candidate;
        }
    }

    fn replace_pane(&mut self, pane: Pane, id: ImageId) {
        match pane {
            Pane::Select if self.candidate == Some(id) => {
                self.swap();
            }
            Pane::Select => self.select = Some(id),
            Pane::Candidate if self.select == Some(id) => {
                if self.candidate.is_none() {
                    self.focus = Pane::Select;
                    return;
                }
                self.swap();
            }
            Pane::Candidate => self.candidate = Some(id),
        }
        self.focus = pane;
    }

    pub(crate) fn swap(&mut self) {
        if self.candidate.is_some() {
            std::mem::swap(&mut self.select, &mut self.candidate);
            std::mem::swap(&mut self.select_view, &mut self.candidate_view);
            self.focus = Pane::Select;
        }
    }

    pub(crate) fn active(&self) -> Option<ImageId> {
        if self.focus == Pane::Candidate {
            self.candidate.or(self.select)
        } else {
            self.select
        }
    }

    pub(crate) fn pair(&self) -> Option<(ImageId, ImageId)> {
        self.select.zip(self.candidate)
    }

    pub(crate) fn viewport(&self) -> Viewport {
        if self.focus == Pane::Candidate {
            self.candidate_view
        } else {
            self.select_view
        }
    }

    pub(crate) fn set_viewport(&mut self, viewport: Viewport) {
        if self.synchronized || self.focus == Pane::Select {
            self.select_view = viewport;
        }
        if self.synchronized || self.focus == Pane::Candidate {
            self.candidate_view = viewport;
        }
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        session: &Session,
        textures: &Textures,
        split: &mut f32,
        overlay: bool,
    ) -> Rect {
        let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let split_x = area.left() + area.width() * split.clamp(0.2, 0.8);
        let divider = Rect::from_min_max(
            pos2(split_x - 2.5, area.top()),
            pos2(split_x + 2.5, area.bottom()),
        );
        let control = ui
            .interact(
                divider,
                ui.make_persistent_id("compare_split"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if control.double_clicked() {
            *split = 0.5;
        } else if control.dragged() && area.width() > 0.0 {
            *split = (*split + control.drag_motion().x / area.width()).clamp(0.2, 0.8);
        }
        let drag = FilmstripDrag::over(ui, area, session);
        let drop_pane = ui.input(|input| {
            input.pointer.interact_pos().and_then(|pos| {
                if pos.x < divider.left() {
                    Some(Pane::Select)
                } else if pos.x > divider.right() {
                    Some(Pane::Candidate)
                } else {
                    None
                }
            })
        });
        if let Some(pane) = drop_pane
            && let Some(id) = drag.and_then(|payload| payload.release(ui))
        {
            self.replace_pane(pane, id);
            ui.ctx().request_repaint();
        }
        let panes = [
            (
                Pane::Select,
                Rect::from_min_max(area.min, pos2(split_x - 3.0, area.bottom())),
                self.select,
                "Select",
            ),
            (
                Pane::Candidate,
                Rect::from_min_max(pos2(split_x + 3.0, area.top()), area.max),
                self.candidate,
                "Candidate",
            ),
        ];
        for (index, (pane, rect, id, title)) in panes.into_iter().enumerate() {
            let choice = ui.input(|input| {
                input.pointer.primary_clicked()
                    && input
                        .pointer
                        .interact_pos()
                        .is_some_and(|pos| rect.contains(pos))
            });
            if choice && id.is_some() {
                self.focus = pane;
            }
            let old = if pane == Pane::Select {
                self.select_view
            } else {
                self.candidate_view
            };
            let mut viewport = old;
            ui.scope_builder(
                UiBuilder::new()
                    .id_salt(("compare_pane", index))
                    .max_rect(rect),
                |ui| {
                    ui.set_min_size(rect.size());
                    ui.set_max_size(rect.size());
                    workspace::loupe(
                        ui,
                        &mut viewport,
                        id.and_then(|id| texture(textures, id)),
                        if id.is_some() {
                            ""
                        } else {
                            "Drop a Filmstrip photo here"
                        },
                        false,
                    );
                },
            );
            if viewport != old {
                if self.synchronized || pane == Pane::Select {
                    self.select_view = viewport;
                }
                if self.synchronized || pane == Pane::Candidate {
                    self.candidate_view = viewport;
                }
                ui.ctx().request_repaint();
            }
            let painter = ui.painter().with_clip_rect(rect);
            let drop_here = drag.is_some() && drop_pane == Some(pane);
            if drop_here || self.focus == pane {
                painter.rect_stroke(
                    rect,
                    0.0,
                    if drop_here {
                        Stroke::new(2.0_f32, theme::ACCENT)
                    } else {
                        Stroke::new(1.0_f32, theme::PRIMARY)
                    },
                    StrokeKind::Inside,
                );
            }
            painter.text(
                rect.right_top() + vec2(-8.0, 7.0),
                Align2::RIGHT_TOP,
                title,
                FontId::proportional(12.0),
                theme::PRIMARY,
            );
            if overlay && let Some(id) = id {
                inspector::overlay(&painter, rect, session, id);
            }
        }
        if self.focus == Pane::Select {
            panes[0].1
        } else {
            panes[1].1
        }
    }
}

pub(crate) fn texture(textures: &Textures, id: ImageId) -> Option<&Texture> {
    textures
        .get(id, Product::Full)
        .or_else(|| textures.get(id, Product::Display(0)))
        .or_else(|| textures.thumb(id))
}

fn adjacent(
    items: &[ImageId],
    select: Option<ImageId>,
    candidate: Option<ImageId>,
    direction: isize,
) -> Option<ImageId> {
    let Some(start) = candidate
        .or(select)
        .and_then(|id| items.iter().position(|&item| item == id))
    else {
        return items.iter().copied().find(|&id| Some(id) != select);
    };
    let next = if direction > 0 {
        items
            .get(start.saturating_add(1)..)?
            .iter()
            .copied()
            .find(|&id| Some(id) != select)
    } else {
        items
            .get(..start)?
            .iter()
            .rev()
            .copied()
            .find(|&id| Some(id) != select)
    };
    if candidate.is_none() {
        next.or_else(|| items.iter().copied().find(|&id| Some(id) != select))
    } else {
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_navigation_skips_the_select() {
        let ids = [ImageId(0), ImageId(1), ImageId(2), ImageId(3)];
        let mut view = Compare::default();
        view.start(Some(ids[1]), &ids, Viewport::default());
        assert_eq!(view.pair(), Some((ids[1], ids[2])));
        view.move_candidate(&ids, -1);
        assert_eq!(view.active(), Some(ids[0]));
        view.swap();
        assert_eq!(view.pair(), Some((ids[0], ids[1])));
    }

    #[test]
    fn replacing_either_pane_keeps_the_other_photo_or_swaps_an_existing_one() {
        let [a, b, c] = [ImageId(0), ImageId(1), ImageId(2)];
        let mut view = Compare::default();
        view.start_pair((a, b), Some(b), Viewport::default());
        view.replace_pane(Pane::Select, c);
        assert_eq!(view.pair(), Some((c, b)));
        assert_eq!(view.active(), Some(c));
        view.replace_pane(Pane::Candidate, c);
        assert_eq!(view.pair(), Some((b, c)));
        assert_eq!(view.active(), Some(c));
    }

    #[test]
    fn synchronized_panes_hold_the_same_normalized_focus() {
        let mut view = Compare::default();
        view.set_viewport(Viewport {
            center: vec2(0.4, 0.6),
            ..Viewport::default()
        });
        assert_eq!(view.select_view.center, view.candidate_view.center);
        view.synchronized = false;
        view.set_viewport(Viewport::default());
        assert_ne!(view.select_view.center, view.candidate_view.center);
    }
}
