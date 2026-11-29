# Design

## Context

The core holds `App.libs`, one `LibraryTab` per visible Emby library, built in
`dispatch/library/load.rs`. `Tab::EmbyLibrary(index)` indexes `libs`. Per-library
state is keyed by that index: nav stack, saved Library position, the GUI
`library_groups`, `library_picks`, `music_union_picks` and `music_artist_pages`.
Both Clients draw their tab strip from `libs` (`tui/tab_strip.rs`, GUI
`gui_library/section.rs`).

A music "group" is a parent item ID whose children are albums. An album-only
library is already presented as one implicit group (`implicit_music_group`,
commit 8799410f3). The GUI Collection dropdown and the TUI group pills read
groups from the music grouping state. Only Music has groups today. See
`proposal.md` for motivation and `specs/emby-library-aggregation/spec.md` for
behaviour.

## Goals / Non-Goals

**Goals:**
- One destination per aggregated type, with the member libraries as its selector.
- The smallest change to index-keyed state: single-library destinations stay
  byte-for-byte as today.

**Non-Goals:**
- No F2 or GUI Settings screen entries for the two new keys. They are config-file
  keys in this change.
- No change to Audiobookshelf or Feeds destinations.
- No per-member sort, letter-pill or content-mode state.

## Decisions

**D1. Lead library, not a new destination index.** An aggregate destination is
keyed by its *lead* member: the first member in Emby order. `Tab::EmbyLibrary(i)`
keeps meaning "index into `libs`", and for an aggregate `i` is the lead's index.
The core adds one read model, `aggregate_members(lead) -> &[usize]` (the member
`libs` indexes, lead first), built when `libs` is built. Index-keyed state
(`library_groups`, picks) stays keyed by the lead index. Saved Library positions
are keyed by library ID today, not index (`library_position.rs`), and stay keyed
by the lead member's library ID; they are never re-keyed by position, because
the library rebuild preserves state by ID.
A single-library destination is a one-member aggregate, so no code path forks.
- *Alternative:* a new `EmbyDestination` list and `Tab::EmbyLibrary(destination)`.
  Cleaner, but it re-keys every index site (about 12 `EmbyLibrary(` sites and
  many `.libs[...]` reads) and every GUI map. Rejected for blast radius.

**D2. Non-lead members never get a tab.** The tab count, the tab strip, the Mini
destination dropdown and tab cycling skip non-lead members. A reverse lookup
`destination_of(lib_idx) -> lead` maps any library index to its lead. Any
caller that holds an item's library (Go to library, Search activation, library
routes) calls it first. Launch restore (`resolve_launch_service_tab`) finds the
saved library ID by position in `libs`; a saved ID that names a non-lead member
is discarded to defaults, never landed on as a tab-less index.

**D3. Membership is decided once, at library load.** After `hidden_libraries`
filters the Emby views, libraries are grouped by collection type. A group with
two or more members that are not named in `feed_view_libraries`, with
`aggregate_libraries` on, becomes an aggregate. The label is `aggregate_name`
(default: the collection type). Order: the lead's position. A library with no collection type (mixed content)
never aggregates. The library list rebuilds on every home fetch and on runtime
edits of `hidden_libraries` or `feed_view_libraries`, so membership is
recomputed then; a membership change clears the affected nav stacks, as the
feed-view commit does (`settings.rs` `nav_stack.clear()`), so a dissolved or
newly formed aggregate shows its correct selector without a manual refresh.

**D4. Music: the group root lists the members.** `install_implicit_music_group_root`
today builds one synthetic group (the library). For an aggregate it builds one
group item per member, whose ID is the member library's item ID. A member's
children are albums, the same fetch a group folder uses. The existing GUI
Collection dropdown and TUI pills already read groups from this root, so they
list the member libraries with no new selector code. `levels` is read as
album-only for aggregates (`is_implicit_group_levels` is true for them even when
the file says `["group", "album"]`).
- *Alternative:* a separate library selector beside the group selector. Rejected:
  the user's model is that the library replaces the group, and a second selector
  breaks "same behaviour on all screens".

**D5. Other types: fan-out union.** Movies, TV shows and home videos have no
group state today. For an aggregate of these types the lead's root level holds
the union of the checked members' root items. A load request fans out one
paged fetch per checked member. Loaded rows merge and sort by the current list
sort. The next-page request goes to each checked member that has unloaded rows.
A new GUI collection target (`EmbyLibraries(lead)`) carries the dropdown; the
TUI shows member pills. TV content mode (`tv_content_mode`) and the letter pills
apply to the union as one list; the mode of the lead governs.
- *Alternative:* a single Emby query across libraries. Emby's Items endpoint
  takes one `ParentId`, so it cannot span libraries. Rejected.
- *Trade-off:* merged sort order is exact only over loaded rows. Same limit as
  paged lists today.

**D6. Saved state is keyed by the lead index and a membership fingerprint.** The
saved position stores the sorted member library IDs next to the lead key. A
restore applies only when the fingerprint matches the current members. A
mismatch discards the saved state and opens defaults. A saved collection
selection that names a non-member resets to All. Old pre-change positions have
no fingerprint for a destination that is now an aggregate, so they discard.
Single-library destinations keep a one-member fingerprint and restore as before.

**D7. Go to library.** Which item field names the item's library is not settled
by the code: `navigation.rs` says collection-folder IDs never appear in an
item's ancestors, while `fetch_ancestor_library` relies on finding one. The
resolution mechanism is fixed from Emby's API documentation and OSS clients, not
a live probe, in task 5.2 before the lookup is built. The target lookup becomes "find the library whose item ID
is the item's library ID, then `destination_of`", and the landing checks only
that member in the selector. Today's "first library whose collection type is
music" lookup is removed.

**D8. Config.** `mbv-config` parses `[library.<type>]` for any collection type
key. `music_levels` stays under `[library.music] levels`. New fields live in a
per-type map on `Config` (`library_aggregation: BTreeMap<String, AggregateSetting>`)
with `aggregate_libraries: bool` (default true) and `aggregate_name: Option<String>`.
`save.rs` writes the keys only when they differ from the default, so existing
files stay unchanged.

**D10. Playback routing follows the item.** A library-scoped view resolves its
`[library_routes]` route from the active navigation library. An aggregate's
union list holds items of several member libraries, so play and enqueue inside
an aggregate destination resolve the route from the item's own library (the
ancestor path cross-library views already use), never from the lead.

**D9. Glossary.** `CONTEXT.md` gains *Aggregate destination* and *Member library*.
The *Collection dropdown* entry gains "member libraries" beside Music groups.

## Risks / Trade-offs

- [Default on changes layouts] A user with several libraries of a type sees one
  tab after upgrade. → Marked BREAKING in the proposal; `aggregate_libraries =
  false` restores today's layout.
- [Lead-key indirection] Code that reads `libs[tab_index]` for a non-music type
  sees only the lead's nav stack. → D5 makes the lead's root the union; a
  `destination_of` guard on every external entry point (D2).
- [Fan-out load cost] A union list issues one fetch per checked member. → Members
  are few (user-split libraries); fetches reuse the existing paged load.
- [File size] `dispatch/music.rs` is near the 800-line limit. → Put membership
  and fan-out in new sibling modules, not in `music.rs`.

## Migration Plan

No data migration. Old saved positions for libraries that are now members
discard on first launch (D6). Rollback: set `aggregate_libraries = false` per
type, or revert the change.
