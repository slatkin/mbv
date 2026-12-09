//! Library-scoped daemon routing resolvers (#223).
//!
//! Extracted out of `app.rs` (which had grown very large) as a review
//! follow-up: these methods are the pure route-resolution layer -- they
//! decide *which* daemon (if any) a play/enqueue action should target, but
//! don't themselves perform the connect/swap (that's `apply_route_for_playback`
//! and `switch_to_library_route`, which stay in `app.rs` since they're
//! entangled with the same suspend/restore machinery the Sessions-panel
//! direct-remote path uses).

use crate::app::PlayOrigin;
use crate::app::{App, Duration, Instant, PanelFocus};
#[cfg(test)]
use mbv_emby_model::test_support::make_item;
use mbv_queue::ServiceKind;
#[cfg(test)]
use mbv_ui_model::tab_selection::TabSelection;

/// How long a `library_route_cache` entry (#223) stays trusted before a
/// repeat lookup re-resolves from scratch, so a mid-session library
/// reorganization on the Emby server self-heals without requiring an app
/// restart (post-grilling revision item 5; candidate 15-30 minutes,
/// chosen at the low end of that range as a session-lifetime TUI cache).
const LIBRARY_ROUTE_CACHE_TTL: Duration = Duration::from_mins(15);
/// Soft cap on `library_route_cache` size. The cache is otherwise
/// unbounded (one entry per distinct item id ever played/enqueued from a
/// cross-library aggregate view), which could grow without limit over a
/// very long session with a large, varied Continue Watching/Favorites
/// history. Reaching this cap triggers an expired-entry prune (see
/// `route_for_item_via_ancestors`) rather than a hard eviction, so it's a
/// backstop against unbounded growth, not a working-set limit under
/// normal use.
const LIBRARY_ROUTE_CACHE_PRUNE_THRESHOLD: usize = 2000;

/// Parses a configured library-route endpoint, logging the malformed or
/// accepted outcome. Only `tcp://` endpoints are accepted.
fn parse_route_endpoint(library: &str, raw: &str) -> Option<mbv_remote_player::DaemonEndpoint> {
    let Ok(endpoint @ mbv_remote_player::DaemonEndpoint::Tcp(_)) =
        mbv_remote_player::DaemonEndpoint::parse(raw)
    else {
        tracing::warn!(name: "library_route.endpoint.malformed", target: "library_route", library = %library, endpoint = %raw, "malformed endpoint; expected tcp://host:port");
        return None;
    };
    tracing::info!(name: "library_route.endpoint.accepted", target: "library_route", library = %library, endpoint = %endpoint, "accepted endpoint");
    Some(endpoint)
}

/// Outcome of a library-route cache lookup.
enum AncestorCacheLookup {
    /// A fresh entry. The inner value is the resolved route, absent when the
    /// cached ancestor has no configured route.
    Fresh(Option<(String, mbv_remote_player::DaemonEndpoint)>),
    /// No entry, or the entry is past its TTL (logged).
    Stale,
}

/// Outcome of the ancestor lookup that fills the route cache.
enum AncestorLookup {
    /// The lookup succeeded; `Some(name)` when an owning library was found,
    /// `None` when the call confirmed there is no owning library.
    Resolved(Option<String>),
    /// Transient failure: logged and never cached.
    Failed,
}

impl App {
    /// True when the current attachment is a non-library-route remote (#223):
    /// a Sessions-panel direct remote (including a reattached peer), never
    /// the local Owner. Library routing must never engage -- for play or
    /// enqueue -- while this is true, since it would otherwise swap
    /// `self.player` out from under a connection it doesn't own. A local
    /// attachment is not thin-client: routing must engage from cold local
    /// playback, so "the player is remote" cannot be the test -- the local
    /// Owner is a remote player too since the owner-process split. Still lets
    /// library routing run when `active_route` is already `Some(..)` (so it
    /// can re-evaluate, swap, or restore -- that's its job); only skips it
    /// when the current remote state belongs to a different, non-library-route
    /// mechanism.
    /// Consolidated from three call sites (`play_item`, `play_items_routed`,
    /// `enqueue_route_conflict`) that previously duplicated this condition
    /// verbatim.
    pub(in crate::app) fn in_non_library_thin_client_mode(&self) -> bool {
        self.active_route.is_none() && self.direct_remote_connected
    }

