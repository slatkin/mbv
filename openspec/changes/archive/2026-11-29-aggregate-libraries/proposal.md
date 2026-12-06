# Proposal

## Why

Users now split one Emby music library into several libraries, one per former
group (Jamaica, Jazz, and so on). Today each Emby library gets its own tab, and
the config-driven `group` level in `[library.music] levels` no longer matches
how the media is organised. Issue #1076 records three defects: no combined view
across the libraries, "Go to library" can land on the wrong tab, and an
album-only config shows one pill named after the library.

## What Changes

- **Out of scope: the TUI.** The TUI Client is unchanged. No `mbv-tui` file, no
  TUI test and no TUI behaviour changes in this change, except one approved fix: "Go to library" targets the item's own library in the core, so the TUI also lands on the correct tab. The TUI keeps one tab per
  library and ignores the new settings.
- Add two settings to each Emby collection type's section `[library.<type>]`:
  `aggregate_libraries` (default `true`) and `aggregate_name` (default: the
  collection type, for example `music`).
- When a type has two or more visible libraries and `aggregate_libraries` is
  on, the GUI presents those libraries as one destination. It has one tab,
  labelled with `aggregate_name`. The tab strip and the Mini destination
  dropdown show that name only.
- The member libraries take the role that groups have today. The Collection
  dropdown lists the member libraries (All, or a checked set).
- For an aggregated Music destination the library replaces the group level:
  a `"group"` entry in `levels` is ignored and the shape is treated as
  `["album"]`.
- A type with one visible library keeps its own tab and name. The setting does
  nothing for it.
- A library in `hidden_libraries` is not a member. A library in
  `feed_view_libraries` is not a member and keeps its own tab.
- "Go to library" (queue and Search sidebar) opens the destination that holds
  the item's own library. It no longer picks the first library of that
  collection type.
- Saved Library positions and the launch snapshot for member libraries that were
  tabs before the change are not carried over; they reset to defaults.
- **BREAKING**: a user with two or more libraries of one type, on the default
  settings, now sees one tab instead of several. Setting
  `aggregate_libraries = false` restores one tab per library. A user with
  `levels = ["group", "album"]` and several music libraries loses the folder
  groups inside each library while aggregation is on.

## Capabilities

### New Capabilities

- `emby-library-aggregation`: the config settings, the membership rule, the
  aggregate destination (tab, label, order), the member libraries as the
  selector (dropdown and pills), the union list, and saved-state behaviour.

### Modified Capabilities

- `item-library-navigation`: item navigation targets the destination that holds
  the item's library.

## Impact

- `mbv-config`: parse, save and defaults for the new keys.
- `mbv-gui`: destination membership, tab frames, the Collection dropdown for
  aggregated destinations, the union projection, launch identity.
- `mbv-tui`: no change, by design.
- `mbv-client-core`: only the Client-neutral intents the GUI needs (a
  per-library album-only music shape, route by the item's own library, the
  item's own library as the navigation target). No tab or tab-count change.
- `CONTEXT.md` (new term), `docs/recipes.md` if a recipe moves.
- No new dependency.
