//! One art resolver for both MPRIS publishers (owner-publishes-remote-mpris
//! design D8).
//!
//! An [`ArtResolver`] answers the `art` closure of a publisher from the active
//! `QueueItem` that publisher shows. It reads what is already cached, in the
//! order the queue card writes it, and spends at most one fetch per item: the
//! fetch runs on a worker thread, so the publisher's 500 ms poll never waits
//! for a server, and until it ends — and when it fails — the answer is `None`.
//!
//! A fetch goes to the local user's own Service setups. The followed device is
//! never asked for art.
//!
//! Everything that reads a cache directory or reaches a server is injected
//! through [`ArtSources`], so the tests here touch no cache, open no socket,
//! and sleep nowhere.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use mbv_queue::{QueueItem, QueueItemContentId};

/// The path of the image-cache entry stored under a cache key, or `None` when
/// nothing is cached under it yet.
pub type CachePath = Box<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
/// The path of the stage-artwork entry `PlayerArtworkHandle` reads and writes
/// for an item.
pub type ItemPath = Box<dyn Fn(&QueueItem) -> Option<PathBuf> + Send + Sync>;
/// One stage-artwork fetch for an item: it caches what it gets under the key
/// `ItemPath` reads.
pub type FetchArt = Box<dyn Fn(&QueueItem) + Send + Sync>;

/// Where a resolver reads cached art, and where its one fetch goes.
pub struct ArtSources {
    /// The path of the image-cache entry stored under a cache key, or `None`
    /// when nothing is cached under it yet.
    pub cache_path: CachePath,
    /// The path of the stage-artwork entry `PlayerArtworkHandle` reads and
    /// writes for an item (`cached_path_for_item`).
    pub item_path: ItemPath,
    /// Fetches an item's stage artwork, caching it under the key `item_path`
    /// reads. Its outcome is read back through the two lookups above, so a
    /// failed fetch leaves `None`.
    pub fetch: FetchArt,
}

impl std::fmt::Debug for ArtSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Injected callbacks have no Debug form; presence is structural.
        f.debug_struct("ArtSources")
            .field("cache_path", &"<callback>")
            .field("item_path", &"<callback>")
            .field("fetch", &"<callback>")
            .finish()
    }
}

/// Runs one fetch job: a worker thread in the Owner, inline in tests.
pub type RunFetch = Box<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

/// What one item's art has answered so far.
#[derive(Debug, Default)]
struct Answer {
    /// The item this answer belongs to. A different item clears the answer
    /// before anything is read, so old art never shows for a new item.
    item: Option<QueueItemContentId>,
    state: State,
}

#[derive(Debug, Default)]
enum State {
    /// Neither a cache read nor a fetch has run for this item yet.
    #[default]
    Unasked,
    /// The one fetch is running. Nothing answers until it ends, and a failed
    /// fetch is never retried for this item.
    Fetching,
    /// The cache reads and the one fetch have run: the answer, or `None`. A
    /// missing answer is read from the cache again on each ask, so art cached
    /// later in the same track still shows.
    Done(Option<PathBuf>),
}

/// Answers one publisher's `art` closure from the item that publisher shows.
pub struct ArtResolver {
    sources: Arc<ArtSources>,
    run_fetch: RunFetch,
    answer: Arc<Mutex<Answer>>,
}

impl std::fmt::Debug for ArtResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArtResolver")
            .field("sources", &self.sources)
            .field("run_fetch", &"<callback>")
            .field("answer", &self.answer.lock().ok())
            .finish()
    }
}

impl ArtResolver {
    #[must_use]
    pub fn new(sources: ArtSources, run_fetch: RunFetch) -> Self {
        Self {
            sources: Arc::new(sources),
            run_fetch,
            answer: Arc::new(Mutex::new(Answer::default())),
        }
    }

