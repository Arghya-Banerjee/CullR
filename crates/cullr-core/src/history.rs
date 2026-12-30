//! Bounded history and field-level application to the catalog.

use std::collections::{BTreeMap, VecDeque};

use crate::{Catalog, FieldValue, MetadataField, SidecarId};

const CAPACITY: usize = 256;

/// Reversible change to one field on one record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FieldChange {
    /// Record whose field changes.
    pub sidecar: SidecarId,
    /// Field changed.
    pub field: MetadataField,
    /// Value before the action.
    pub before: FieldValue,
    /// Value after the action.
    pub after: FieldValue,
}

/// Effective changes performed by a single user action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Edit {
    /// Action label.
    pub label: &'static str,
    /// Reversible field changes.
    pub changes: Vec<FieldChange>,
}

/// Whether to apply or revert an edit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    /// Apply the edit.
    Forward,
    /// Revert the edit.
    Backward,
}

/// Fields to merge into the current on-disk sidecar.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SidecarPatchIntent {
    /// Effective field values in application order.
    pub values: Vec<FieldValue>,
}

/// Undo and redo stacks.
#[derive(Debug, Default)]
pub struct History {
    undo: VecDeque<Edit>,
    redo: Vec<Edit>,
}

impl History {
    /// Records a nonempty edit and clears redo.
    pub fn push(&mut self, edit: Edit) {
        if edit.changes.is_empty() {
            return;
        }
        if self.undo.len() == CAPACITY {
            self.undo.pop_front();
        }
        self.undo.push_back(edit);
        self.redo.clear();
    }

    /// Returns the latest edit to revert.
    pub fn undo(&mut self) -> Option<&Edit> {
        self.redo.push(self.undo.pop_back()?);
        self.redo.last()
    }

    /// Returns the next edit to reapply.
    pub fn redo(&mut self) -> Option<&Edit> {
        self.undo.push_back(self.redo.pop()?);
        self.undo.back()
    }

    /// Reports whether undo is available.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Reports whether redo is available.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Removes undo or redo actions that touch records deleted from the catalog.
    pub fn forget_sidecars(&mut self, removed: &std::collections::HashSet<SidecarId>) {
        let survives = |edit: &Edit| {
            edit.changes
                .iter()
                .all(|change| !removed.contains(&change.sidecar))
        };
        self.undo.retain(survives);
        self.redo.retain(survives);
    }
}

impl Catalog {
    /// Applies an edit and returns effective sidecar patches.
    pub fn apply(&mut self, edit: &Edit) -> Vec<(SidecarId, SidecarPatchIntent)> {
        self.apply_edit(edit, Direction::Forward)
    }

    /// Applies or reverts an edit and returns effective sidecar patches.
    pub fn apply_edit(
        &mut self,
        edit: &Edit,
        direction: Direction,
    ) -> Vec<(SidecarId, SidecarPatchIntent)> {
        let mut intents = BTreeMap::<_, SidecarPatchIntent>::new();
        let mut apply = |change: &FieldChange| {
            let Some(metadata) = self.metadata_mut(change.sidecar) else {
                return;
            };
            let value = match direction {
                Direction::Forward => &change.after,
                Direction::Backward => &change.before,
            };
            if value.field() == change.field && metadata.value(change.field) != *value {
                metadata.set_value(value.clone());
                intents
                    .entry(change.sidecar)
                    .or_default()
                    .values
                    .push(value.clone());
            }
        };
        match direction {
            Direction::Forward => edit.changes.iter().for_each(&mut apply),
            Direction::Backward => edit.changes.iter().rev().for_each(&mut apply),
        }
        for &id in intents.keys() {
            self.refresh_sidecar(id);
        }
        intents.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rating;

    fn edit() -> Edit {
        Edit {
            label: "Rate",
            changes: vec![FieldChange {
                sidecar: SidecarId(0),
                field: MetadataField::Rating,
                before: FieldValue::Rating(Rating::ZERO),
                after: FieldValue::Rating(Rating::try_from(1).unwrap()),
            }],
        }
    }

    #[test]
    fn bounds_undo_and_clears_redo() {
        let mut history = History::default();
        for _ in 0..CAPACITY + 1 {
            history.push(edit());
        }
        for _ in 0..CAPACITY {
            assert!(history.undo().is_some());
        }
        assert!(history.undo().is_none());
        assert!(history.redo().is_some());
        assert!(history.can_redo());
        history.push(edit());
        assert!(!history.can_redo());
    }
}
