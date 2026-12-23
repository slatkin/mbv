# Proposal

## Why

Global search in the GUI Client top bar (`Ctrl+K` / Search control) currently queries only Emby and ignores queries whenever Emby is unavailable. Now that Find in Library settles every Service through a unified `LibraryFindTarget` and destination-owned reveal pipeline (Invariant 45), global search should query every enabled Service — Emby, Audiobookshelf, Subsonic, and Feeds — and route every activated result directly to its library context.

## What Changes

- **Multi-Service parallel global search**: Query every enabled, available searchable Service asynchronously in its own independent background worker (Emby, Audiobookshelf, Subsonic) plus synchronous in-memory matching for Feeds on the same tick. Results arrive progressively as each Service finishes; partial failures are isolated per Service so hits from Services that succeeded stay visible.
- **Native Service search APIs where available**:
  - **Emby**: Continue using `GET /Users/{id}/Items?SearchTerm=...` and also include navigable homevideo (`Video`) items alongside Movies, Series, Seasons, Episodes, and Music items.
  - **Audiobookshelf**: Add `GET /api/libraries/{id}/search?q=...` to `mbv-audiobookshelf` (modeling the wrapped `libraryItem` / `episode` response objects), querying each Audiobookshelf library for books, podcasts with episodes, and episodes (supplemented by already-loaded podcast episodes in memory when a server omits episodes from its search response).
  - **Subsonic**: Add folder-mode `search2` (`searchResult2` entries per listed `musicFolderId`) and `Directory.parent` parsing to `mbv-subsonic`, and amend `subsonic-service` to permit `search2` alongside its existing folder-view calls. Mapping follows each folder's effective folder-view layout (`["group", "album"]` vs `["album"]` / aggregate) and uses folder-view `parent` IDs exclusively (never ID3 `search3` or ID3 `albumId`).
  - **Feeds**: Match configured subscriptions (name/URL) and loaded feed entries (title/subscription name) synchronously in memory against `App::feeds_state()`.
- **Grouped results with Service/media-kind context**: Group search results in the dropdown under Service Group headings (`Emby`, `Audiobookshelf`, `Subsonic`, `Feeds`, painted as Structural rows), omitting Services with zero hits, with clear media-kind and context labels on each row.
- **Attached icon-only Service scope dropdown**: Attach a pointer-only, icon-only dropdown button to the expanded top-bar Search textbox (dropdown/textbox combo). The button paints only the active Service mark (or an All icon by default) with no text label, and is omitted when fewer than two searchable Services are enabled. Opening its menu lists `All` plus every enabled searchable Service with its mark and name, restricting queries and results to that Service. Search state is non-persistent: dismissing search or activating a result (by click or Enter) clears the query and results, collapses the control, and resets the scope to `All`.
- **Unified Find in Library landing for every search result kind**:
  - Widen `FindInLibraryRequest::Subsonic` to carry artist, album, or track targets through `LibraryFindTarget::Music`, and wait for cold Music roots to land before reporting a miss.
  - Carry optional `library_id` on `FindInLibraryRequest::AudiobookshelfBook` and `AudiobookshelfPodcast` so multi-library Audiobookshelf setups target the exact owning library.
  - Allow `AudiobookshelfPodcast` targets with an optional `episode_id` so activating a Podcast show with downloaded episodes opens and expands its show band (excluding 0-episode shows from Global Search to preserve Invariant 45).
  - Add a Feed subscription landing (`FeedSubscription`) so activating a Feed subscription opens Feeds filtered to that subscription in the active sort order.
- **Roadmap note (Filesystem Service)**: The fan-out is keyed cleanly by Service so the in-progress `add-filesystem-service` change can be amended afterward to add a local folder-search arm without changing the dropdown UI or fan-out mechanics.

### Not in this change

- No persistent search history or sticky Service scope across search dismissals.
- No keyboard shortcut for the Service scope dropdown (pointer-only control in the mouse-first GUI).
- No Filesystem Service search implementation (deferred to an amendment of `add-filesystem-service` if it lands after this change).
- No Snapcast search (Snapcast is a Management Service with no media catalog).
- No tag-based Subsonic `search3` calls, ID3 `albumId` matching, or OpenSubsonic extensions.
- No TUI Search sidebar changes.

## Capabilities

### New Capabilities
<!-- None; this change modifies existing capabilities. -->

### Modified Capabilities
- `gui-client`: Expand the top-bar Search control to a mouse-first icon-only Service-scope dropdown + textbox combo; search all enabled Services (or the chosen Service) asynchronously with progressive arrival, grouped under Service Group headings, with non-persistent state that resets scope to All on dismiss/activate.
- `subsonic-service`: Permit Subsonic's folder-mode `search2` request in the allowed folder-view request set while keeping ID3 tag-based search (`search3`) forbidden.
- `item-library-navigation`: Support Find in Library landing for every global search target kind — Subsonic artists, albums, and tracks (including cold Music roots); Audiobookshelf books, podcast shows with episodes, and podcast episodes (across multiple libraries); Feed subscriptions and entries; and Emby homevideos alongside existing Emby kinds.

## Impact

- `crates/mbv-subsonic/`: Add `search2` DTOs (`SearchResult2`, artist/album/song shapes), `Directory.parent`, and `SubsonicClient::search2`.
- `crates/mbv-audiobookshelf/`: Add `GET /api/libraries/{id}/search` wrapper DTOs and `AudiobookshelfClient::search_library_bounded`.
- `crates/mbv-ui-model/`: Define `SearchService`, `SearchScope`, `GlobalSearchHit`, `GlobalSearchResponse`; widen `FindInLibraryRequest` (`Subsonic` artist/album/track, optional `library_id` on Audiobookshelf variants, optional podcast `episode_id`, `FeedSubscription`); include `"Video"` in Emby search navigability.
- `crates/mbv-client-core/`: Replace the Emby-only search channel with a waking multi-Service `GlobalSearchResponse` channel (removing dead `App::spawn_search_sidebar_query`); add `App::searchable_services()`, `App::search_feeds_in_memory()`, and per-Service parallel worker fan-out; widen `LibraryFindTarget` and `App::find_in_library`.
- `crates/mbv-gui/`:
  - Core/bridge (`gui_core/gui_library/search.rs`, `find/`, `bridge/frame/library.rs`, `bridge/library.rs`, `sections.rs`): Service-grouped `GuiSearchStore` with `query_id` fencing, synchronous Feeds merge, per-Service loading/error tracking, scope filtering/re-dispatch, `GuiRowRole::Heading` Service Group headings, `searchable_services` and `search_reset_epoch` on `GuiLibrarySection`, cold Music root waiting, multi-disc Subsonic resolution, Podcast show settlement, and Feed subscription settlement.
  - Window (`window/components/library_search_control.rs`, `window/library/search.rs`, `window/library/keys.rs`, `window/app/pointer.rs`, `window/components/popup/menu/entry.rs`, `window/service_mark.rs`, `assets/app.css`): Attached icon-only Service scope dropdown + textbox combo (sibling popover at `z-index: 36`), root click-away dismissal, `Esc` layering when scope menu is open, mouse-click activation reset/collapse, debounce cancellation on scope change, and highlight navigation that skips Structural rows.
- Docs: Update `docs/invariants/45-find-in-library-resolves-through-painted-frames.md` ("Where it currently fails") once implemented.
- No new third-party crate dependencies; no ctrl protocol changes.
