//! Deduplicate interactive engine requests and resolve prefetch neighbors.

use cullr_core::{Config, ImageId, SessionId, ThumbBucket};
use cullr_engine::{Command, EngineHandle};

use crate::state::session::Session;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Navigation {
    session: SessionId,
    active: ImageId,
    neighbors: Vec<ImageId>,
    edge: u32,
    full: bool,
    candidate: Option<ImageId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Visibility {
    session: SessionId,
    visible: Vec<ImageId>,
    overscan: Vec<ImageId>,
    bucket: ThumbBucket,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SurveyRequest {
    pub(crate) photos: Vec<ImageId>,
    pub(crate) focused: Option<ImageId>,
    pub(crate) bucket: ThumbBucket,
}

#[derive(Default)]
pub(crate) struct Bridge {
    navigation: Option<Navigation>,
    visibility: Option<Visibility>,
    survey: Option<(SessionId, Option<SurveyRequest>)>,
}

impl Bridge {
    pub(crate) fn clear(&mut self) {
        self.navigation = None;
        self.visibility = None;
        self.survey = None;
    }

    pub(crate) fn navigate(
        &mut self,
        engine: &EngineHandle,
        session: &Session,
        config: &Config,
        edge: u32,
        full: bool,
        compare: Option<(ImageId, ImageId)>,
    ) {
        let active = compare
            .map(|(select, _)| select)
            .or_else(|| session.active(config.view.mode));
        let Some((session_id, active)) = session.id.zip(active) else {
            return;
        };
        let candidate = compare.map(|(_, candidate)| candidate);
        let index = session.view.iter().position(|&id| id == active);
        let navigation = Navigation {
            session: session_id,
            active,
            neighbors: index.map_or_else(Vec::new, |index| {
                neighbors(
                    &session.view,
                    index,
                    config.cache.prefetch_ahead,
                    config.cache.prefetch_behind,
                )
            }),
            edge: edge.max(256).div_ceil(256) * 256,
            full,
            candidate,
        };
        if self.navigation.as_ref() != Some(&navigation) {
            engine.send(Command::Navigate {
                session: session_id,
                active,
                neighbors: navigation.neighbors.clone(),
                display_long_edge: navigation.edge,
                want_full: full,
                compare_candidate: candidate,
            });
            self.navigation = Some(navigation);
        }
    }

    pub(crate) fn survey(
        &mut self,
        engine: &EngineHandle,
        session: SessionId,
        page: Option<SurveyRequest>,
    ) {
        let next = (session, page);
        if self.survey.as_ref() == Some(&next) {
            return;
        }
        let (photos, focused, bucket) = next
            .1
            .as_ref()
            .map_or((Vec::new(), None, None), |page| {
                (page.photos.clone(), page.focused, Some(page.bucket))
            });
        engine.send(Command::SurveyThumbs {
            session,
            photos,
            focused,
            bucket,
        });
        self.navigation = None;
        self.survey = Some(next);
    }

    pub(crate) fn thumbs(
        &mut self,
        engine: &EngineHandle,
        session: SessionId,
        mut visible: Vec<ImageId>,
        mut overscan: Vec<ImageId>,
        bucket: ThumbBucket,
    ) {
        visible.sort_unstable();
        visible.dedup();
        overscan.sort_unstable();
        overscan.dedup();
        overscan.retain(|id| visible.binary_search(id).is_err());
        let visibility = Visibility {
            session,
            visible,
            overscan,
            bucket,
        };
        if self.visibility.as_ref() != Some(&visibility) {
            engine.send(Command::VisibleThumbs {
                session,
                visible: visibility.visible.clone(),
                overscan: visibility.overscan.clone(),
                bucket,
            });
            self.visibility = Some(visibility);
        }
    }
}

fn neighbors(view: &[ImageId], index: usize, ahead: usize, behind: usize) -> Vec<ImageId> {
    let ahead = ahead.min(view.len().saturating_sub(index + 1));
    let behind = behind.min(index);
    let mut neighbors = Vec::with_capacity(ahead + behind);
    for offset in 1..=ahead.max(behind) {
        if offset <= ahead {
            neighbors.push(view[index + offset]);
        }
        if offset <= behind {
            neighbors.push(view[index - offset]);
        }
    }
    if ahead >= 3 && behind >= 2 {
        neighbors.swap(3, 4);
    }
    neighbors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interleaves_prefetch_with_immediate_neighbors_first() {
        let ids: Vec<_> = (0..8).map(ImageId).collect();
        assert_eq!(
            neighbors(&ids, 3, 3, 2),
            [ImageId(4), ImageId(2), ImageId(5), ImageId(6), ImageId(1)]
        );
        assert_eq!(
            neighbors(&ids, 0, 3, 2),
            [ImageId(1), ImageId(2), ImageId(3)]
        );
    }
}
