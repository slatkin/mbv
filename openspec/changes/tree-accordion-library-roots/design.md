# Design

## Context

See proposal.md for the motivation. The facts below shape the approach.

- One tree level serves three lists: `LibraryTreeView` (`window/components/list/library/tree.rs`), mounted by Music and the Shows All view (`window/components/library.rs`) and by the Playlists screen (`window/components/playlists.rs`). The open state is the window's (`ListStates`: `open`, `filter_closed`), keyed by `GuiListId` and row key. Every open and close goes through `write_toggle`; the double-click, the hover Expand/collapse control, Right/Left (`key_toggle`), and Enter (`key_activate`) all call it.
- The Playlists core already keeps one open playlist (`gui_core/gui_playlists.rs`), and the screen mirrors it.
- The list is virtual (`list/viewport/window.rs`): only the rows that cross the viewport are in the DOM, inside one native scroll container, with spacers for the rest. Row tops come from `ListRows.layout` (role-keyed heights), and the scroll offset is in the window's scroll store.
- The Music frame (`gui_core/gui_library/music/neutral.rs`) is one union of artists over the checked `GuiCollectionSet`. Artist rows are `Root` (depth 0), albums `Branch` (1), tracks `Leaf` (2), with `Heading` rows for letters. The rail is `frame.letters`, crossed with the painted rows (`rows::rail_entries`).
- A Music destination's collections are its member libraries (aggregate, `GuiCollectionNoun::Libraries`) or its Music groups (single library with a group level, `Groups`). An album-only library has one implicit group and no collections. Emby and Subsonic share this path (`store.rs`, `GuiMusicCollectionSite`).
- **`position: sticky` does not work in Blitz.** The pinned Blitz rev (`slatkin/blitz` `20fc1bc`, blitz-dom 0.3.0-beta.6) parses `sticky`, and `stylo_taffy` maps it to `taffy::Position::Sticky`. Taffy 0.16 states that applying the sticky offset is the caller's job, and Blitz applies none: it treats a sticky box as `relative` for layout and paint order. Also, in a virtual list the row of an open node leaves the DOM once it scrolls out of the window, so even a working sticky could not pin it.

## Goals / Non-Goals

**Goals:**

- One accordion rule in the tree level, used by every open path.
- Pinned rows from data the tree already has (the cached layout and the scroll offset), with no DOM measurement.
- Music collection rows that keep the current artist, album, and track look.

**Non-Goals:**

- No change to the Podcasts, Feeds, Emby feed-group, or non-Music aggregate collection dropdowns.
- No new keys, no new row actions, and no menu on a collection row.
- No new dependency and no launch-file format change.

## Decisions

### D1. The accordion is one write in `write_toggle`