    /// The art path for `item`, starting its one fetch when nothing cached
    /// answers.
    #[must_use]
    pub fn resolve(&self, item: &QueueItem) -> Option<PathBuf> {
        let id = item.content_id();
        let mut answer = self.answer.lock().ok()?;
        if answer.item.as_ref() != Some(&id) {
            *answer = Answer {
                item: Some(id.clone()),
                state: State::Unasked,
            };
        }
        match &answer.state {
            State::Done(Some(path)) => return Some(path.clone()),
            // The one fetch is spent, but a window can cache this track's art
            // after the fetch ran: read the cache again instead of fetching
            // again, so art that arrives later in the same track still shows.
            State::Done(None) => {
                let path = cached(&self.sources, item);
                answer.state = State::Done(path.clone());
                return path;
            }
            State::Fetching => return None,
            State::Unasked => {}
        }
        if let Some(path) = cached(&self.sources, item) {
            answer.state = State::Done(Some(path.clone()));
            return Some(path);
        }
        answer.state = State::Fetching;
        drop(answer);

        let sources = Arc::clone(&self.sources);
        let shared = Arc::clone(&self.answer);
        let item = item.clone();
        (self.run_fetch)(Box::new(move || {
            (sources.fetch)(&item);
            let path = cached(&sources, &item);
            if let Ok(mut answer) = shared.lock() {
                // A newer item owns the answer now: this fetch's result is
                // stale and must not overwrite it.
                if answer.item.as_ref() == Some(&id) {
                    answer.state = State::Done(path);
                }
            }
        }));
        None
    }
}

/// The on-disk image-cache key for a local Filesystem track's MPRIS art.
///
/// Scoped to the track's library root and relative path; only ever read or
/// written when `item.origin` matches this machine (`filesystem-playback`
/// spec).
#[must_use]
pub(crate) fn filesystem_stage_cache_key(item: &mbv_queue::FilesystemQueueItem) -> String {
    format!("stage:fs:{}:{}", item.library, item.path)
}