    /// Resolves the configured library route for a library name (#256):
    /// a pure, synchronous `library_routes` config read -- no `/Sessions`
    /// call, ever, on this path. Returns `(lowercased_library_name,
    /// endpoint)` when the config has a well-formed `tcp://` entry for
    /// this library. A missing or malformed entry is not an error (no
    /// warning flashed, beyond `resolve_library_route`'s own log line for
    /// the malformed case) -- it's the expected, common case of "not
    /// routed"; #222's existing fallback (stay local, no hard error)
    /// already covers it via the `None` return.
    pub(in crate::app) fn resolve_route_for_library(
        &mut self,
        library_name: &str,
    ) -> Option<(String, mbv_remote_player::DaemonEndpoint)> {
        let name = library_name.trim();
        if name.is_empty() {
            tracing::info!(name: "library_route.route.skipped", target: "library_route", "empty library name");
            return None;
        }
        let Some(raw) = self.library_routes.get(&name.to_lowercase()) else {
            tracing::info!(name: "library_route.route.missing", target: "library_route", library = %name, "configured library missing");
            return None;
        };
        let endpoint = parse_route_endpoint(name, raw)?;
        Some((name.to_lowercase(), endpoint))
    }

    /// Route resolution for library-scoped views (Library tab,
    /// Album/Artist drill-down, in-library search) and for an aggregate
    /// destination's member library (`aggregate-libraries` design D7): the
    /// library is already known from navigation state or from the item's
    /// own destination (`LibraryTab::library`), so no network call is needed
    /// (#223).
    pub(in crate::app) fn route_for_active_library_view(
        &mut self,
        lib_idx: usize,
    ) -> Option<(String, mbv_remote_player::DaemonEndpoint)> {
        let name = self.libs.get(lib_idx)?.library.name.clone();
        self.resolve_route_for_library(&name)
    }

    /// Cross-library aggregate view (Continue Watching/Next Up, Favorites)
    /// route resolution: walks the item's ancestor chain via
    /// `EmbyClient::get_ancestors` to find the owning library
    /// (`CollectionFolder`), then matches it against `library_routes`.
    /// A *successful* lookup (whether it finds an owning library or
    /// confirms there isn't one) is cached per item id for the session, so
    /// a repeated play/enqueue of the same item never re-fetches. A
    /// *failed* lookup (transient error) is never cached, so it retries
    /// on the item's next play/enqueue attempt instead of being stuck at
    /// `None` until the process restarts (#223, post-grilling revision).
    pub(in crate::app) fn route_for_item_via_ancestors(
        &mut self,
        item_id: &str,
    ) -> Option<(String, mbv_remote_player::DaemonEndpoint)> {
        // No routes configured at all -- this must be a true no-op for the
        // common case (no `[library_routes]` in config.toml), not just "no
        // match": every other resolver in this file is a synchronous,
        // no-network lookup, but this one's `get_ancestors` fallback is a
        // real HTTP round-trip. Without this guard, every first play of a
        // distinct Home-tab item (Continue Watching/Next Up/Favorites)
        // would pay a blocking network call that can never resolve to
        // anything for a user who never opted into library routing.
        if self.library_routes.is_empty() {
            tracing::info!(name: "library_route.route.empty", target: "library_route", item = %item_id, "route table empty; staying local");
            return None;
        }
        self.prune_route_cache_if_full();
        match self.cached_ancestor_route(item_id) {
            AncestorCacheLookup::Fresh(route) => return route,
            AncestorCacheLookup::Stale => {}
        }
        tracing::info!(name: "library_route.ancestor_cache.miss", target: "library_route", item = %item_id, "ancestor cache miss");
        let library_name = match self.fetch_ancestor_library(item_id) {
            AncestorLookup::Resolved(name) => name,
            AncestorLookup::Failed => return None,
        };
        self.library_route_cache
            .insert(item_id.to_string(), (library_name.clone(), Instant::now()));
        tracing::info!(name: "library_route.ancestor_resolution.succeeded", target: "library_route", item = %item_id, library = ?library_name, "ancestor resolution succeeded");
        library_name.and_then(|name| self.resolve_route_for_library(&name))
    }

    /// Backstop against unbounded growth over a very long session: drop every
    /// entry already past its TTL. Checked on every call (not just before an
    /// insert) so a string of failed lookups -- which never insert -- cannot
    /// keep the cache pinned above the threshold indefinitely.
    fn prune_route_cache_if_full(&mut self) {
        if self.library_route_cache.len() >= LIBRARY_ROUTE_CACHE_PRUNE_THRESHOLD {
            let now = Instant::now();
            self.library_route_cache.retain(|_, (_, cached_at)| {
                now.duration_since(*cached_at) < LIBRARY_ROUTE_CACHE_TTL
            });
        }
    }

