//! Bounded byte-budget image source LRU cache, sharded reactivity signals, and image requests.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;
use std::sync::atomic::Ordering;

use crate::SyncMutex as Mutex;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use super::{
    CHAPTER_GATE, HOOK_STALE_CANCELS, READER_PREFETCH_PAUSED, READER_VISIBLE_PATHS, root_owner,
    spawn_root,
};

#[derive(Default, Clone)]
pub(in crate::store) struct ImageShardsState(pub(in crate::store) Vec<Signal<u64>>);

impl PartialEq for ImageShardsState {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
    }
}

#[derive(Default, Clone, PartialEq)]
pub(in crate::store) struct FailedImagesVersionState(pub(in crate::store) u64);

pub(in crate::store) const IMAGE_SHARDS: usize = 64;
pub(in crate::store) const IMAGE_LRU_MAX_ENTRIES: usize = 256;
pub(in crate::store) const IMAGE_LRU_MAX_BYTES: usize = 64 * 1024 * 1024;
pub(in crate::store) const IMAGE_TRIM_MAX_NON_VISIBLE: usize = 16;

pub(in crate::store) struct BoundedSrcCache {
    entries: HashMap<String, (ImageSrc, usize, u64)>,
    order: BTreeMap<u64, String>,
    total_bytes: usize,
    next_seq: u64,
    max_entries: usize,
    max_bytes: usize,
}

impl BoundedSrcCache {
    pub(in crate::store) fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: BTreeMap::new(),
            total_bytes: 0,
            next_seq: 1,
            max_entries: max_entries.max(1),
            max_bytes: max_bytes.max(1),
        }
    }

    pub(in crate::store) fn get(&mut self, key: &str) -> Option<ImageSrc> {
        let (src, _cost, old_seq) = self.entries.get(key)?.clone();
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1).max(1);
        self.order.remove(&old_seq);
        self.order.insert(seq, key.to_owned());
        if let Some(entry) = self.entries.get_mut(key) {
            entry.2 = seq;
        }
        Some(src)
    }

    pub(in crate::store) fn peek(&self, key: &str) -> Option<ImageSrc> {
        self.entries.get(key).map(|(src, _, _)| src.clone())
    }

    pub(in crate::store) fn insert(&mut self, key: String, src: ImageSrc, cost_bytes: usize) {
        let cost = cost_bytes.max(1);
        if let Some((_, old_cost, old_seq)) = self.entries.remove(&key) {
            self.order.remove(&old_seq);
            self.total_bytes = self.total_bytes.saturating_sub(old_cost);
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1).max(1);
        self.total_bytes = self.total_bytes.saturating_add(cost);
        self.order.insert(seq, key.clone());
        self.entries.insert(key, (src, cost, seq));
        while self.entries.len() > self.max_entries
            || (self.total_bytes > self.max_bytes && self.entries.len() > 1)
        {
            let Some((&oldest_seq, _)) = self.order.first_key_value() else {
                break;
            };
            if let Some(evicted_key) = self.order.remove(&oldest_seq)
                && let Some((_, evicted_cost, _)) = self.entries.remove(&evicted_key)
            {
                self.total_bytes = self.total_bytes.saturating_sub(evicted_cost);
            }
        }
    }

    pub(in crate::store) fn trim_for_background(
        &mut self,
        keep_visible: &HashSet<String>,
        max_bytes: usize,
        max_non_visible: usize,
    ) -> usize {
        let mut kept_non_visible = 0usize;
        let mut kept_bytes = 0usize;
        let mut to_remove: Vec<String> = Vec::new();
        for key in self.order.values().rev() {
            let Some((_, cost, _)) = self.entries.get(key) else {
                continue;
            };
            if keep_visible.contains(key) {
                kept_bytes = kept_bytes.saturating_add(*cost);
            } else if kept_non_visible < max_non_visible
                && kept_bytes.saturating_add(*cost) <= max_bytes
            {
                kept_non_visible += 1;
                kept_bytes = kept_bytes.saturating_add(*cost);
            } else {
                to_remove.push(key.clone());
            }
        }
        let removed = to_remove.len();
        for key in to_remove {
            if let Some((_, cost, seq)) = self.entries.remove(&key) {
                self.order.remove(&seq);
                self.total_bytes = self.total_bytes.saturating_sub(cost);
            }
        }
        removed
    }

    pub(in crate::store) fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.total_bytes = 0;
        self.next_seq = 1;
    }

    #[cfg(test)]
    pub(in crate::store) fn stats(&self) -> (usize, usize) {
        (self.entries.len(), self.total_bytes)
    }
}

pub(in crate::store) fn image_shard_index(path: &str) -> usize {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in path.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    (hash as usize) % IMAGE_SHARDS
}

pub(in crate::store) static IMAGE_LRU: LazyLock<Mutex<BoundedSrcCache>> = LazyLock::new(|| {
    Mutex::new(BoundedSrcCache::new(
        IMAGE_LRU_MAX_ENTRIES,
        IMAGE_LRU_MAX_BYTES,
    ))
});
pub(in crate::store) static IN_FLIGHT_IMAGES: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
pub(in crate::store) static FAILED_IMAGES: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

