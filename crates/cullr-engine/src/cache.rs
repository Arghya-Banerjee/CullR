//! Byte-weighted decoded product cache.

use std::sync::Arc;

use cullr_core::{ImageId, Product, SessionId};
use cullr_decode::{DecodedImage, Histogram};
use lru::LruCache;

use crate::Stats;

pub(crate) type Key = (SessionId, ImageId, Product);

#[derive(Clone)]
pub(crate) struct Pixels {
    pub(crate) image: Arc<DecodedImage>,
    pub(crate) histogram: Option<Arc<Histogram>>,
}

pub(crate) struct Cache {
    lru: LruCache<Key, Pixels>,
    budget: u64,
    stats: Stats,
}

impl Cache {
    pub(crate) fn new(budget: u64) -> Self {
        Self {
            lru: LruCache::unbounded(),
            budget,
            stats: Stats::default(),
        }
    }

    pub(crate) fn get(&mut self, key: Key) -> Option<Pixels> {
        let pixels = self.lru.get(&key).cloned();
        if pixels.is_some() {
            self.stats.hits += 1;
        } else {
            self.stats.misses += 1;
        }
        pixels
    }

    pub(crate) fn put(&mut self, key: Key, pixels: Pixels) {
        let bytes = pixels.image.byte_len() as u64;
        if bytes > self.budget {
            return;
        }
        self.stats.bytes += bytes;
        if let Some(old) = self.lru.put(key, pixels) {
            self.stats.bytes -= old.image.byte_len() as u64;
        }
        self.trim();
    }

    pub(crate) fn set_budget(&mut self, budget: u64) {
        self.budget = budget;
        self.trim();
    }

    pub(crate) fn purge(&mut self, session: SessionId, id: ImageId) {
        let keys: Vec<_> = self
            .lru
            .iter()
            .filter(|((s, image, _), _)| *s == session && *image == id)
            .map(|(&key, _)| key)
            .collect();
        for key in keys {
            if let Some(entry) = self.lru.pop(&key) {
                self.stats.bytes -= entry.image.byte_len() as u64;
            }
        }
    }

    pub(crate) fn clear(&mut self) {
        self.lru.clear();
        self.stats.bytes = 0;
    }

    pub(crate) fn stats(&self) -> Stats {
        self.stats
    }

    fn trim(&mut self) {
        while self.stats.bytes > self.budget {
            let Some((_, oldest)) = self.lru.pop_lru() else {
                break;
            };
            self.stats.bytes -= oldest.image.byte_len() as u64;
        }
    }
}
