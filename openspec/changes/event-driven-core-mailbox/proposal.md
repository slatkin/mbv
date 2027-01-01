# Proposal

## Why

The GUI Client's core thread runs a fixed 50 ms polling loop (`CLIENT_IDLE_CADENCE`) over a 21-method trait, `ClientTickHost`, that has one implementer. Most channels on `App` (library, Service setup, Emby WebSocket, Audiobookshelf socket, Snapcast, cast, sessions, feeds) do not wake the thread at all, and `CtrlEvent::StatusOnly` mutates `RemotePlayer`'s status without emitting an event, so every background update waits up to 50 ms while an idle window still wakes 20 times per second to scan ~15 empty channels and rebuild ~11 compared sections plus ungated `Snapcast` and `Reader` sections.

The trait seam also hides which drain landed work: four drains called directly on `App` have no mark site (an open failure in Invariant 32), leaving two sections stale in the window:

- A Snapserver event changes the Snapcast page in Settings, but sets no mark. An open page keeps the old Service state until the next input.
- A reading-progress report changes the Progress fact in the Books Hero, but the reader input sets no mark. The Hero keeps the old progress until something else marks Library.

In addition, `Section::Snapcast` and `Section::Reader` escape ADR 0038 gating (rebuilding on every turn), and the Snapcast screen copies Snapserver data twice per build (`SnapState` to `SnapcastView`, then `SnapcastView` to `GuiSnapcastFrame`).

## What Changes

- **One unified `AppEvent` mailbox on `App`.** `App` owns one `mpsc::Receiver<AppEvent>` and a `deferred_events` queue. Owner links, Emby WebSocket, Audiobookshelf socket, Snapcast worker, Service setup/startup workers, library, search, cast, sessions, feeds, image completions, and Client-only library fetches emit directly into `App`'s mailbox via a lightweight sink (`Fn(T) -> bool + Send + 'static`), using link/generation tags instead of per-slot `mpsc::Receiver`s.
- **Delete polling and relay scaffolding.** Delete `ClientTickHost`, `ClientCore`, `WorkspaceRelayout`, `ClientWaker`, `waking_relay.rs`, `RuntimeChannels`, `CLIENT_IDLE_CADENCE`, `DrainHook`, and dead `App::transport_rx`. Remove unused `sync_visualizer` and `idle_feed` calls from the core loop.
- **Client-agnostic GUI input wake.** `CoreLink` in `mbv-gui` pushes `CoreInput` into a wake-coalesced `Mutex<VecDeque<CoreInput>>` and sends `AppEvent::ClientInput` into `App`'s mailbox. `mbv-client-core` names no Client and no GUI type (ADR 0042).
- **Wake on `CtrlEvent::StatusOnly` without changing the ctrl protocol.** `mbv-remote-player` introduces `RemoteEvent { Player(PlayerEvent), StatusUpdated }` and emits `StatusUpdated` when a `CtrlEvent::StatusOnly` changes the stored status, so volume and playhead drift updates wake the mailbox immediately.
- **Deadline-driven sleeping.** `CoreThread` computes `next_deadline() -> Option<Instant>` across the real client timers (delayed settings save, toast expiry, OPDS KOSync upload debounce, navigation-idle gate, image art-retry, and Emby's 600 s capability refresh) and blocks in `recv_timeout` (or `recv` when idle, or zero wait when deferred events or a restart are pending). Emby's 30 s WebSocket `KeepAlive` moves into `mbv-ws`'s connection loop.
- **One exhaustive mark table and no-op `collect()` skip.** `EventReport` records every `EventOrigin` that landed work. One wildcard-free `marks_for_origin` table in `mbv-gui` maps each origin to the gated sections it can change. Wakeups that only answer `CoreInput::Art` or `CoreInput::Layout`, or that land no event, input, or due deadline, skip `SectionLedger::collect()` entirely.
- **Gate `Section::Snapcast` and `Section::Reader`.** Both join `GATED_SECTIONS` (`Snapcast` adopted after `Library`) and the clean-section audit. A Snapserver event marks `Snapcast` and `Settings`; a reader command marks `Reader` and `Library`. Stream-art retry reads the held slot without rebuilding the frame.
- **Single-copy Snapcast frame.** Delete `SnapcastView` and its three row types from `mbv-client-core`. Move Snapserver label, control, and metadata display rules to `mbv-snapcast/src/display.rs`, and build `GuiSnapcastFrame` directly in `mbv-gui` from `App::snapcast_server()`. `gui_snapcast/commands.rs` stays as it is.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-client`: adds one requirement ensuring Service events, Owner events (including status-only updates), and reader reports update every window section showing the changed content immediately, with no user input and no fixed-interval polling.

## Impact

- `crates/mbv-remote-player`: add `RemoteEvent` and sink-based `connect_endpoint_with_sink` (keeping `connect_follower` intact for `mbv-owner`); emit `RemoteEvent::StatusUpdated` when `CtrlEvent::StatusOnly` changes the stored status.
- `crates/mbv-ctrl`: derive `PartialEq` and `Eq` on `PlayerStatus` (no wire change).
- `crates/mbv-ws`: accept an event sink `Fn(WsEvent) -> bool + Send + 'static` and send Emby's 30 s `KeepAlive` frame inside `run_connection`.
- `crates/mbv-daemon`: pass a sink to `mbv_ws::start` at its two call sites and remove its own 30 s `KeepAlive` timer, which `mbv-ws` now owns.
- `crates/mbv-audiobookshelf`: accept an event sink in `socket::start`.
- `crates/mbv-snapcast`: accept an event sink in `worker::start`; add `src/display.rs` with the Snapserver display rules and move their tests into `tests/display.rs`.
- `crates/mbv-images`: add `ImageCache::next_retry_after(Instant) -> Option<Instant>`.
- `crates/mbv-client-core`: add `app/inbox.rs` (`AppEvent`, `EventOrigin`, `EventReport`, `AppEventSender`, `App::wait_next`, `App::next_deadline`, `App::run_owner_phase`, `App::run_worker_phase`, `App::run_due_deadlines`, `App::finish_step`); migrate Service setup/startup/runtime channels, `pump_owner_until`, and `wait_for_playlist_mutations` onto `App.inbox_rx` + `deferred_events`; delete `client_core.rs`, `waking_relay.rs`, `runtime_channels.rs`, `snapcast_view.rs`, and `transport_rx`; add `App::snapcast_server` and `App::push_event_for_test` seams.
- `crates/mbv-gui`: rewrite `CoreLink` (`Mutex<VecDeque<CoreInput>>` + coalesced `AppEvent::ClientInput`) and `core_thread/step.rs` (replacing `tick_host.rs`); replace `DrainHook` with `marks_for_origin`; skip `collect()` on no-op/`Art`/`Layout` wakeups; gate `Snapcast` and `Reader`; build `GuiSnapcastFrame` directly from `mbv-snapcast` types; add workspace path dependency `mbv-snapcast`.
- Dependencies: `mbv-gui` gains workspace path dependency `mbv-snapcast` (default features, no `test` feature). No third-party dependency changes.
- Docs: Invariant 32, ADR 0038, ADR 0042, ADR 0043, `docs/architecture/gui-client.md`, `docs/recipes.md`, `crates/mbv-gui/AGENTS.md`.
- No ctrl protocol, configuration, or persistence format change.
- Supersedes the unstarted `unify-tick-drains-gate-sections` change. Designed to land ahead of `colocate-service-runtimes`, which relocates Service runtime structs without changing mailbox mechanics. `remove-gui-bridge-mirrors` and `consolidate-opds-reader-lifecycle` stay orthogonal.
