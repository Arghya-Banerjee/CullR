//! Selection, focus and visible-order range operations.

use std::collections::{BTreeSet, HashSet};

use crate::ImageId;

/// View mode used to determine edit targets.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    /// Target the selection.
    #[default]
    Grid,
    /// Target the active photo.
    Loupe,
    /// Target the focused photo.
    Compare,
    /// Review a folder-scoped shortlist and target its focused photo.
    Survey,
}

/// Selected photos and active focus.
#[derive(Clone, Debug, Default)]
pub struct Selection {
    active: Option<ImageId>,
    selected: BTreeSet<ImageId>,
    anchor: Option<ImageId>,
    previous_view: Vec<ImageId>,
}

impl Selection {
    /// Returns the active photo.
    pub const fn active(&self) -> Option<ImageId> {
        self.active
    }

    /// Iterates selected IDs in ascending index order.
    pub fn selected(&self) -> impl ExactSizeIterator<Item = ImageId> + '_ {
        self.selected.iter().copied()
    }

    /// Reports whether the photo is selected.
    pub fn selected_contains(&self, id: ImageId) -> bool {
        self.selected.contains(&id)
    }

    /// Selects and focuses one item.
    pub fn click(&mut self, id: ImageId) {
        self.selected.clear();
        self.selected.insert(id);
        self.active = Some(id);
        self.anchor = Some(id);
    }

    /// Toggles a photo's membership.
    pub fn ctrl_click(&mut self, id: ImageId) {
        if !self.selected.remove(&id) {
            self.selected.insert(id);
        }
        self.active = Some(id);
        self.anchor = Some(id);
    }

    /// Selects the inclusive range in visible order.
    pub fn shift_click(&mut self, id: ImageId, view: &[ImageId]) {
        let Some(end) = view.iter().position(|&item| item == id) else {
            return;
        };
        if let Some(start) = self
            .anchor
            .and_then(|anchor| view.iter().position(|&item| item == anchor))
        {
            self.selected = view[start.min(end)..=start.max(end)]
                .iter()
                .copied()
                .collect();
            self.active = Some(id);
        } else {
            self.click(id);
        }
    }

    /// Selects all visible photos.
    pub fn select_all(&mut self, view: &[ImageId]) {
        self.selected = view.iter().copied().collect();
        self.active = self
            .active
            .filter(|id| self.selected.contains(id))
            .or_else(|| view.first().copied());
        self.anchor = self.active;
        self.previous_view = view.to_vec();
    }

    /// Moves focus within the visible list.
    pub fn move_active(&mut self, view: &[ImageId], delta: isize) -> bool {
        if view.is_empty() {
            return false;
        }
        let id = self
            .active
            .and_then(|id| view.iter().position(|&item| item == id))
            .map_or(view[0], |index| {
                view[index.saturating_add_signed(delta).min(view.len() - 1)]
            });
        if Some(id) == self.active {
            return false;
        }
        self.click(id);
        true
    }

    /// Drops filtered photos and keeps the active position when possible.
    pub fn retain(&mut self, view: &[ImageId]) {
        let visible: HashSet<_> = view.iter().copied().collect();
        self.selected.retain(|id| visible.contains(id));
        if let Some(active) = self.active.filter(|id| !visible.contains(id)) {
            let index = self
                .previous_view
                .iter()
                .position(|&id| id == active)
                .unwrap_or(0);
            self.active = view.get(index.min(view.len().saturating_sub(1))).copied();
            self.selected.extend(self.active);
        }
        if self.anchor.is_some_and(|id| !visible.contains(&id)) {
            self.anchor = self.active;
        }
        self.previous_view = view.to_vec();
    }

    /// Clears active, anchor and selection.
    pub fn clear(&mut self) {
        self.active = None;
        self.anchor = None;
        self.selected.clear();
    }

    /// Resolves the targets of an edit in the active mode.
    pub fn targets(&self, mode: ViewMode) -> Vec<ImageId> {
        match mode {
            ViewMode::Grid => self.selected().collect(),
            ViewMode::Loupe | ViewMode::Compare | ViewMode::Survey => {
                self.active.into_iter().collect()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_range_follows_filtered_order() {
        let [a, b, c, d] = [ImageId(4), ImageId(1), ImageId(9), ImageId(2)];
        let mut selection = Selection::default();
        selection.retain(&[a, b, c, d]);
        selection.click(b);
        selection.shift_click(c, &[a, b, c, d]);
        assert_eq!(selection.selected().collect::<Vec<_>>(), [b, c]);
        selection.retain(&[a, b, d]);
        assert_eq!(selection.active(), Some(d));
        assert_eq!(selection.targets(ViewMode::Loupe), [d]);
    }
}
