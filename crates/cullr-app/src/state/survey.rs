//! Folder-scoped shortlist, reference, and reversible removals.

use cullr_core::{ImageId, Selection};

#[derive(Clone, Copy)]
struct Photo {
    id: ImageId,
    shortlisted: bool,
}

#[derive(Clone, Copy)]
struct Removal {
    id: ImageId,
    was_reference: bool,
}

#[derive(Default)]
pub(crate) struct Survey {
    photos: Vec<Photo>,
    removed: Vec<Removal>,
    initialized: bool,
    focus: Option<ImageId>,
    reference: Option<ImageId>,
    page_anchor: Option<ImageId>,
}

pub(crate) struct Page {
    pub(crate) photos: Vec<ImageId>,
    pub(crate) previous: Option<ImageId>,
    pub(crate) next: Option<ImageId>,
    pub(crate) index: usize,
    pub(crate) count: usize,
}

impl Survey {
    pub(crate) fn seed(&mut self, selection: &Selection, visible: &[ImageId]) {
        if self.initialized || visible.is_empty() {
            return;
        }
        self.initialized = true;
        self.photos.extend(
            visible
                .iter()
                .copied()
                .filter(|&id| selection.selected_contains(id))
                .map(|id| Photo {
                    id,
                    shortlisted: true,
                }),
        );
        let focus = selection
            .active()
            .filter(|&id| self.contains(id))
            .or_else(|| self.members().next());
        if let Some(id) = focus.or(selection.active().filter(|id| visible.contains(id))) {
            self.add(id);
        }
    }

    pub(crate) fn start_selection(&mut self, selection: &Selection, visible: &[ImageId]) {
        *self = Self::default();
        self.seed(selection, visible);
    }

