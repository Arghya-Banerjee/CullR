//! Track folder requests and the selections associated with them.

use std::path::PathBuf;

#[derive(Clone)]
pub(super) struct Open {
    pub(super) folder: PathBuf,
    pub(super) select: Option<PathBuf>,
}

#[derive(Default)]
pub(super) struct Opening {
    outstanding: usize,
    latest: Option<Open>,
}

impl Opening {
    pub(super) fn new(startup: Option<PathBuf>) -> Self {
        let mut opening = Self::default();
        if let Some(folder) = startup {
            opening.request(Open {
                folder,
                select: None,
            });
        }
        opening
    }

    pub(super) fn request(&mut self, open: Open) {
        self.outstanding += 1;
        self.latest = Some(open);
    }

    pub(super) fn latest(&self) -> Option<&Open> {
        self.latest.as_ref()
    }

    pub(super) fn acknowledge(&mut self) -> Option<Open> {
        // The coordinator acknowledges opens in order, including opens of the same path.
        self.outstanding = self.outstanding.checked_sub(1)?;
        if self.outstanding == 0 {
            self.latest.take()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Open, Opening};

    #[test]
    fn scope_changes_reopen_the_pending_folder_and_accept_only_its_last_open() {
        let previous = PathBuf::from("previous");
        let next = PathBuf::from("next");
        let selected = next.join("selected.jpg");
        let mut opening = Opening::new(Some(previous));
        opening.request(Open {
            folder: next.clone(),
            select: Some(selected.clone()),
        });

        let reload = opening.latest().cloned().unwrap();
        assert_eq!(reload.folder, next);
        opening.request(reload);

        assert!(opening.acknowledge().is_none());
        assert!(opening.acknowledge().is_none());
        let accepted = opening.acknowledge().unwrap();
        assert_eq!(accepted.folder, next);
        assert_eq!(accepted.select, Some(selected));
        assert!(opening.latest().is_none());
    }
}