An open write (`open == true`) removes the key's siblings from `state.open` (outside a filter) or adds them to `state.filter_closed` (under a filter), then adds the key as today. A close write does not change. The tree level computes a sibling index once per frame revision in `use_tree_rows`'s build: for each expandable row key, its parent key (the nearest earlier row with a smaller depth, `None` for depth 0, from the frame's rows, not the painted rows). The index rides the tree's artifact and goes to `intent_sink`, `key_toggle`, and `key_activate`, so all four open paths share it.

The descendants of a closed sibling keep their entries in `state.open`, as a close does today (spec: "A sibling reopens with its children as they were").

*Alternative:* close in the core per destination. Rejected: the open state is the window's (ADR 0036, D11), and the core sees only `Toggle` acts.

*Playlists:* the core's one open playlist already behaves as an accordion. The window rule writes the same result, so the mirror does not fight it.

### D2. Scroll anchoring on an accordion close

Before the write, the tree reads the opened row's top from the current `ListRows.layout` and the scroll offset (`offset_in_view = top - scroll`). After the rebuild, the tree's next render finds the row's new top and sets the scroll store to `new_top - offset_in_view`, clamped to the scroll range. The tree holds this as a one-shot `pending_anchor: Option<(GuiRowKey, f32)>` in its list state, and the render clears it. The existing `reset_scroll_top` and `reveal` paths stay as they are.

### D3. Pinned rows are an overlay band in the list shell, not `position: sticky`

Sticky does not work, and the virtual list removes the node's row (Context). The shell (`flex min-h-0 flex-1` row in `LibraryTreeView`) becomes `position: relative`, and a band paints absolutely at the top of the viewport's box, over the rows, with an opaque fill (no transparency). It does not take layout space, so the scroll range does not change.

The band's rows: let `top` be the scroll offset. Walk the cached painted rows to the first row `i` whose bottom is below `top + band_height`. The chain is the open ancestors of row `i` (for each depth `d < depth(i)`, the nearest earlier painted row at depth `d`, which is expandable and open), kept only where the ancestor's own top is above `top + band_height_so_far`. The walk runs from the outermost ancestor down, and `band_height_so_far` grows by one row height per pinned row, so it settles in one pass. This is a pure function `pinned_chain(rows, layout, top) -> Vec<usize>` in a new `tree/pinned.rs`, unit-tested without a DOM. It runs on each scroll tick over the cached rows (binary search for `i`, then a backward walk bounded by depth ≤ 3), so the cost is small.

Each pinned row paints through the same row painter as its list row (the base `LevelRow` with the tree's `TreeExtra`), so it looks exactly like the row in the list: the colour-chip branch rows, the open look, the artwork. The band wraps each row in a press target only: a press closes the node (D4). The band arms no hover controls, no drag source, and no context menu, and it takes no region mark, so a right-click over it resolves to no target.

The band is not inside the scroll container, and Blitz sends a wheel event only up the DOM ancestors, so the band handles the wheel itself: it moves the scroll store by the same distance as the scrollbar track does (`list/viewport/scrollbar.rs`).

*Alternative:* a header outside the scroll container that pushes the list down. Rejected: the list's height would change each time a node pins or unpins, so the virtual window and the scrollbar would jump.

### D4. A press on a pinned row

The press sends `GuiListAct::Toggle(key, false)` through the tree's sink (the core sees the same act a hover-control close sends), then sets the scroll store so the node's row sits under the pinned rows of its own open ancestors (`top_of_row - ancestors * row_height`). It does not send `Press`, so nothing is picked and the Hero does not change.

### D5. A collection row is a new row role at depth 0

`GuiRowRole` gains `Collection`. The Music frame emits, per collection in catalog order: one `Collection` row (key `collection:{stable id}`, title the collection name, `expandable: true`, no art, no actions other than the toggle, no menu), then the collection's own artist tree as today but one depth deeper: `Heading` rows and artist `Root` rows at depth 1, album `Branch` rows at depth 2, track `Leaf` rows at depth 3. A destination with no collections emits the artist tree at depth 0 as today.

The tree painter keys the look by role, not by depth, so artist, album, and track rows keep their current look. The rail, the branch swatch, and the leaf well start from the nearest `Root`, so `item_extra` resets its counts on `Root` as today and also on `Collection`. `paint::painted` treats `Collection` as an item row for the filter and the open chain. A `Collection` row drops a pending letter `Heading` before it paints, so the last letter of a closed collection does not paint above the next collection row. A collection row has no painter of its own: it paints through the same flat row painter as a top-level `Root` row, so it has the same box, divider, title style, and open rail. It differs only in that it carries no art. The artist roots inside an open collection keep their own join and tray.

Row keys inside a collection gain the collection prefix (`{collection key}/artist:…`, `…/album:…`, `…/track:…`), because one artist can show under two collections. The Music resolve (`music/resolve.rs`) strips the prefix and resolves the act against that collection's albums, so an artist row under Jazz names only Jazz's albums (`MusicRowTarget::Artist` already carries an album list). Album and track ids stay Service ids, so the album row's act does not change.

`ShowArtist` also carries the collection id, and the stored artist-page pick holds the collection id and the artist key. The Hero page and its track loads read that collection's artist list only. The picked row key has the collection prefix: an artist uses its picked collection, and an album uses the collection that holds it.

*Alternative:* paint collections as `Root` rows and artists as `Branch` rows. Rejected: artists would lose their artwork (branch rows load none) and gain a swatch, which changes the tree's look.

### D6. Music data: every collection, all loaded

The Music projection stops reading the checked set. It builds one artist list per collection from the loaded group albums (the grouping already settles per group, `stable-music-library-grouping`), so the projection holds `Vec<(collection, artists)>`. The load timing does not change: a Music destination asks for every collection's albums when it opens, as All does today. This keeps the filter able to match every collection. A collection whose load failed asks again when its row opens (spec scenario "A failed collection is fetched again on a press"); the existing failed-mark clear (`clear_failed_group_albums`) runs when `OpenCollection` names that collection (D10), so an open by Enter asks again too.

### D7. The rail covers the open collection

The tree computes the rail per render: if the frame has `Collection` rows, the rail's collection is the open one, wherever the list is scrolled. A filter can hold several open; then it is the open collection of the first row in view, else the first open one. `rail_entries` takes the painted rows of that collection's region only, so a jump stays inside it. No open collection means no rail. A frame without `Collection` rows uses the rail as today. The frame's `letters` stays the A–Z set; `rail_entries` leaves out a letter with no row, on every rail.

### D8. The Music collection dropdown, Expand all, Collapse all, and the Library Status bar go

- The Music header frame carries no `collections` choice. `COLLECTIONS_CHOICE_ID` and the Music arms of `CollectionToggle`/`CollectionAll` go; `GuiCollectionTarget::Music` goes with them, and the compiler finds every match arm. `GuiCollectionSet`, `GuiCollections`, and `LibraryDropdown` stay for the other destinations. The Music filter placeholder names the destination label in place of the checked names.
- `GuiListHeaderFrame.expand_all` and `collapse_all`, their header controls, `GuiListHeaderAct::ExpandAll`/`CollapseAll`, `write_expand_all`, `write_collapse_all`, and their tests go.
- `library_status_bar.rs` and its mount in `library.rs` go, with the location segments (`GuiLibrarySection.location` and each destination's `location()` builder) that only it read.
- The PREFIX label goes from `queue_footer.rs` and `settings_status_bar.rs`; `GuiStatusBar.prefix_armed` goes if nothing else reads it. Prefix mode in the core does not change.

### D9. Launch file: the open collection and one kept album

No format change in `GuiLaunchState`. For a Music destination, `GuiDestinationCollections.group_ids` holds the open collection's stable id (not its row key, so an older entry still matches), or nothing. `picks` holds one `GuiGroupPick` for the album the Hero last showed, under the collection that holds it. At restore: one saved key opens that collection when the destination still holds it; zero or several keys open nothing (this also reads the old checked sets as the spec states). The Hero's kept album is the first saved pick whose album the destination holds, else the first album of the first collection. The Hero pick moves from the per-group map to one value per Music destination in `GuiClientState`.

### D10. The open collection goes to the core and comes back once

The open state is the window's, so the core needs a report to save it and the window needs a value to restore it.

**Report.** A new list act, `GuiListAct::OpenCollection(Option<GuiRowKey>)`. The tree sends it when a write changes which collection is in `state.open`. This covers the double-click, the hover Expand/collapse control, the keys (Enter included), the accordion write, and a pinned-row press. A toggle under the filter does not change `state.open`, so a temporary filter open is not saved. The Music core keeps one open collection for each destination. Other destinations ignore the act.

**Restore.** The Music list frame carries that collection as `open_seed`. The window adds it to `state.open` only if the user has made no open or close in that list. It applies the seed one time, so an older frame cannot reopen a collection that the user closed.

*Alternative:* the core records the `Toggle` acts, and Enter on a collection row sends `Toggle`. Rejected: it also records a temporary open made under the filter.

## Risks / Trade-offs

- [The overlay band covers the first rows in view, so a row under the band cannot take a press.] → The band shows only the rows of nodes already scrolled past, and `reveal` and the rail jump scroll a target below the band (they add the band's height to the target offset).
- [A per-tick pinned walk on a large tree.] → The walk is a binary search plus a depth-bounded backward walk over the cached rows; no rebuild and no allocation beyond a small `Vec`.
- [Collection-prefixed row keys break the window's saved selection and open state for Music on first run after the update.] → The tree starts closed, as a new list id does today. The kept album restores from the launch file (D9).
- [Accordion under the filter can close nodes the user wanted to compare.] → The user decided this: a user open closes its siblings even under the filter.
- [Removing `GuiCollectionTarget::Music` touches the launch restore.] → The restore reads the Music entry through D9's path; the existing launch tests are updated, not deleted.

## Migration Plan

No data migration. An older launch file loads through D9. Rollback is a revert of the change; the launch file stays readable by the older code, because its shape does not change.