    pub(crate) fn members(&self) -> impl DoubleEndedIterator<Item = ImageId> + Clone + '_ {
        self.photos
            .iter()
            .filter(|photo| photo.shortlisted)
            .map(|photo| photo.id)
    }

    pub(crate) fn contains(&self, id: ImageId) -> bool {
        self.members().any(|member| member == id)
    }

    pub(crate) fn len(&self) -> usize {
        self.photos.len() - self.removed.len()
    }

    pub(crate) fn active(&self) -> Option<ImageId> {
        self.focus
    }

    pub(crate) fn reference(&self) -> Option<ImageId> {
        self.reference
    }

    pub(crate) fn add(&mut self, id: ImageId) {
        self.initialized = true;
        if let Some(photo) = self.photos.iter_mut().find(|photo| photo.id == id) {
            photo.shortlisted = true;
            self.removed.retain(|removal| removal.id != id);
        } else {
            self.photos.push(Photo {
                id,
                shortlisted: true,
            });
        }
        self.focus(id);
    }

    pub(crate) fn focus(&mut self, id: ImageId) {
        if self.contains(id) {
            self.focus = Some(id);
            if self.reference != Some(id) {
                self.page_anchor = Some(id);
            }
        }
    }

    pub(crate) fn step(&mut self, delta: isize) {
        let current = self
            .members()
            .position(|id| Some(id) == self.focus)
            .unwrap_or(0);
        let target = current
            .saturating_add_signed(delta)
            .min(self.len().saturating_sub(1));
        let id = self.members().nth(target);
        if let Some(id) = id {
            self.focus(id);
        }
    }

    pub(crate) fn toggle_reference(&mut self, id: ImageId) {
        if !self.contains(id) {
            return;
        }
        if self.reference == Some(id) {
            self.reference = None;
            self.page_anchor = self.focus;
        } else {
            self.reference = Some(id);
            if self.page_anchor == Some(id) {
                let index = self.photos.iter().position(|photo| photo.id == id);
                self.page_anchor = index.and_then(|index| self.neighbor(index + 1, Some(id)));
            }
        }
    }

    pub(crate) fn remove(&mut self, id: ImageId) {
        let Some(index) = self
            .photos
            .iter()
            .position(|photo| photo.id == id && photo.shortlisted)
        else {
            return;
        };
        self.photos[index].shortlisted = false;
        self.removed.push(Removal {
            id,
            was_reference: self.reference == Some(id),
        });
        self.repair_focus(id, index);
    }

    pub(crate) fn can_restore(&self) -> bool {
        !self.removed.is_empty()
    }

    pub(crate) fn restore(&mut self) {
        if let Some(removal) = self.removed.pop() {
            self.add(removal.id);
            if removal.was_reference && self.reference.is_none() {
                self.toggle_reference(removal.id);
            }
        }
    }

    pub(crate) fn discard(&mut self, id: ImageId) {
        if let Some(index) = self.photos.iter().position(|photo| photo.id == id) {
            self.photos.remove(index);
            self.removed.retain(|removal| removal.id != id);
            self.repair_focus(id, index);
        }
    }

    fn repair_focus(&mut self, id: ImageId, index: usize) {
        if self.reference == Some(id) {
            self.reference = None;
        }
        let moved_focus = self.focus == Some(id);
        if moved_focus {
            self.focus = self.neighbor(index, None);
        }
        if self.page_anchor == Some(id) || moved_focus && self.focus != self.reference {
            self.page_anchor = self
                .focus
                .filter(|&focus| Some(focus) != self.reference)
                .or_else(|| self.neighbor(index, self.reference));
        }
    }

    fn neighbor(&self, index: usize, skip: Option<ImageId>) -> Option<ImageId> {
        let (before, after) = self.photos.split_at(index.min(self.photos.len()));
        after
            .iter()
            .chain(before.iter().rev())
            .find(|photo| photo.shortlisted && Some(photo.id) != skip)
            .map(|photo| photo.id)
    }

    pub(crate) fn compare_pair(&self) -> Option<(ImageId, ImageId)> {
        let focus = self.focus?;
        let select = self
            .reference
            .or_else(|| self.members().find(|&id| id != focus))?;
        let candidate = if select == focus {
            self.page_anchor
                .filter(|&id| id != select)
                .or_else(|| self.members().find(|&id| id != select))?
        } else {
            focus
        };
        Some((select, candidate))
    }

    pub(crate) fn page(&self, capacity: usize) -> Page {
        let reference = self.reference.filter(|_| capacity > 1 || self.len() == 1);
        let mut candidates = self.members().filter(|&id| Some(id) != reference);
        let per_page = capacity
            .saturating_sub(usize::from(reference.is_some()))
            .max(1);
        let count = (self.len() - usize::from(reference.is_some()))
            .div_ceil(per_page)
            .max(1);
        let anchor = if reference == self.reference {
            self.page_anchor.or(self.focus)
        } else {
            self.focus
        };
        let index = candidates
            .clone()
            .position(|id| Some(id) == anchor)
            .unwrap_or(0)
            / per_page;
        let photos = reference
            .into_iter()
            .chain(candidates.clone().skip(index * per_page).take(per_page))
            .collect();
        let previous = index
            .checked_sub(1)
            .and_then(|page| candidates.clone().nth(page * per_page));
        let next = candidates.nth((index + 1) * per_page);
        Page {
            photos,
            previous,
            next,
            index,
            count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortlist_keeps_visible_seed_order_and_restores_removals() {
        let [a, b, c, d] = [ImageId(8), ImageId(3), ImageId(6), ImageId(4)];
        let mut selection = Selection::default();
        selection.select_all(&[a, b, c, d]);
        let mut survey = Survey::default();
        survey.seed(&selection, &[a, b, c, d]);
        survey.focus(b);
        survey.remove(b);
        survey.remove(c);
        survey.discard(a);
        survey.seed(&selection, &[d, c, b]);
        assert_eq!(survey.active(), Some(d));
        survey.restore();
        survey.restore();
        assert_eq!(survey.members().collect::<Vec<_>>(), [b, c, d]);
        assert_eq!(survey.active(), Some(b));
        survey.remove(b);
        survey.discard(b);
        assert!(!survey.can_restore());
        assert_eq!(survey.members().collect::<Vec<_>>(), [c, d]);
    }

    #[test]
    fn reference_stays_on_the_focused_page_and_survives_compare() {
        let [a, b, c, d] = [ImageId(0), ImageId(1), ImageId(2), ImageId(3)];
        let mut survey = Survey::default();
        for id in [a, b, c, d] {
            survey.add(id);
        }
        survey.toggle_reference(a);
        survey.focus(c);
        assert_eq!(survey.page(3).photos, [a, b, c]);
        survey.focus(d);
        assert_eq!(survey.compare_pair(), Some((a, d)));
        assert_eq!(survey.page(3).photos, [a, d]);
        survey.focus(a);
        assert_eq!(survey.page(3).photos, [a, d]);
        survey.remove(a);
        assert!(survey.page(2).photos.contains(&survey.active().unwrap()));
        survey.restore();
        assert_eq!(survey.reference(), Some(a));
        assert_eq!(survey.active(), Some(a));
    }
}