struct InFlightGuard(String);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        IN_FLIGHT_IMAGES.lock().remove(&self.0);
    }
}

fn image_shards_sig() -> Signal<ImageShardsState> {
    global::<ImageShardsState>()
}

fn ensure_image_shards() -> Vec<Signal<u64>> {
    let sig = image_shards_sig();
    let existing = sig.with_untracked(|s| s.0.clone());
    if existing.len() == IMAGE_SHARDS {
        return existing;
    }
    let created: Vec<Signal<u64>> =
        root_owner().run(|| (0..IMAGE_SHARDS).map(|_| signal(0u64)).collect());
    sig.set(ImageShardsState(created.clone()));
    created
}

fn bump_image_shard(path: &str) {
    let shards = ensure_image_shards();
    if let Some(s) = shards.get(image_shard_index(path)) {
        s.update(|v| *v = v.wrapping_add(1));
    }
}

fn failed_images_ver_sig() -> Signal<FailedImagesVersionState> {
    global::<FailedImagesVersionState>()
}

/// Marks `path` as failed to decode/load so shared-element transitions fall back cleanly to `N`.
pub fn mark_image_failed(path: &str) {
    if path.trim().is_empty() {
        return;
    }
    let inserted = FAILED_IMAGES.lock().insert(path.to_owned());
    if inserted {
        failed_images_ver_sig().update(|v| v.0 = v.0.wrapping_add(1));
    }
}

/// Clears a previous load failure marker for `path`.
pub fn clear_image_failed(path: &str) {
    if path.trim().is_empty() {
        return;
    }
    let removed = FAILED_IMAGES.lock().remove(path);
    if removed {
        failed_images_ver_sig().update(|v| v.0 = v.0.wrapping_add(1));
    }
}

/// Reactively returns `true` when `path` failed to load.
pub fn is_image_failed(path: &str) -> bool {
    let _ = failed_images_ver_sig().get();
    FAILED_IMAGES.lock().contains(path)
}

/// Tracked lookup for any resolved cover, thumbnail, or reader page [`ImageSrc`].
/// Subscribes only to the path's shard signal (1/64th fan-out instead of global map churn).
pub fn image_src_for(path: &str) -> Option<ImageSrc> {
    let shards = ensure_image_shards();
    if let Some(s) = shards.get(image_shard_index(path)) {
        let _ = s.get();
    }
    IMAGE_LRU.lock().get(path)
}

/// Untracked check for whether `path` is currently cached (does not bump LRU recency).
pub fn has_cached_image(path: &str) -> bool {
    IMAGE_LRU.lock().peek(path).is_some()
}

/// Requests asynchronous resolution of `path` into [`image_src_for`] if not already cached or in flight.
pub fn request_image(path: &str) {
    request_image_internal(path, None);
}

/// Requests asynchronous resolution of a reader page/illustration image gated by [`CHAPTER_GATE`].
pub fn request_reader_image(path: &str) {
    let is_visible = READER_VISIBLE_PATHS.lock().contains(path);
    if READER_PREFETCH_PAUSED.load(Ordering::Acquire) && !is_visible {
        return;
    }
    let token = CHAPTER_GATE.current();
    request_image_internal(path, Some(token));
}

fn request_image_internal(path: &str, chapter_token: Option<u64>) {
    if path.trim().is_empty() {
        return;
    }
    if IMAGE_LRU.lock().peek(path).is_some() {
        return;
    }
    if let Some(tok) = chapter_token
        && !CHAPTER_GATE.is_current(tok)
    {
        HOOK_STALE_CANCELS.fetch_add(1, Ordering::Relaxed);
        return;
    }
    {
        let mut inflight = IN_FLIGHT_IMAGES.lock();
        if !inflight.insert(path.to_owned()) {
            return;
        }
    }
    let key = path.to_owned();
    spawn_root(async move {
        let _guard = InFlightGuard(key.clone());
        if let Some(tok) = chapter_token
            && !CHAPTER_GATE.is_current(tok)
        {
            HOOK_STALE_CANCELS.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let key_bg = key.clone();
        let res = blocking(move || {
            if let Some(tok) = chapter_token
                && !CHAPTER_GATE.is_current(tok)
            {
                return Err("cancelled by chapter gate".to_owned());
            }
            crate::image_loader::load_image_src_with_size(&key_bg)
        })
        .await;
        if let Some(tok) = chapter_token
            && !CHAPTER_GATE.is_current(tok)
        {
            HOOK_STALE_CANCELS.fetch_add(1, Ordering::Relaxed);
            return;
        }
        match res {
            Ok(Ok((src, cost_bytes))) => {
                clear_image_failed(&key);
                IMAGE_LRU.lock().insert(key.clone(), src, cost_bytes);
                bump_image_shard(&key);
            }
            Ok(Err(_)) if chapter_token.is_none() => {
                mark_image_failed(&key);
            }
            _ => {}
        }
    });
}
