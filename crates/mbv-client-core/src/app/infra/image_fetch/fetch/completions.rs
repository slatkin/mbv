//! The card-image fetch's drain and completion (`extract-client-core` design
//! D10): the one loop both Clients run — spawning queued requests inside the
//! in-flight limit, then folding each completion into the image cache. The
//! protocol encoding of a completed entry is the TUI Client shell's alone
//! (the TUI shell's `image_protocol`); this module queues the entry's
//! decoded source as a neutral record (`App::queue_protocol_encode`) and reaches
//! no shell type, so a Client with no terminal protocol keeps the same cache.

use super::super::super::super::App;
use super::super::{CardImageDrain, MAX_IMAGE_FETCHES};
use super::transport::{FetchedBytes, decode_fetched, fetch_image_bytes};
use mbv_images::{
    CachedImage, ImageDecode, ImageFetchOutcome, ImageFetchReq, ImageRendition, ImageSource,
    SourceImage,
};

/// The source-only outcome of `bytes`, or `None` when they hold no image or an
/// Emby row entry that overflows its rendition (design D6, D14). One header
/// parse settles the size, the MIME type, and the row bound, so a warm hit does
/// not read the same header twice.
fn source_outcome(
    bytes: Vec<u8>,
    source: &ImageSource,
    rendition: &ImageRendition,
) -> Option<ImageFetchOutcome> {
    let image = SourceImage::sniff(bytes)?;
    if matches!(source, ImageSource::Emby)
        && !super::emby::dims_fit_rendition(image.dimensions, rendition)
    {
        return None;
    }
    Some(ImageFetchOutcome::Image {
        img: None,
        source: image,
    })
}

impl App {
    /// Spawn queued image fetches until the in-flight limit is reached. Called
    /// whenever an in-flight fetch completes and frees a slot (see the card-image
    /// completions in `drain_card_image_completions`).
    pub(in crate::app) fn drain_image_fetches(&mut self) {
        while let Some(req) = self.images.take_pending_fetch(MAX_IMAGE_FETCHES) {
            self.spawn_image_fetch(req);
        }
    }

    /// Drain card-image completions into the image cache (design D10): the
    /// decoded source lands in the cache under its key, and — for a Client that
    /// paints terminal protocols — the entry awaits the shell's encoding
    /// (`Model`'s protocol store, design D2 rule 3 of
    /// `split-tui-gui-clients`). An interrupted fetch stays open to its retry,
    /// and a resolved artist-artwork request emits its typed event into the lib
    /// channel. The one loop both Clients run; the result reports whether a
    /// Series-family key completed, which only the TUI Client answers by
    /// re-pushing its TV workspace content (`Model::drain_card_image_completions`).
    pub fn drain_card_image_completions(&mut self) -> CardImageDrain {
        let mut drained = CardImageDrain::default();
        while let Some((cache_key, outcome)) = self.inbox.next_card_image() {
            drained.drained = true;
            // The infix is the only Series-family marker, so both live chains
            // (Wide's Thumb-first, narrow's `Primary`) gate without a suffix
            // list that can drift from the key the painter builds.
            drained.series_key_changed |=
                cache_key.contains(mbv_images::SERIES_IMAGE_CACHE_KEY_INFIX);
            let interrupted = matches!(outcome, ImageFetchOutcome::Interrupted);
            let (img_opt, source) = match outcome {
                ImageFetchOutcome::Image { img, source } => (img, Some(source)),
                ImageFetchOutcome::Empty | ImageFetchOutcome::Interrupted => (None, None),
            };
            // The entry stores before its encoding: the shell registers an
            // encoding only for a key the cache holds an entry for.
            let entry = CachedImage {
                img: img_opt,
                source,
                cover_box: None,
                applied_logo_key: None,
            };
            if interrupted {
                self.images.fetch_interrupted(cache_key);
            } else {
                // The shell encodes a key once its entry is in place; only the
                // key travels, so this tick clones no bitmap.
                let has_art = entry.has_art();
                self.images.complete_fetch(cache_key.clone(), entry);
                if has_art {
                    self.queue_protocol_encode(&cache_key);
                }
            }
        }
        drained
    }

    /// Complete one reserved fetch from the image disk cache at once, with no
    /// thread. Only a source-only Client does this: its decode reads the header
    /// alone, so the hit costs microseconds. Oversized Emby row entries fall
    /// through to the worker thread, which shrinks and rewrites them off the
    /// core thread. The outcome still travels the completion channel, so one
    /// drain folds every hit into one pass.
    fn complete_from_disk_cache(&self, req: &ImageFetchReq) -> bool {
        if self.image_decode != ImageDecode::SourceOnly {
            return false;
        }
        let Some(bytes) = mbv_config::read_image_disk_cache(&req.cache_key) else {
            return false;
        };
        let Some(outcome) = source_outcome(bytes, &req.source, &req.rendition) else {
            return false;
        };
        self.send_card_image_completion(req.cache_key.clone(), outcome);
        true
    }