/// The cache reads of one item, in D8's order: an Emby item's card key, then
/// its landscape key, a local Filesystem track's stage cache entry, else the
/// stage entry `PlayerArtworkHandle` reads and writes.
fn cached(sources: &ArtSources, item: &QueueItem) -> Option<PathBuf> {
    if let QueueItem::Emby(emby) = item {
        // The keys the queue card projection writes under, so this lookup can
        // never drift from what the card actually cached (issue #833). A
        // Movie's card writes the landscape key, so the card miss falls back
        // to it before spending a fetch.
        let card = (sources.cache_path)(&mbv_images::emby_card_cache_key(&emby.id, &emby.album_id));
        let landscape =
            || (sources.cache_path)(&mbv_images::emby_queue_landscape_cache_key(&emby.id));
        if let Some(path) = card.or_else(landscape) {
            return Some(path);
        }
    }
    if let QueueItem::Filesystem(track) = item {
        if track.origin != mbv_filesystem::this_machine_str() {
            return None;
        }
        return (sources.cache_path)(&filesystem_stage_cache_key(track));
    }
    (sources.item_path)(item)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use mbv_queue::{QueueItem, QueueItemContentId};

    use super::{ArtResolver, ArtSources};

    /// A resolver that runs its one fetch inline: no worker thread and no
    /// sleep, so each test observes the fetch's end.
    fn inline(sources: ArtSources) -> ArtResolver {
        ArtResolver::new(sources, Box::new(|job| job()))
    }

    /// An Emby queue item carrying `id`.
    fn emby_item(id: &str) -> QueueItem {
        let mut item = mbv_emby_model::test_support::make_item(id, "Movie");
        item.id = id.to_string();
        QueueItem::Emby(Box::new(item))
    }

    #[test]
    fn a_new_item_never_answers_the_previous_items_art() {
        let resolver = inline(ArtSources {
            cache_path: Box::new(|_| None),
            // Only item "a" has a cached stage entry.
            item_path: Box::new(|item| match item.content_id() {
                QueueItemContentId::Emby(id) if id == "a" => Some("/cache/a".into()),
                _ => None,
            }),
            fetch: Box::new(|_| {}),
        });

        let a = emby_item("a");
        let b = emby_item("b");
        assert_eq!(resolver.resolve(&a).as_deref(), Some(Path::new("/cache/a")));
        assert_eq!(resolver.resolve(&b), None);
    }

    #[test]
    fn a_failed_fetch_is_not_repeated_for_the_same_item() {
        let fetches = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&fetches);
        let resolver = inline(ArtSources {
            cache_path: Box::new(|_| None),
            item_path: Box::new(|_| None),
            fetch: Box::new(move |_| {
                counted.fetch_add(1, Ordering::Relaxed);
            }),
        });

        let item = emby_item("a");
        assert_eq!(resolver.resolve(&item), None);
        assert_eq!(resolver.resolve(&item), None);
        assert_eq!(fetches.load(Ordering::Relaxed), 1);
    }

    /// Contract: design D8 — the one fetch per item is spent, but a window
    /// that caches this track's art afterwards still shows it. A `None` answer
    /// reads the cache again, and never fetches again.
    #[test]
    fn art_cached_after_the_fetch_shows_without_another_fetch() {
        let fetches = Arc::new(AtomicUsize::new(0));
        let cached_later = Arc::new(AtomicBool::new(false));
        let counted = Arc::clone(&fetches);
        let flag = Arc::clone(&cached_later);
        let resolver = inline(ArtSources {
            cache_path: Box::new(move |_| {
                flag.load(Ordering::Relaxed)
                    .then(|| PathBuf::from("/cache/later"))
            }),
            item_path: Box::new(|_| None),
            fetch: Box::new(move |_| {
                counted.fetch_add(1, Ordering::Relaxed);
            }),
        });

        let item = emby_item("a");
        assert_eq!(resolver.resolve(&item), None);
        // The window caches the art after the fetch has already ended.
        cached_later.store(true, Ordering::Relaxed);
        assert_eq!(
            resolver.resolve(&item).as_deref(),
            Some(Path::new("/cache/later"))
        );
        assert_eq!(fetches.load(Ordering::Relaxed), 1);
    }

    // Regression guard, moved from `mbv-desktop`'s MPRIS tests: a Movie's
    // queue card writes its art under the landscape key (`{id}:QB`), so the
    // resolver must fall back to that key after the card key misses instead of
    // answering `None`.
    #[test]
    fn movie_art_cached_only_under_landscape_key_resolves() {
        let resolver = inline(ArtSources {
            cache_path: Box::new(|key| {
                (key == "movie:QB").then(|| PathBuf::from("/cache/movie-qb"))
            }),
            item_path: Box::new(|_| None),
            fetch: Box::new(|_| {}),
        });

        let movie = emby_item("movie");
        assert_eq!(
            resolver.resolve(&movie).as_deref(),
            Some(Path::new("/cache/movie-qb"))
        );
    }

    fn filesystem_item(origin: &str) -> QueueItem {
        QueueItem::Filesystem(Box::new(mbv_queue::FilesystemQueueItem {
            origin: origin.to_owned(),
            library: "/music".to_owned(),
            path: "Artist/Album/01.flac".to_owned(),
            title: "Track One".to_owned(),
            artist: "Artist".to_owned(),
            album: "Album".to_owned(),
            duration_secs: Some(200),
            extension: "flac".to_owned(),
            share: Some(mbv_queue::FilesystemShare {
                url: "http://192.168.1.10:4242/fs/token".to_owned(),
            }),
        }))
    }

    /// Regression: a Filesystem track from this machine resolves MPRIS art
    /// under its stage cache key, while a track from another machine resolves
    /// to `None` even if a local cache entry exists.
    #[test]
    fn filesystem_mpris_art_resolves_for_this_machine_only() {
        let expected_key = "stage:fs:/music:Artist/Album/01.flac";
        let resolver = inline(ArtSources {
            cache_path: Box::new(move |key| {
                (key == expected_key).then(|| PathBuf::from("/cache/fs-cover"))
            }),
            item_path: Box::new(|_| None),
            fetch: Box::new(|_| {}),
        });

        let local = filesystem_item(mbv_filesystem::this_machine_str());
        assert_eq!(
            resolver.resolve(&local).as_deref(),
            Some(Path::new("/cache/fs-cover"))
        );

        let foreign = filesystem_item("other-machine");
        assert_eq!(resolver.resolve(&foreign), None);
    }
}