    /// Fresh cache hit for `item_id`, or `Stale` when there is no entry or it
    /// has expired (which is logged).
    fn cached_ancestor_route(&mut self, item_id: &str) -> AncestorCacheLookup {
        let (cached, cached_at) = {
            let Some(entry) = self.library_route_cache.get(item_id) else {
                return AncestorCacheLookup::Stale;
            };
            (entry.0.clone(), entry.1)
        };
        if Instant::now().duration_since(cached_at) < LIBRARY_ROUTE_CACHE_TTL {
            tracing::info!(name: "library_route.ancestor_cache.hit", target: "library_route", item = %item_id, library = ?cached, "ancestor cache hit");
            return AncestorCacheLookup::Fresh(
                cached.and_then(|name| self.resolve_route_for_library(&name)),
            );
        }
        tracing::info!(name: "library_route.ancestor_cache.expired", target: "library_route", item = %item_id, "ancestor cache expired");
        // Expired -- fall through and re-resolve as a normal cache miss, so a
        // mid-session library reorganization on the Emby server self-heals
        // without requiring an app restart.
        AncestorCacheLookup::Stale
    }

    /// Ancestor lookup. `Resolved` covers a successful call, possibly
    /// confirming there is no owning library; `Failed` is a transient failure,
    /// logged and never cached, so it retries on the item's next
    /// play/enqueue attempt.
    fn fetch_ancestor_library(&mut self, item_id: &str) -> AncestorLookup {
        let Some(client) = self.emby_client() else {
            return AncestorLookup::Failed;
        };
        let ancestors = client.lock().unwrap().get_ancestors(item_id);
        match ancestors {
            Ok(chain) => AncestorLookup::Resolved(
                chain
                    .into_iter()
                    .find(|a| a.item_type == "CollectionFolder")
                    .map(|a| a.name),
            ),
            Err(e) => {
                tracing::warn!(
                    name: "library_route.ancestors.failed",
                    target: "library_route",
                    { item = %item_id, error = %e },
                    "ancestor lookup failed"
                );
                AncestorLookup::Failed
            }
        }
    }

    /// Resolves the daemon route (if any) that a play/enqueue of `item`
    /// should target: nav-scoped lookup for library-scoped views
    /// (`tab_idx >= 2` -- Library/Album/Artist/in-library search),
    /// ancestor-lookup for cross-library aggregate views (`tab_idx == 0`
    /// -- Home tab). No match in either case means local playback,
    /// unaffected (#223).
    ///
    /// `origin_lib` is the library the items were reached through when the
    /// caller knows it -- the member library an aggregate destination's row
    /// belongs to (`aggregate-libraries` design D7). That library's route
    /// wins over every nav-context guess, so a member's item never inherits
    /// the destination lead's route. The lookup stays a synchronous config
    /// read. `None` keeps the existing resolution.
    ///
    /// Queue focus has no library of its own. If a route is already active,
    /// keep it rather than re-resolving from nav context (there is none);
    /// otherwise resolve from the queued item itself, so a restored queue
    /// can still take its configured route when startup auto-reconnect
    /// missed a live-but-not-yet-visible target session.
    pub(in crate::app) fn resolve_route_for_play(
        &mut self,
        item: &mbv_emby_model::EmbyItem,
        origin_lib: PlayOrigin,
    ) -> Option<(String, mbv_remote_player::DaemonEndpoint)> {
        tracing::info!(name: "library_route.route_resolution.started", target: "library_route", item = %item.id, item_name = %item.name, origin_library = ?origin_lib, library_tab = self.tab.to_position_with_counts(&self.tab_sections(), self.feeds_tab_pos()), "route resolution");
        if let PlayOrigin::Library(lib_idx) = origin_lib {
            return self.resolve_library_play_route(item, lib_idx);
        }
        if matches!(self.effective_panel_focus(), PanelFocus::Queue) {
            return self.resolve_queue_play_route(item);
        }
        if self.tab.is_home() {
            return self.resolve_ancestor_play_route(item);
        }
        let lib_idx = self.tab.library_index(ServiceKind::Emby)?;
        self.resolve_library_play_route(item, lib_idx)
    }

