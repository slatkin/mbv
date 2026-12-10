# Proposal

## Why

The Music view hides its libraries behind a checkbox dropdown in the list header, and the user must open that dropdown to see or change which library the tree shows. The tree lists also let any number of nodes stay open, so a long list loses the user's place: the row that a scrolled region belongs to goes off the top of the list. This change puts the libraries in the tree itself, keeps one open path per tree, and keeps the open path's rows in view.

## What Changes

- **Music collections become the top-level rows of the Music tree.** In an aggregate Music destination these are the member libraries. In a single Music library (Emby or Subsonic) with a group level, these are the Music groups. A library with no group level keeps its artist tree with no top-level collection rows. A collection opens in place to show its artists; there is no drill-in.
- **BREAKING:** The Music collection dropdown is removed, with its All entry and its multi-select. The Podcasts, Feeds, Emby feed-group, and non-Music aggregate dropdowns do not change.
- **Accordion on every tree list** (Music, the Shows All view, the Playlists screen), at every level: when a node opens, its open siblings close. This applies to every way a node opens: double-click, the hover Expand/collapse control, and the keys that open a node.
- **Pinned rows.** While the list is scrolled inside an open node, that node's row stays at the top of the list. The rows of the open path stack: in Music, the collection, then the artist, then the album. A press on a pinned row closes its node.
- **A–Z rail scope.** In a tree with collection rows, the rail shows only while the list is scrolled inside an open collection, and its letters jump only inside that collection.
- **BREAKING:** Expand all and Collapse all are removed from every tree list header.
- **BREAKING:** The Library Status bar (the bar at the bottom of the Library column, with the location breadcrumb) is removed from every destination.
- **BREAKING:** The PREFIX label, which shows while a two-step shortcut waits for its second key, is removed from every GUI surface (the Library Status bar, the Queue footer line, and the Settings screen's status line). Prefix mode itself does not change.
- Music keeps one picked album per destination across a restart, in place of one per Music group. The launch location saves the open collection in place of the checked set.

## Capabilities

### New Capabilities

- `gui-tree-navigation`: How the GUI tree lists open, close, and keep the user's place: accordion, pinned rows, Music collection rows as tree roots, and the A–Z rail's scope inside a collection.

### Modified Capabilities

- `gui-client`: The Music list, its collection dropdown, the collection selection and its persistence, the per-group kept album, the letter rail, the tree list header controls, the Library Status bar, the top bar's Search location, the footer line's prefix state, and tree parent rows.
- `emby-library-aggregation`: Member libraries of an aggregate Music destination are tree rows, not dropdown entries.
- `subsonic-music-library`: The folder shape's groups are tree rows, not dropdown entries.
- `gui-toasts`: A toast scenario names the removed Library Status bar.
- `gui-settings-screen`: The Settings screen's status line shows no prefix state.

## Impact

- `crates/mbv-gui/src/window/components/list/library/tree.rs` and `tree/`: the accordion write, the collection row, the pinned rows band, the rail scope.
- `crates/mbv-gui/src/window/components/list/library/rail.rs`, `rows.rs`, `header.rs`: rail entries per collection; the header loses Expand all and Collapse all.
- `crates/mbv-gui/src/gui_core/gui_library/music/neutral.rs`, `music/resolve.rs`, `store.rs`, `collection.rs`, `launch.rs`: the Music frame gains collection rows and collection-scoped row keys; the Music collection dropdown and its commands go; the launch entry saves the open collection.
- `crates/mbv-gui/src/bridge/frame/list.rs`, `bridge/intent.rs`: a new row role for a collection row, the open-collection restore value on the list frame, and a list act that reports the open collection.
- `crates/mbv-gui/src/window/components/library_status_bar.rs` and its mount in `library.rs`: deleted.
- `crates/mbv-gui/src/window/components/queue_footer.rs`, `settings_status_bar.rs`: the PREFIX label goes.
- `crates/mbv-config/src/gui_launch_state.rs`: no format change; the Music entry's saved keys hold at most one key.
- `CONTEXT.md` (Collection dropdown, Letter rail, Tree list, Artist root, Library Status bar, new terms), `docs/architecture/gui-client.md`, `crates/mbv-gui/AGENTS.md`.
- No new dependency.
