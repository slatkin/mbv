# Proposal

## Why

The Movies grouped tree copies the Shows tree. Each tree has its own section
type, section row, open-section store, `OpenCollection` handler, and launch
entry save and restore. The two copies must follow the same section-key,
open-seed, and launch-restore rules (invariant 38), and they can drift. The
Movies view mode is also stored twice (a config enum and a GUI enum, joined
by two converters) in Movies-named state. Each new view switch would need a
parallel copy of that state. GitHub issue #1143 records both.

## What Changes

- One accordion-section helper replaces the two copies. It owns the section
  type (the section key, row id, and key-from-row-id trio), the section row
  (`band_row`), the open-section store with its `OpenCollection` handler, and
  the launch entry builder and restore. The Shows and Movies trees keep only
  their own item rows.
- One generic per-destination view-mode store replaces `movies_view_modes`.
  It is keyed by the destination's stable identity and holds the switch
  option key as text, as the header switch frame does. Movies reads and
  writes its Grouped or Flat mode through it.
- The launch file holds one `view_modes` list in place of
  `movies_view_modes`. A launch file that an earlier build wrote still loads:
  its `movies_view_modes` entries read as `view_modes` entries.
- The config enums `GuiLaunchMoviesMode` and `GuiLaunchMoviesViewMode`, the
  two converters, and `launch/movies.rs` are removed. `GuiMoviesViewMode`
  stays as the Movies tree's own reading of its option keys.
- No visible behavior changes. The section row, the open and close rules, the
  launch location of each open section, and the Grouped and Flat switch
  behave as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-client`: adds one requirement. A launch location that an earlier build
  saved with Movies view modes still restores them.

## Impact

- `crates/mbv-config`: `gui_launch_state.rs`, its exports in `lib.rs`, and
  its unit and public-API tests.
- `crates/mbv-gui`: `gui_core/gui_library` (Shows and Movies projections,
  keys, resolvers, find sites, the launch layer), `gui_client_state`,
  `gui_settings/reset.rs`, and their tests.
- Docs: `docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md`.
- No new dependency. The launch file keeps `version` 1 and the saved values
  of `GuiLaunchCollectionTarget` do not change.
