# Invariant 45 — Find in Library resolves through each destination's own painted frame

**Scope:** "Find in Library" from the Queue row menu, Global Search result activation, and the Home
Hero title link — spanning `FindInLibraryRequest` (`crates/mbv-ui-model/src/context_menu.rs`),
`LibraryFindTarget` (`crates/mbv-client-core/src/app/dispatch/library/browse/find.rs`),
destination-owned settlement (`crates/mbv-gui/src/gui_core/gui_library/find.rs` and its submodules),
and window-side reveal (`GuiListReveal` in `crates/mbv-gui/src/window/list_states/selection_seed.rs`).

## The invariant

A "Find in Library" navigation SHALL separate domain identity from UI shape across three strict
boundaries:

1. **Core resolution speaks domain identity only.** `mbv-client-core` resolves a request into a
   `LibraryFindTarget` naming Service-level identities (library, series/season/episode,
   music collection/artist/album/track, homevideo folder/item, audiobook, podcast show/episode, or
   feed subscription/guid) — never GUI row keys, tree depths, or legacy TUI `nav_stack` chains.
2. **Each destination owns its own landing and row key.** Settlement runs inside the destination's
   own settlement module using the exact row-key constructors its projection uses, stages any
   unloaded roots or child details asynchronously (with per-request load-attempt guards so failures
   never spin), sets the Hero focus, and emits `GuiListReveal { id, key, expand }` whose `key`
   exists in that destination's painted `GuiListFrame.rows`.
3. **The window expands and scrolls purely from `frame.rows`.** `LibraryTreeView` and
   `LibraryListView` know no destination kind. For each unseen monotonic `reveal.id`, once
   `reveal.key` appears in `frame.rows`, the window clears any hiding `/` filter, derives all
   expandable ancestors from `frame.rows`'s `depth` and `expandable` flags, opens them (preserving
   the accordion invariant), opens `reveal.key` when `reveal.expand` is true, and scrolls
   `reveal.key` into view below any pinned band — working identically on first visit and on every
   subsequent visit.

## Why it matters

Previously, "Go to Library" rebuilt TUI `nav_stack`s and then tried to reverse-engineer the landed
item from `emby_library_resting_item_id` inside one disconnected function (`reanchor_landed_item`).
Every UI evolution broke it silently:

- Startup-only `open_seed` and `SelectionSeed` stopped expanding or scrolling after a library was
  visited once.
- Dropping episode/season/track detail at the `nav_stack` seam meant Shows never expanded the
  owning season, Emby Music never loaded or selected tracks, and `MusicArtist` errored out.
- Hardcoded bare `item_id` picks stopped matching branch-scoped tree keys whenever a destination
  moved to a grouped tree (Movies Grouped, Homevideos FeedTree, Podcasts Tree) or flattened
  one-season shows / one-album artists.
- Non-Emby/non-Subsonic queue items (Emby Music, Audiobookshelf, Feeds) had no Find in Library path
  at all.

## How the code upholds it today

- `FindInLibraryRequest::from_queue_item` (`crates/mbv-ui-model/src/context_menu.rs`) maps every
  library-backed `QueueItem` (Emby including music, Subsonic, Audiobookshelf books and podcasts,
  and Feeds) to one unified request; Twitch returns `None`.
- `App::find_in_library` (`crates/mbv-client-core/src/app/dispatch/library/browse/find.rs`) resolves
  each request into `LibraryFindTarget` and surfaces errors through `LibEvent::Error` without
  mutating the active view.
- `GuiCore::adopt_pending_library_find` and `GuiCore::settle_pending_find`
  (`crates/mbv-gui/src/gui_core/gui_library/find.rs`) run from `ensure_gui_active_destination`,
  close covering screens (Settings, Playlists, Snapcast), bump `GuiLibrarySection::reveal_panel`
  so an unpinned Mini window reveals the Library column and a Pinned Queue view reveals the Mini
  browse in the Queue column's place at the same width, with no Full view opened and no Hero
  painted, ensure aggregate member visibility for both lead and non-lead members, stage missing
  loads across ticks, and attach `GuiListReveal` to the active `GuiListFrame` in `section.rs`.
- `ListStates::apply_list_reveal` (`crates/mbv-gui/src/window/list_states/selection_seed.rs`)
  applies each monotonic `reveal.id` once the row lands in `frame.rows`, clearing any active filter,
  expanding every ancestor via `rows::row_ancestors`, and arming `settle_reveal`.
- A summary panel is never a reveal target: `GuiSummaryFrame` carries its own list id and no
  `GuiListReveal`, so a find always names a row of the destination's own list or tree. Since change
  `library-summary-panel` moved the `Recent`, `Upcoming`, `Favourites`, and `Incoming` bands onto
  that panel, a target only such a band paints still lands on its tree row — a favourite episode on
  its series' episode leaf, a rolling-window Homevideo on its folder band — and settlement reports
  the failure when no painted row names it.
- End-to-end invariant tests in `crates/mbv-gui/src/gui_core/tests/gui_library/find_in_library.rs`
  and `crates/mbv-gui/src/window/components/list/library/tree/tests/collection.rs` verify across
  every destination shape that the real `GuiLibrarySection` carries a `reveal.key` present in
  `section.list.rows` and that the real tree/list reveal logic exposes it even after prior visits
  and with an active `/` filter.

## Where it currently fails

- Global Search (`Ctrl+K`) currently queries Emby only; extending its query fan-out to Subsonic,
  Audiobookshelf, and Feeds is tracked separately in GitHub issue #1148 and will reuse this same
  `FindInLibraryRequest` / `LibraryFindTarget` landing pipeline once added.
