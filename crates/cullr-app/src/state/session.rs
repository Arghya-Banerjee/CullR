//! Catalog, visible order, selection and edit history for the desktop session.

use std::path::{Path, PathBuf};

use cullr_core::{
    Catalog, Config, Edit, Filter, History, ImageId, Rating, RatingOp, Selection, SessionId,
    SortDirection, ViewMode, ViewQuery, build_view,
};
use cullr_engine::ScannedEntry;

pub(crate) struct Session {
    pub(crate) id: Option<SessionId>,
    pub(crate) root: Option<PathBuf>,
    pub(crate) catalog: Catalog,
    pub(crate) query: ViewQuery,
    pub(crate) view: Vec<ImageId>,
    pub(crate) selection: Selection,
    pub(crate) history: History,
    pub(crate) total: usize,
    pub(crate) loaded_metadata: usize,
    pub(crate) indexing: bool,
    pub(crate) rating_counts: [usize; 6],
    counts_dirty: bool,
    changed: bool,
}

impl Session {
    pub(crate) fn new(config: &Config) -> Self {
        let rating = match config.view.filter_rating_op.as_str() {
            "at_least" => Some(RatingOp::AtLeast),
            "exactly" => Some(RatingOp::Exactly),
            "at_most" => Some(RatingOp::AtMost),
            _ => None,
        }
        .zip(Rating::try_from(config.view.filter_rating).ok());
        Self {
            id: None,
            root: None,
            catalog: Catalog::default(),
            query: ViewQuery {
                filter: Filter {
                    flags: config.view.filter_flags.iter().copied().collect(),
                    rating,
                    labels: config.view.filter_labels.iter().copied().collect(),
                    formats: config.view.filter_formats.iter().copied().collect(),
                },
                search: String::new(),
                sort: config.view.sort_key,
                direction: if config.view.sort_descending {
                    SortDirection::Descending
                } else {
                    SortDirection::Ascending
                },
                grouped: config.files.group_raw_jpeg,
            },
            view: Vec::new(),
            selection: Selection::default(),
            history: History::default(),
            total: 0,
            loaded_metadata: 0,
            indexing: false,
            rating_counts: [0; 6],
            counts_dirty: false,
            changed: false,
        }
    }

    pub(crate) fn begin(&mut self, id: SessionId, root: PathBuf) {
        self.id = Some(id);
        self.root = Some(root);
        self.catalog = Catalog::default();
        self.selection = Selection::default();
        self.history = History::default();
        self.view.clear();
        self.total = 0;
        self.loaded_metadata = 0;
        self.indexing = true;
        self.mark_dirty();
    }

    pub(crate) fn add(&mut self, entries: Vec<ScannedEntry>) {
        for entry in entries {
            if self.catalog.insert(entry.file) != Some(entry.id) {
                tracing::warn!(id = entry.id.0, "app and engine image slots diverged");
            }
        }
        self.total = self.catalog.view_items(false).count();
        self.mark_dirty();
    }

    pub(crate) fn rebuild(&mut self) {
        if std::mem::take(&mut self.counts_dirty) {
            self.rating_counts.fill(0);
            for id in self.catalog.view_items(self.query.grouped) {
                if let Some(meta) = self.catalog.metadata(id) {
                    self.rating_counts[usize::from(meta.rating.stars())] += 1;
                }
            }
        }
        if !std::mem::take(&mut self.changed) {
            return;
        }
        self.view = build_view(&self.catalog, &self.query);
        self.selection.retain(&self.view);
        if self.selection.active().is_none()
            && let Some(&id) = self.view.first()
        {
            self.selection.click(id);
        }
    }

    pub(crate) fn mark_dirty(&mut self) {
        self.changed = true;
        self.mark_rating_counts_dirty();
    }

    pub(crate) fn mark_rating_counts_dirty(&mut self) {
        self.counts_dirty = true;
    }

    pub(crate) fn focus_path(&mut self, path: &Path) -> bool {
        if let Some(entry) = self
            .catalog
            .by_path(path)
            .filter(|entry| self.view.contains(&entry.id))
        {
            self.selection.click(entry.id);
            return true;
        }
        false
    }

    pub(crate) fn targets(&self, mode: ViewMode) -> Vec<ImageId> {
        self.selection.targets(mode)
    }

    pub(crate) fn should_rebuild_edit(&self, edit: &Edit) -> bool {
        use cullr_core::{MetadataField, SortKey};

        edit.changes.iter().any(|change| match change.field {
            MetadataField::Rating => {
                self.query.filter.rating.is_some() || self.query.sort == SortKey::Rating
            }
            MetadataField::Pick => !self.query.filter.flags.is_empty(),
            MetadataField::Label => !self.query.filter.labels.is_empty(),
            MetadataField::Title | MetadataField::Caption | MetadataField::Keywords => {
                !self.query.search.is_empty()
            }
            MetadataField::Creator | MetadataField::Copyright => false,
        })
    }

    pub(crate) fn persist_view(&self, config: &mut Config) {
        config.view.sort_key = self.query.sort;
        config.view.sort_descending = self.query.direction == SortDirection::Descending;
        config.view.filter_flags = self.query.filter.flags.iter().copied().collect();
        config
            .view
            .filter_flags
            .sort_unstable_by_key(|&flag| flag as u8);
        config.view.filter_labels = self.query.filter.labels.iter().copied().collect();
        config
            .view
            .filter_labels
            .sort_unstable_by_key(|&color| color as u8);
        config.view.filter_formats = self.query.filter.formats.iter().copied().collect();
        config
            .view
            .filter_formats
            .sort_unstable_by_key(|&format| format as u8);
        if let Some((operator, rating)) = self.query.filter.rating {
            config.view.filter_rating = rating.stars();
            config.view.filter_rating_op = match operator {
                RatingOp::AtLeast => "at_least",
                RatingOp::Exactly => "exactly",
                RatingOp::AtMost => "at_most",
            }
            .to_owned();
        } else {
            config.view.filter_rating_op.clear();
            config.view.filter_rating = 0;
        }
    }
}