    /// Start the in-view row fetches whose bytes the disk cache already holds,
    /// whatever the navigation clock says: the idle gate protects the network
    /// from a scroll's fetch storm, and a local read costs none of that. Any
    /// request without a fitting hit is left to the idle pass.
    pub fn fetch_warm_row_images(&mut self, requests: Vec<ImageFetchReq>) {
        if self.image_decode != ImageDecode::SourceOnly {
            return;
        }
        let mut completed = false;
        for req in requests {
            if self.images.is_loading(&req.cache_key)
                || self.images.is_cached(&req.cache_key)
                || self.images.is_fetch_retry_waiting(&req.cache_key)
            {
                continue;
            }
            let Some(bytes) = mbv_config::read_image_disk_cache(&req.cache_key) else {
                continue;
            };
            let Some(outcome) = source_outcome(bytes, &req.source, &req.rendition) else {
                continue;
            };
            if self.images.begin_local_fetch(&req.cache_key) {
                let _ = self
                    .inbox
                    .card_image_sender()
                    .send((req.cache_key, outcome));
                completed = true;
            }
        }
        if completed {
            self.client_waker().wake();
        }
    }

    /// Send one card-image completion and wake the Client (design D7): a
    /// completion that waited out the idle cadence delayed both its own cache
    /// entry and the slot it frees for the next fetch.
    fn send_card_image_completion(&self, cache_key: String, outcome: ImageFetchOutcome) {
        let _ = self.inbox.card_image_sender().send((cache_key, outcome));
        self.client_waker().wake();
    }

    pub(super) fn spawn_image_fetch(&mut self, req: ImageFetchReq) {
        self.images.start_fetch();
        if self.complete_from_disk_cache(&req) {
            return;
        }
        let (server_url, token) = if matches!(req.source, ImageSource::Emby) {
            let Some(client) = self.emby_client() else {
                // The fetch could not start (no client yet). The drain balances
                // the in-flight count when it handles this completion.
                let _ = self
                    .inbox
                    .card_image_sender()
                    .send((req.cache_key, ImageFetchOutcome::Interrupted));
                return;
            };
            let c = client.lock().unwrap();
            (c.config.server_url.clone(), c.token.clone())
        } else {
            (String::new(), String::new())
        };
        // A `Subsonic` cover reuses the runtime's committed client, so the
        // fetch shares the agent, its TLS connector, and its connection pool
        // with every other Subsonic request instead of building its own. The
        // clone is taken here, on the core thread, and lives only as long as
        // this one fetch; without a committed client the fetch builds one from
        // the credential its request carries.
        let subsonic_client = if matches!(req.source, ImageSource::Subsonic { .. }) {
            self.subsonic_runtime.gate.committed.clone()
        } else {
            None
        };
        // An OPDS cover is an authenticated GET on the catalog the runtime is
        // already connected to, so the fetch rides that committed client's
        // agent and connection pool (design D4). Cloned here, on the core
        // thread, and alive only for this one fetch.
        let opds_client = if matches!(req.source, ImageSource::Opds) {
            self.opds_runtime.gate.committed.clone()
        } else {
            None
        };
        let tx = self.inbox.card_image_sender();
        let waker = self.client_waker();
        let decode = self.image_decode;
        std::thread::spawn(move || {
            // catch_unwind so a panic during fetch/decode still reports a result,
            // freeing the in-flight slot and the loading reservation (H9). Exactly
            // one message is sent per spawn, so the receiver can balance the count.
            let cache_key = req.cache_key.clone();
            let cache_key_outer = cache_key.clone();
            let tx_outer = tx.clone();
            let waker_outer = waker.clone();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // Decode off the UI thread; the main loop only builds the protocol.
                let outcome =
                    match fetch_image_bytes(req, &server_url, &token, subsonic_client, opds_client)
                    {
                        FetchedBytes::Bytes(bytes) => decode_fetched(bytes, decode),
                        FetchedBytes::Missing => ImageFetchOutcome::Empty,
                        FetchedBytes::Interrupted => ImageFetchOutcome::Interrupted,
                    };
                let _ = tx.send((cache_key, outcome));
                waker.wake();
            }));
            if result.is_err() {
                let _ = tx_outer.send((cache_key_outer, ImageFetchOutcome::Empty));
                waker_outer.wake();
            }
        });
    }
}
