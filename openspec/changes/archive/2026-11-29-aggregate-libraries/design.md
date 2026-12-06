# Design

## Context

The GUI Client presents Emby libraries through its own destination layer over
the core's `libs`: `GuiDestinationKind` (`Music`, `Shows`, `Library` each carry a
`lib_idx`), `gui_library_tabs()` for the tab frames, and per-library GUI state in
`GuiClientState` (`library_groups`, `library_picks`, `music_union_picks`,
`music_artist_pages`) keyed by `lib_idx`. The Music Collection dropdown reads
groups from the library's group level (`music_group_level`, `music_groups`). The
GUI launch file (`mbv-config/src/gui_launch_state.rs`) identifies a destination
by library ID. An album-only library is already one implicit group (commit
8799410f3). See `proposal.md` for motivation and
`specs/emby-library-aggregation/spec.md` for behaviour.

## Goals / Non-Goals

**Goals:**
- One GUI destination per aggregated type, with the member libraries as its
  Collection dropdown.
- Leave the core's tab model, tab count and tab positions untouched.

**Non-Goals:**
- **The TUI.** No file under `crates/mbv-tui/` changes, no TUI test is added or
  edited, and no core change may alter TUI behaviour. A core intent added for the
  GUI is inert unless the GUI calls it. The one approved exception is D6: the
  core navigation target is the item's own library, so the TUI also lands on the
  correct tab (user-approved).
- No Settings screen entries for the two keys; they are config-file keys.
- No change to Audiobookshelf or Feeds destinations.

## Decisions

**D1. Aggregation is a GUI destination mapping.** A new GUI module builds, from
the core's library catalog and the config, a list of destinations. Each is
either a single library or an aggregate (lead library index, member indexes,
label). `GuiDestinationKind` keeps its `lib_idx`; for an aggregate it is the
lead's index, and `members(lead)` and `destination_of(lib_idx)` are GUI reads.
`gui_library_tabs()` emits one frame per destination, so non-lead members have
no frame. GUI state keyed by `lib_idx` stays keyed by the lead. The core's tab
count and positions do not change.
- *Alternative:* an aggregate list in the core tab model. Rejected: it changes
  tab positions and the shared state for every Client.

**D2. Membership.** After `hidden_libraries` filters the views, libraries group
by collection type. A group with two or more members that are not in
`feed_view_libraries`, whose type has `aggregate_libraries` on, aggregates. A
library with no collection type never aggregates. Label: `aggregate_name`,
default the collection type. The destination takes the first member's position.
The library list rebuilds on every home fetch and on runtime edits of
`hidden_libraries` or `feed_view_libraries`, so the GUI recomputes the list from
the catalog each time it builds tab frames, and clears the aggregate's
per-destination GUI state when its member set changes.

**D3. Members as groups, via each member's own tab.** Each member keeps its own
`LibraryTab` in the core, loaded through the existing library-open intents. The
GUI's collection site for an aggregate lists the members (ID and name from the
core's library catalog) where the Music site lists groups today, and the
projection takes the union over the checked members' loaded content. For Music
the core treats each member as album-only through a Client-neutral intent that
overrides the library's music shape for that library; the group level of such a
library is its implicit group, so the existing album and artist machinery runs
unchanged per member.
- *Alternative:* merge the members' nav stacks into the lead's. Rejected: it
  touches paging, caches and saved positions of the core.

**D4. Non-Music types: union in the projection.** For Movies, TV shows and home
videos the GUI opens every checked member through the existing intents, and the
destination projection merges their root rows and sorts them by the current
list sort. Next-page loading asks only checked members that have unloaded rows.
TV Latest and Upcoming show the union of the checked members' shelves. The
letter rail, sort and TV content modes stay as in a single library and apply to
the union. A new collection target (`EmbyLibraries(lead)`) carries the dropdown.
- *Alternative:* one Emby query across libraries. Emby's Items endpoint takes
  one `ParentId`. Rejected.
- *Trade-off:* the merged order is exact only over loaded rows, as for any paged
  list.

**D5. Launch identity and saved state.** The launch file names a destination by
the lead member's library ID. A saved ID that names a non-lead member is
discarded and the destination opens with defaults. A saved collection selection
that names a library that is not a member resets to All. Saved Library
positions in the core stay keyed by library ID per member, as today.

**D6. Go to library.** An item's own library is the nearest-to-root
`CollectionFolder` ancestor. `GET /Items/{Id}/Ancestors` returns the chain
nearest→root, and `BaseItemDto` carries no library ID, so the first
`CollectionFolder` in that chain is the item's library folder. Its ID is
matched to the library IDs the navigation tab triples already hold; that tab is
the target. The old "first library of the collection type" lookup stays only as
the fallback when no tab ID matches (and when the ancestor fetch fails). The
GUI maps that library to its destination with `destination_of` and checks only
that member.
Sources: `https://swagger.emby.media/openapi.json` (`/Items/{Id}/Ancestors`;
`BaseItemDto` has no library ID); Jellyfin Web's `UserViewNav.tsx` finds
`ancestor.Type === "CollectionFolder"`
(`https://github.com/jellyfin/jellyfin-web/blob/master/src/apps/modern/components/AppToolbar/userViews/UserViewNav.tsx`);
Jellyfin's `LibraryController.cs` parent walk establishes the nearest-to-root
construction
(`https://github.com/jellyfin/jellyfin/blob/master/Jellyfin.Api/Controllers/LibraryController.cs`).

**D7. Playback routing follows the item.** A library-scoped view resolves its
`[library_routes]` route from the active navigation library. An aggregate's
union list holds items of several members, so play and enqueue from an
aggregate destination resolve the route from the item's own library (the
ancestor path cross-library views already use), never from the lead.

**D8. Config.** `mbv-config` parses `[library.<type>]` for any collection type
key. `[library.music] levels` stays. The new settings live in a per-type map on
`Config` with `aggregate_libraries` (default true) and `aggregate_name`
(default none). `save.rs` writes them only when they differ from the default.

**D9. Glossary.** `CONTEXT.md` gains *Aggregate destination* and *Member
library*. The *Collection dropdown* entry gains member libraries.

## Risks / Trade-offs

- [Default on changes the layout] A user with several libraries of a type sees
  one tab after upgrade. → Marked BREAKING; `aggregate_libraries = false`
  restores one tab per library.
- [Union cost] A union list opens one load per checked member. → Members are few
  (user-split libraries) and loads reuse the existing paged intents.
- [Core mixing] The core still has one tab per library and the GUI maps over it.
  → Every GUI entry point that holds a library index calls `destination_of`.
- [File size] New GUI code goes in new sibling modules; no file nears 800 lines.

## Migration Plan

No data migration. An old launch identity that names a non-lead member
discards on first launch (D5). Rollback: set `aggregate_libraries = false` per
type, or revert the change.
