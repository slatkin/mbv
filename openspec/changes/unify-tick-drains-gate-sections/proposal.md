# Proposal

## Why

The GUI Client's tick crosses a 21-method trait, `ClientTickHost`, that has one implementer. Most methods only call one `App` drain and set one mark. The seam hides which drain reported work: four drains that `ClientCore::tick` calls on the `App` directly have no mark site at all, and Invariant 32 records this as an open failure.

Two sections stay stale in the window because of it:

- A Snapserver event changes the Snapcast page in Settings, but the drain sets no mark. An open page keeps the old Service state until the next input.
- A reading-progress report changes the Progress fact in the Books Hero, but the reader input sets no mark. The Hero keeps the old progress until something else marks the Library.

The `Snapcast` and `Reader` sections also escape ADR 0038's gating. The core builds both on each tick, and it copies the Snapserver's groups and streams two times for each build: `SnapState` to `SnapcastView`, then `SnapcastView` to `GuiSnapcastFrame`.

## What Changes

- The core's tick drains report into one `DrainReport`. It names each drain that landed work as a `DrainSource`. No drain can report work without a source.
- `ClientTickHost`, `ClientCore`, and the no-op hooks (search clocks, service request, inline search clock, resize) are deleted. The `App` gives three tick steps, and `CoreThread` calls them in order.
- One exhaustive table in `mbv-gui` maps each `DrainSource` to the sections it can change. It replaces `DrainHook` and the mark call in each hook.
- `Section::Snapcast` and `Section::Reader` become gated sections. The clean-section audit covers them.
- A Snapserver event marks the Snapcast and Settings sections. A reader command marks the Reader and Library sections.
- `SnapcastView` and its three row types are deleted. The GUI builds `GuiSnapcastFrame` directly from the held Snapserver state. The label, control, and metadata rules move to `mbv-snapcast`.

`gui_snapcast/commands.rs` stays as it is. The design gives the reason.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-client`: adds one requirement. A Service event or a reader report updates every section that shows the changed content, with no further input.

## Impact

- `crates/mbv-client-core`: `app/client_core.rs`, `app/client_drains.rs`, new `app/client_tick.rs`, `app/snapcast_view.rs` (deleted), `state/client_reads.rs`, the crate exports, one test seam.
- `crates/mbv-gui`: `core_thread.rs`, `core_thread/tick_host.rs`, `sections.rs`, `sections/marks.rs`, `gui_core.rs`, `gui_core/gui_snapcast.rs`, `gui_core/gui_snapcast/neutral.rs`, the tests and the bench that import `ClientTickHost`.
- `crates/mbv-snapcast`: one new module with the display rules, and their tests.
- Dependencies: `mbv-gui` gains the workspace path dependency `mbv-snapcast`. No third-party dependency changes.
- Docs: Invariant 32, ADR 0038, ADR 0042, ADR 0043, `docs/architecture/gui-client.md`, `docs/recipes.md`, `crates/mbv-gui/AGENTS.md`.
- No ctrl protocol, configuration, or persistence change.

These changes own the parts next to this one, and this change does not touch them:

- `colocate-service-runtimes` owns where `SnapcastRuntime` lives.
- `remove-gui-bridge-mirrors` owns the Settings, Library, and Playlists bridge types.
- `consolidate-opds-reader-lifecycle` owns the reader's state machine. This change owns only when the Reader section builds.

The bodies of `drain_startup_workers` (which now also drains the Filesystem folder read and the collapsed setup lifecycle) and `drain_audiobookshelf_events` are not changed; this change only calls them.