    /// Queue focus has no library of its own: keep an active route rather
    /// than re-resolving from nav context (there is none); otherwise resolve
    /// from the queued item itself.
    fn resolve_queue_play_route(
        &mut self,
        item: &mbv_emby_model::EmbyItem,
    ) -> Option<(String, mbv_remote_player::DaemonEndpoint)> {
        tracing::info!(name: "library_route.route_resolution.queue", target: "library_route", item = %item.id, "resolution path: queue");
        self.active_route
            .clone()
            .and_then(|name| self.resolve_route_for_library(&name))
            .or_else(|| self.route_for_item_via_ancestors(&item.id))
    }

    /// Cross-library aggregate views (`tab_idx == 0`) resolve their route from
    /// the item's ancestor chain.
    fn resolve_ancestor_play_route(
        &mut self,
        item: &mbv_emby_model::EmbyItem,
    ) -> Option<(String, mbv_remote_player::DaemonEndpoint)> {
        tracing::info!(name: "library_route.route_resolution.ancestor", target: "library_route", item = %item.id, "resolution path: ancestor");
        self.route_for_item_via_ancestors(&item.id)
    }

    /// Library-scoped views resolve their route from the library they are
    /// scoped to, with no network call: the active navigation library, or
    /// the member library an aggregate destination's item was reached
    /// through (`aggregate-libraries` design D7).
    fn resolve_library_play_route(
        &mut self,
        item: &mbv_emby_model::EmbyItem,
        lib_idx: usize,
    ) -> Option<(String, mbv_remote_player::DaemonEndpoint)> {
        tracing::info!(name: "library_route.route_resolution.library", target: "library_route", item = %item.id, library_index = lib_idx, "resolution path: library");
        self.route_for_active_library_view(lib_idx)
    }

    /// Route resolution specifically for `do_enqueue_folder` (#223 follow-up,
    /// see "Design decisions carried forward from review" above): the item
    /// being enqueue-recursive'd may itself *be* a library root
    /// (`item_type == "CollectionFolder"`), in which case `get_ancestors`
    /// returns no ancestor above it and a plain ancestor-lookup resolver
    /// always yields `None`. Check the item's own type first; only fall
    /// back to ancestor lookup for a non-root folder.
    pub(in crate::app) fn resolve_route_for_enqueue_folder(
        &mut self,
        item: &mbv_emby_model::EmbyItem,
    ) -> Option<String> {
        if item.item_type == "CollectionFolder" {
            return self
                .resolve_route_for_library(&item.name)
                .map(|(name, _)| name);
        }
        self.route_for_item_via_ancestors(&item.id)
            .map(|(name, _)| name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::LibraryTab;
    use crate::app::tests::QueueViewTestExt;
    use crate::app::tests::make_app_stub;

    #[test]
    fn resolve_route_for_library_matches_case_insensitively() {
        // #256: resolution is now a pure config read -- no live session
        // lookup, no SESSIONS_LOAD_OVERRIDE seam needed at all.
        let mut app = make_app_stub();
        app.library_routes
            .insert("music".to_string(), "tcp://127.0.0.1:9000".to_string());

        let resolved = app.resolve_route_for_library("Music");

        assert_eq!(
            resolved,
            Some((
                "music".to_string(),
                mbv_remote_player::DaemonEndpoint::Tcp("127.0.0.1:9000".parse().unwrap())
            ))
        );
    }

    #[test]
    fn resolve_route_for_library_returns_none_for_a_malformed_endpoint() {
        // #256: a config value that isn't a valid tcp:// endpoint (stale
        // pre-#256 device name, unix://, etc.) resolves to None rather
        // than being routed or panicking.
        let mut app = make_app_stub();
        app.library_routes
            .insert("music".to_string(), "living-room-pc".to_string());

        assert_eq!(app.resolve_route_for_library("Music"), None);
    }

    #[test]
    fn route_for_active_library_view_uses_nav_state_no_network() {
        // The active library is already known from nav state, and (#256)
        // resolving its routed endpoint is now a pure config read too --
        // this is unconditionally no-network, not just "no get_ancestors
        // round-trip".
        let mut app = make_app_stub();
        app.library_routes
            .insert("music".to_string(), "tcp://127.0.0.1:9000".to_string());
        let mut lib_item = make_item("Music", "CollectionFolder");
        lib_item.id = "lib-music".to_string();
        app.libs.push(LibraryTab::new(lib_item));

        let resolved = app.route_for_active_library_view(0);

        assert_eq!(resolved.map(|(name, _)| name), Some("music".to_string()));
    }

    #[test]
    fn resolve_route_for_play_does_not_inherit_library_route_from_queue_side() {
        let mut app = make_app_stub();
        app.library_routes
            .insert("music".to_string(), "tcp://127.0.0.1:9000".to_string());
        let mut lib_item = make_item("Music", "CollectionFolder");
        lib_item.id = "lib-music".to_string();
        app.libs.push(LibraryTab::new(lib_item));
        app.panel_focus = PanelFocus::Queue;
        // The queue-side contract needs the queue column: with the
        // empty-queue column hidden (change `hide-empty-queue-column`, D2)
        // an empty displayed queue would resolve the library side instead.
        app.local_view
            .adopt_items(vec![make_item("Queue Item", "Movie")], 0);
        app.tab = TabSelection::library(ServiceKind::Emby, 0);
        let mut item = make_item("Song", "Audio");
        item.id = "song-1".to_string();

        assert_eq!(
            app.resolve_route_for_play(&item, PlayOrigin::NavContext),
            None
        );
    }

    #[test]
    fn route_for_item_via_ancestors_does_not_cache_a_failed_lookup() {
        // Per #223's post-grilling revision (design decision #1): a
        // transient `get_ancestors` failure must NOT be cached -- only a
        // successful call (whether it finds an owning library or confirms
        // there isn't one) gets memoized. A failed lookup retries on the
        // item's next play/enqueue attempt rather than being stuck at
        // `None` until the process restarts.
        let mut app = make_app_stub();
        app.library_routes
            .insert("music".to_string(), "living-room-pc".to_string());
        // No live server in this stub -- `get_ancestors` always errors.
        let first = app.route_for_item_via_ancestors("item-1");
        assert_eq!(first, None);
        assert!(!app.library_route_cache.contains_key("item-1"));

        // A second call must attempt the lookup again (not short-circuit
        // on a cached failure) -- still `None` here since the stub still
        // has no live server, but critically still uncached afterward.
        let second = app.route_for_item_via_ancestors("item-1");
        assert_eq!(second, None);
        assert!(!app.library_route_cache.contains_key("item-1"));
    }

    #[test]
    fn route_for_item_via_ancestors_is_a_true_no_op_when_no_routes_are_configured() {
        // Regression guard: an empty `library_routes` (the common case for
        // a user who never opted into library routing at all) must be a
        // genuine no-op -- no `get_ancestors` HTTP call, not just "no
        // match after a network round-trip." If this guard were missing,
        // every first play/enqueue of a distinct Home-tab item would pay
        // a blocking network call that could never resolve to anything.
        let mut app = make_app_stub();
        assert!(app.library_routes.is_empty());

        let resolved = app.route_for_item_via_ancestors("item-1");

        assert_eq!(resolved, None);
        // No lookup was even attempted, successful or not -- nothing gets
        // cached, unlike the failed-lookup case above.
        assert!(!app.library_route_cache.contains_key("item-1"));
    }

    #[test]
    fn resolve_route_for_play_does_not_panic_from_the_queue_tab() {
        // Regression guard: queue focus (`PanelFocus::Queue`) has no library
        // of its own -- the item being played is already part of whatever
        // queue is current, so `resolve_route_for_play` must fall through to
        // "keep the current `active_route`" instead of either panicking or
        // wrongly resolving a nav-scoped library.
        let mut app = make_app_stub();
        app.panel_focus = PanelFocus::Queue;
        // The queue-side contract needs the queue column: with the
        // empty-queue column hidden (change `hide-empty-queue-column`, D2)
        // an empty displayed queue would resolve the library side instead.
        app.local_view
            .adopt_items(vec![make_item("Queue Item", "Movie")], 0);
        let mut item = make_item("Song", "Audio");
        item.id = "song-1".to_string();

        // Local queue: no route to keep.
        assert_eq!(
            app.resolve_route_for_play(&item, PlayOrigin::NavContext),
            None
        );

        // Already routed: the Queue tab must not clear or re-resolve the
        // route out from under an in-progress routed queue.
        app.library_routes
            .insert("music".to_string(), "tcp://127.0.0.1:9000".to_string());
        app.active_route = Some("music".to_string());
        let resolved = app
            .resolve_route_for_play(&item, PlayOrigin::NavContext)
            .map(|(name, _)| name);

        assert_eq!(resolved, Some("music".to_string()));
    }
}
