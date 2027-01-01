# Design

## Context

See `proposal.md` for motivation. This section states the architectural facts that constrain the design.

1. **One blocking receiver in synchronous Rust.** `mbv-client-core` and `mbv-gui` stay synchronous (`std::sync::mpsc`, no `tokio`, no new third-party crates). A synchronous thread blocks on one `mpsc::Receiver` at a time.
2. **Two synchronous answer pumps inside `App`.**
   - `App::pump_owner_until` (`dispatch/queue/queue_op.rs`) blocks inside a command waiting for a matching Owner answer (`QueueOpResult` or share answer) on a specific `QueueLink`, adopting snapshots inline and deferring unrelated events.
   - `App::wait_for_playlist_mutations` (`dispatch/consume_quit.rs`) blocks on quit waiting for pending Emby playlist-mutation `SessionEvent`s to finish before exit.
3. **The pending overlay has one slot.** An Owner event can raise the owner-lost dialog through `App::pending_overlay`. The GUI Client takes it immediately after the Owner event, before a later notification action can replace it.
4. **A restart ends the step immediately.** When an Owner event returns `PlayerEventFlow::RestartLoop`, the step runs no worker events and no user inputs, and the next step re-reads the landed Owner snapshot immediately without sleeping.
5. **The Library build closes screens.** `library::build` runs `ensure_gui_active_destination`, which takes `pending_library_find` and closes the Snapcast screen, Settings screen, and Playlists screen.
6. **`CtrlEvent::StatusOnly` is silent today.** In `mbv-remote-player`, `apply_ctrl_event` applies `CtrlEvent::StatusOnly(s)` to `Arc<Mutex<PlayerStatus>>` without sending on `event_tx`. `mbv-ctrl::PlayerEvent` is serialized on the ctrl wire protocol (`CtrlEvent::Player(PlayerEvent)`), so a local-only status wake must not change that protocol.
7. **Complete inventory of Client timers.** Across `App` and `GuiCore`:
   - `App::settings_save_at: Option<Instant>` — delayed config flush.
   - `App::toasts` — per-toast `expires: Instant` (at most 5 live toasts).
   - `App::opds_library.uploads` — KOSync upload debounce instant.
   - `App::last_nav_at + NAV_IDLE_DELAY` — navigation-idle gate (only while `!navigation_idle`).
   - `App::images` (`ImageCache::interrupted_fetches`) — earliest art retry instant after the last check.
   - Emby WebSocket `KeepAlive` (30 s) and `register_capabilities` (600 s).
   - `PlayheadAnchor` compares only when a new Owner position sample arrives; once `StatusOnly` wakes the mailbox, it needs no timer.
   - `sync_visualizer` and `idle_feed` are unused in the GUI Client.
8. **Snapcast and Reader change paths.**

| Section | Fact | Path |
| --- | --- | --- |
| Snapcast | held Snapserver state, Service state | Snapcast event, startup/setup completion, Settings command |
| Snapcast | saved host, port, Play here | user command |
| Snapcast | screen open | user command, Library build (fact 5) |
| Reader | open book, start position, serial | library event (`LibEvent::Opds`), reader command, startup/setup completion, Settings command |
| Reader | reader settings | user command |

This machine's Snapclient id is constant for the process.

## Goals / Non-Goals

**Goals:**

- One `mpsc::Receiver<AppEvent>` owned by `App` replaces all per-subsystem receivers, `ClientWaker`, and `waking_relay.rs` (zero relay threads, zero third-party dependencies).
- The core thread sleeps until the next real event or exact computed deadline (`next_deadline() -> Option<Instant>`), eliminating the 50 ms `CLIENT_IDLE_CADENCE` poll.
- Every background event (including a `CtrlEvent::StatusOnly` that changes the status) wakes the core immediately and names its `EventOrigin`; the compiler forces a mark row for every origin.
- No-op wakeups and `CoreInput::Art` / `CoreInput::Layout` wakeups skip `SectionLedger::collect()`.
- `Section::Snapcast` and `Section::Reader` build only with a mark and are covered by the clean-section audit.
- Snapserver state is copied once on its way to `GuiSnapcastFrame`.

**Non-Goals:**

- Gating the remaining ~10 compared sections (`Queue`, `Summary`, `Panel`, `Overlay`, `Playback`, `Footer`, `Status`, `Speaker`, `Toasts`, `Marks`). They now build only when a real event, input, or deadline occurs.
- Changing the ctrl wire protocol (`mbv-ctrl`), configuration format, or persistence format.
- Relocating Service state structs (`colocate-service-runtimes` owns that and sequences after this change).
- Changing `remove-gui-bridge-mirrors` or the internal state machine of `consolidate-opds-reader-lifecycle`.
- Removing the `mbv-visualizer` crate or the `idle_feed` module from the workspace (this change only removes their calls from the core loop).
- Splitting `state/shell_reads.rs` vs `state/client_reads.rs`. New reads go in `state/client_reads.rs`.

## Decisions

### D1. One `AppEvent` mailbox owned by `App`

A new module `crates/mbv-client-core/src/app/inbox.rs` defines:

- **`AppEvent`**: every asynchronous event that can arrive at `App`:
  - `Owner { link: LinkId, event: RemoteEvent }` (active Owner link and suspended home link, distinguished by `LinkId(u64)` so events from a replaced/detached link are ignored)
  - `ServiceSetup(ServiceSetupEvent)` (Emby startup, Emby account name, Audiobookshelf startup/catalog/mark, Subsonic startup, OPDS startup, Filesystem folder read, and `SetupSlot` Save/Test completions & worker-stopped notices — each carrying the `u64` token of the worker start that produced it)
  - `Library(LibEvent)`
  - `ClientLibraryFetch(Box<LibraryFetchEvent>)` (GUI Client-only library fetches; read straight from the mailbox by the step's own drain — `GuiCore::drain_client_event` over `App::take_one_library_fetch_event`, which is `AppInbox::next_client_library_fetch` — with no staging queue on `App`, keeping GUI types out of `mbv-client-core` per ADR 0042)
  - `Search(GlobalSearchResponse)`
  - `Sessions(Box<SessionEvent>)`
  - `Cast(CastEvent)`
  - `NotifAction(String)`
  - `FeedTab { tag: u64, result: Box<FeedTabRefreshResult> }` (tagged with the fetch generation it started in) and `FeedAdd(Box<FeedAddResult>)`
  - `CardImage(String, ImageFetchOutcome)` — the only image variant: the cache fetches a card-image miss starts are spawned by `App::drain_image_fetches`, so no `AppEvent` carries them
  - `EmbyWs { tag: u64, event: WsEvent }`
  - `AudiobookshelfSocket { tag: u64, event: SocketEvent }`
  - `Snapcast { tag: u64, event: SnapcastEvent }`
  - `ClientInput` (unit wake marker sent by the Client when Client-owned input is queued; carries no Client type)
- **`AppInbox`** on `App`: holds `tx: mpsc::Sender<AppEvent>`, `rx: mpsc::Receiver<AppEvent>`, and `deferred: VecDeque<AppEvent>`.
- **`AppEventSender`**: cloneable wrapper around `mpsc::Sender<AppEvent>` exposing `send(&self, event: AppEvent) -> bool` and `wake_client_input(&self) -> bool`. Workers in sibling crates receive a closure sink `impl Fn(T) -> bool + Send + 'static` built from `AppEventSender` (e.g., `move |ev| sender.send(AppEvent::EmbyWs(ev))`). Returning `bool` preserves receiver-closed shutdown detection with no extra channel or relay thread.

**Worker disconnect semantics.** Previously, one-shot setup/startup `Worker<T>` slots detected a panicked worker via `TryRecvError::Disconnected`. Under the shared mailbox, each spawned one-shot worker wraps its task in a tiny drop guard (`CompletionGuard`) that sends `WorkerAnswer::Stopped` if the worker drops without sending an answer, preserving exact disconnect handling without per-worker receivers. The guard also stamps the answer with the token of the worker start that produced it (`WorkerInFlight`), and `take_in_flight_answer` reads only the event carrying the slot's current token. That is what strands a late answer: an answer from a start the App has since replaced carries an older token, so the drain discards it instead of applying it to the state that replaced it, and it never stops the read of a later answer.

**Synchronous pumps.** `App::pump_owner_until` and `App::wait_for_playlist_mutations` first process the events already in `self.inbox.deferred` when the pump starts, in order: the Owner events of the pumped link for the first, the `SessionEvent`s for the second. Each one gets the same handling as an event from the mailbox, and an event the pump does not consume keeps its place in `deferred`. This order is necessary because a step moves ready events to `deferred` before its input phase runs, and `QueueView::adopt` has no check for an older snapshot: a pump that skips `deferred` adopts the answer first, and the next step then replaces it with the older snapshot, so an edited queue returns to its old state. Then the pumps read `self.inbox.rx.recv_timeout(remaining)` until the matching event arrives or the bound expires. Every non-matching `AppEvent` (including `AppEvent::ClientInput` and events for other links/Services) is pushed onto `self.inbox.deferred` so nothing is lost and the next step processes it immediately. A pump also ends on an event that ends the link: `RemoteDisconnected`, `DaemonShutdownAnnounced`, and `GuiWindowAlreadyOpen`, which goes back onto `deferred` so the next step reads it as the refusal it is.

**Deleted items:** `ClientTickHost`, `ClientCore`, `WorkspaceRelayout`, `ClientWaker`, `waking_relay.rs`, `RuntimeChannels`, `CLIENT_IDLE_CADENCE`, and dead `App::transport_rx`. `App::sync_visualizer` and `App::drain_idle_feed` / `App::advance_idle_feed_rotation` are no longer called by the core loop.

*Alternative: `CoreThread` owns `Receiver<CoreEvent>` and passes `&mut dyn EventPump` into `App`.* That would thread a pump parameter through dozens of command-dispatch signatures (`delete_selected`, `create_named_queue`, `try_quit`, etc.). Having `App` own `inbox.rx` keeps both pumps local to `App` and keeps `mbv-client-core` tests self-contained with no relay threads.

*Alternative: add `crossbeam-channel` for `select!`.* Adds a third-party dependency and still requires scanning multiple channels. A single `std::sync::mpsc::Receiver<AppEvent>` needs zero new dependencies.

### D2. `RemoteEvent` in `mbv-remote-player` for `CtrlEvent::StatusOnly`

`crates/mbv-remote-player` adds:

```rust
#[derive(Debug)]
pub enum RemoteEvent {
    Player(PlayerEvent),
    StatusUpdated,
}
```

and `RemotePlayer::connect_endpoint_with_sink(endpoint, claims, emit: impl Fn(RemoteEvent) -> bool + Send + 'static) -> Result<Self, RemotePlayerError>`.

In `connect/events.rs`, `CtrlEvent::StatusOnly(s)` updates `status` as today and emits `RemoteEvent::StatusUpdated` only when the stored status changed. The compare runs after `apply_status_only` restores `current_idx` and `queue_len`. The Owner broadcasts `StatusOnly` on a fixed timer (`daemon_broadcast_ms`, 500 ms by default) also when nothing plays, so an unconditional emit would wake an idle window two times per second. `PlayerStatus` gains derived `PartialEq` and `Eq` in `mbv-ctrl` for the compare; its serialized form does not change. `RemotePlayer::connect_follower` (used by `mbv-owner`) stays unchanged and delegates internally over a channel sink that ignores `StatusUpdated`. `mbv-ctrl::PlayerEvent` and the ctrl wire protocol do not change.

When `App` handles `RemoteEvent::StatusUpdated` for the active link, it records `EventOrigin::OwnerStatus` in `EventReport` (triggering `sync_volume_from_player` and letting `SectionLedger::collect` update playback/playhead if anything changed) without running full `PlayerEvent` dispatch.

*Alternative: add a `StatusUpdated` variant to `mbv-ctrl::PlayerEvent`.* `CtrlEvent::Player(PlayerEvent)` is part of the serialized ctrl wire protocol; keeping `RemoteEvent` inside `mbv-remote-player` avoids any protocol bump.

### D3. Wake-coalesced `CoreLink` in `mbv-gui`

In `mbv-gui`, the shared queue is `CoreInputSender { queue: Arc<Mutex<VecDeque<CoreInput>>>, wake: AppEventSender }` and the core thread's end of it is `CoreInputQueue`, instead of `mpsc::Sender<CoreInput>`. The sender reaches `main` with the attach outcome: `core_thread::spawn` sends `Result<CoreInputSender, AttachFailure>`, `main` blocks for it, and the `CoreLink` the window holds is built over that sender. Dropping the core's `CoreInputQueue` clears the queue, so each later push finds it empty, sends its wake, and reports the failed wake when the `App` is gone. Pushing a `CoreInput`:

1. Locks the `VecDeque`, records `was_empty = queue.is_empty()`, pushes the input, and unlocks.
2. Only if `was_empty` was true, calls `sender.wake_client_input()` (sending `AppEvent::ClientInput`).

If multiple window events arrive before the core thread wakes, only one `AppEvent::ClientInput` enters the mailbox. `CoreThread` drains the `VecDeque` in its input phase, answering `CoreInput::Art` immediately without setting any change flag.

*Alternative: send `Box<dyn Any + Send>` into `AppEvent`.* Loses type safety and adds per-input heap allocation. A shared `Mutex<VecDeque<CoreInput>>` + unit wake variant is type-safe, zero-allocation per wake, and keeps `mbv-client-core` completely Client-agnostic (ADR 0042).

### D4. Deadline-driven sleep (`next_deadline`) and WS KeepAlive move

`mbv-ws::start` accepts `emit: impl Fn(WsEvent) -> bool + Send + 'static` and sends Emby's 30 s `{"MessageType":"KeepAlive"}` text frame inside `run_connection` alongside its existing 20 s `PING_INTERVAL`. `App::run_periodic_maintenance` no longer sends WS keepalives. `mbv-daemon` uses the same connection loop, so its own 30 s timer (`DaemonLoop::tick`, `last_keepalive`) is removed too; otherwise the daemon would send each `KeepAlive` twice. The one `KeepAlive` that `reconciliation.rs` sends immediately after it starts a new socket stays, and so does the daemon's 600 s capability refresh.

`App::next_deadline(&self) -> Option<Instant>` takes no `now`: every query it reads reports the instant its timer is armed at, and a passed instant stays reported until `run_due_deadlines` handles it, so the caller never sleeps on work it holds. It returns the minimum of:

1. `self.settings_save_at`
2. `self.toasts.next_expiry()` (no argument)
3. `self.opds_library.uploads.next_due()` (no argument), only while `self.opds_runtime.gate.committed` is present. With no client, the flush puts the upload back as due immediately (`requeue`), so an armed deadline would make the thread loop with no sleep. The OPDS startup or setup completion wakes the thread, and that step sends the waiting upload
4. `self.navigation_idle_deadline()`: `Some(self.last_nav_at + NAV_IDLE_DELAY)` until a due-deadline pass has reported this opening (`navigation_idle_reported`), then `None`
5. `self.images.next_retry_after(self.last_art_retry_checked)` (via new `ImageCache::next_retry_after(Instant) -> Option<Instant>` in `mbv-images`)
6. `self.capability_deadline()`: `Some(self.last_capabilities + Duration::from_secs(600))` while `self.ws_send_tx.is_some()`

`CoreThread::wait_for_work` runs:

1. If `app.has_deferred_events()` or the input queue is non-empty or `self.pending_restart`: return immediately (no sleep).
2. Else compute `deadline = self.core.app().next_deadline()` (in step tests, a test flag overrides with immediate non-blocking `try_recv`).
3. If `Some(at)`: `app.wait_until(at)` (`rx.recv_timeout(at.saturating_duration_since(now))`), pushing any received `AppEvent` onto `deferred`.
4. If `None`: `app.wait_blocking()` (`rx.recv()`), pushing the received `AppEvent` onto `deferred`.

Because `wait_for_work` blocks on `inbox.rx` with exact deadlines, an idle window with no armed toast/save/debounce/retry and no Emby WS wakes **0 times/second** (and with Emby WS connected, at most once every 10 minutes for `register_capabilities`).

*Alternative: move `register_capabilities` into `mbv-ws` too.* That would make `mbv-ws` depend on `mbv-emby`. Keeping one 10-minute deadline in `App::next_deadline` preserves crate boundaries at negligible cost (1 wakeup / 600 s).

### D5. Explicit step phases, `EventOrigin`, and `EventReport`

`App` exposes four phase methods in `app/inbox.rs` (preserving exact causal order and facts 3–4):

```rust
pub enum EventOrigin {
    StartupWorkers,
    AudiobookshelfSetup,
    HomeLink,
    OwnerEvent,
    OwnerStatus,
    QueueTransfer,
    NotifActions,
    Library,
    ClientLibraryFetch,
    Search,
    Sessions,
    Cast,
    FeedTab,
    FeedAdd,
    CardImages,
    EmbySocket,
    AudiobookshelfSocket,
    Snapcast,
}
```

1. **`App::collect_ready_events(&mut self)`**: moves every immediately available event from `inbox.rx` (`try_recv`) to the back of `inbox.deferred` in arrival order, and drops each `ClientInput` wake: the input phase reads the Client's queue in full. A step never partitions the streams here; each phase's take-by-kind reader keeps one kind's order.
2. **`App::run_owner_phase(&mut self, report: &mut EventReport)`**: processes all ready `ServiceSetup` completions, all ready suspended-home-link `Owner` events, and **one** active-link `Owner` event (leaving any second queued active-link Owner event in `deferred` for the immediate next step, matching today's one-Owner-event-per-step rule). It then sweeps the Owner events no read delivers: each `StatusUpdated`, and every event of a link outside the kept set — the active link and the suspended home link — which is what discards an open transfer-probe link's events instead of leaving them to keep the loop awake. The sweep records `EventOrigin::OwnerStatus` when the active link's status landed.
3. **GUI reactions after Owner phase**: start playback-target discovery if `report.emby_started()`, restore launch location, forward `report.lifecycle_events()` to `pin_toggle`, and apply `pending_overlay` (fact 3).
4. **Restart short-circuit (fact 4)**: if `report.restart_requested()`, apply marks from `report`, set `self.pending_restart = true`, and return (skipping `send_sections` and skipping sleep on the next step).
5. **`App::run_worker_phase(&mut self, stores: &mut dyn ClientLibraryStores, report: &mut EventReport)`**: runs `settle_pending_queue_transfer`, then dispatches every queued non-Owner `AppEvent` in deterministic order (`NotifActions`, `Library` through `stores`, `Sessions`, `Cast`, `FeedTab`, `FeedAdd`, `CardImages`, `EmbySocket`, `AudiobookshelfSocket`, `Snapcast`), plus `start_pending_playback_target_refresh`, and starts the card-image fetches the completed ones queued (`App::drain_image_fetches`, which records no origin: the work it starts reaches no gated section). `ClientLibraryFetch` and `Search` are not read here.
6. **GUI Client-only drains**: read `ClientLibraryFetch` events straight from the mailbox into `GuiClientState` (`GuiCore::drain_client_event`, which records `EventOrigin::ClientLibraryFetch`) and `Search` answers into the GUI search store (`GuiCore::drain_gui_search_results`, which records `EventOrigin::Search`), restore launch location, and apply marks from `report`.
7. **Due deadlines (`App::run_due_deadlines(&mut self, now: Instant) -> DeadlineReport`)**: flushes `settings_save_at`, expires toasts (reporting `toast_expired`), flushes due OPDS KOSync uploads, runs `sync_window_video_route_offer` and 600 s `register_capabilities`.
8. **Input phase**: drains `CoreInput`s from `CoreLink`'s `VecDeque`. Answers `CoreInput::Art` immediately (setting no `changed` flag and no mark). Applies `CoreInput::Layout` (setting no `changed` flag and no mark). Dispatches all other inputs, marking gated sections (with `CoreInput::Reader` marking `Reader` and `Library`).
9. **`App::finish_step(&mut self, report: &EventReport, input_ran: bool)`**: runs `sync_volume_from_player` when `input_ran`, or when `OwnerEvent` or `OwnerStatus` landed.
10. **Conditional `SectionLedger::collect()`**: runs `sync_queue_surface()` and `collect()` **only if** at least one `EventOrigin` landed, a non-`Art`/non-`Layout` input ran, a deadline fired (`toast_expired`, navigation-idle opened, or art-retry due), or `CoreInput::Sync` requested a snapshot. Pure `Art` or `Layout` wakeups skip `collect()` completely.

`TickOutcome` is renamed `StepOutcome` and lives in `mbv-gui` with `state_changed`, `restart_requested`, and `quit_requested`.

### D6. One exhaustive mark table (`marks_for_origin`)

`marks_for_origin(EventOrigin) -> &'static [Section]` in `crates/mbv-gui/src/sections/marks.rs` replaces `DrainHook`, `marks_for_hook`, and unused `client_event_marks`. No wildcard arm.

| Origin | Marks |
| --- | --- |
| `StartupWorkers`, `HomeLink` | all gated sections |
| `Library` | `Library`, `Settings`, `Playlists`, `Snapcast`, `Reader` |
| `ClientLibraryFetch`, `AudiobookshelfSetup`, `OwnerEvent`, `FeedTab`, `FeedAdd`, `EmbySocket`, `AudiobookshelfSocket` | `Library`, `Settings`, `Playlists` |
| `Search` | `Search` |
| `CardImages` | `Library` |
| `Snapcast` | `Snapcast`, `Settings` |
| `OwnerStatus`, `QueueTransfer`, `NotifActions`, `Sessions`, `Cast` | none |

`Library` marks `Reader` (for `LibEvent::Opds`) and `Snapcast` (for fact 5). A Client-owned lifecycle event also records its link's origin; equal section builds are dropped by compare so the window receives nothing extra.

### D7. Gate `Section::Snapcast` and `Section::Reader`

Both join `GATED_SECTIONS`, `adopt_marked_gated`, and `audit_clean_gated`. `mark_all_gated` covers them for every input that marks today.

- **Order.** `adopt_marked_gated` adopts `Snapcast` **after** `Library`, because `library::build` can close the Snapcast screen (fact 5). `audit_clean_gated` keeps the same order.
- **Stream art.** `collect` calls `gui_snapcast_request_stream_art` with the value held in the `Snapcast` slot after gated adopts, preserving retry on evicted/interrupted images without rebuilding the frame.
- **Reader input.** `CoreInput::Reader` marks `Reader` and `Library` (fixing the stale Progress fact in the Books Hero).

### D8. Single-copy Snapcast frame and `gui_snapcast/commands.rs`

`app/snapcast_view.rs` and its four view types are deleted. `App` exposes in `state/client_reads.rs`:

- `App::snapcast_state() -> ServiceState`
- `App::snapcast_server() -> Option<&SnapServer>` (`None` before first snapshot and after a loss)
- `App::snapcast_this_machine_id() -> &str`

`crates/mbv-snapcast/src/display.rs` owns `client_label`, `group_label` (taking `&SnapGroup` and finding the first connected Snapclient), `stream_controls`, and `stream_text`. Core toasts import `client_label` from `mbv-snapcast`.

`crates/mbv-gui/Cargo.toml` adds workspace path dependency `mbv-snapcast = { path = "../mbv-snapcast" }` (default features, `test` feature off; no third-party dependency changes). `gui_snapcast/neutral.rs` builds `GuiSnapcastFrame` directly from `ServiceState` and `Option<&SnapServer>`, keeping row keys, connected-only filtering, and this machine's mark.

`gui_snapcast/commands.rs` stays as it is: it owns the window's command vocabulary (`Toggle`, `Close`, `OpenSetup`) and stale-frame refusal guards (screen closed or Service not Ready).

### D9. Test ownership and test seams

Per Invariant 14, each contract has one owner:

| Contract | Owner |
| --- | --- |
| `RemoteEvent::StatusUpdated` emitted on a `CtrlEvent::StatusOnly` that changes the stored status, and not on an equal one | `crates/mbv-remote-player/tests/` (or unit test beside `connect/events.rs`) |
| `mbv-ws` sends 30 s `KeepAlive` on its own loop and exits cleanly when sink returns `false` | `crates/mbv-ws/src/lib.rs` tests |
| `App::next_deadline` picks earliest armed timer, and returns `None` when idle and when an upload waits with no OPDS client | `crates/mbv-client-core` unit test for `inbox.rs` |
| `pump_owner_until` defers unrelated `AppEvent`s (including `ClientInput`) onto `deferred`, and adopts an older deferred snapshot before the answer | `crates/mbv-client-core` queue-op test |
| `CoreLink` coalesces multiple queued inputs into one `ClientInput` wake, and `Art`/`Layout` skip `collect()` | `crates/mbv-gui/tests/core_thread/sections.rs` |
| A landed origin sends the sections it changed (including `Snapcast` Ready → `Settings` + `Snapcast`, opened book → `Reader`, `OwnerStatus` → playback/playhead) | case table in `crates/mbv-gui/tests/core_thread/sections.rs` |
| A reader progress report updates the Books Hero | regression test in `crates/mbv-gui/tests/core_thread/sections.rs` |
| A library find event closes the open Snapcast screen in the same batch | regression test in `crates/mbv-gui/tests/core_thread/sections.rs` |
| Snapserver label, control, and metadata display rules | `crates/mbv-snapcast/tests/display.rs` (moved from core) |
| Snapcast frame rows built directly from `SnapServer` | `crates/mbv-gui/src/gui_core/tests/gui_snapcast.rs` |

Test seams behind `cfg(any(test, feature = "test"))` and `#[doc(hidden)]`:
- `App::push_event_for_test(&self, event: AppEvent)` (or typed wrappers like `App::land_snapcast_event_for_test(SnapcastEvent)` and `App::land_owner_status_for_test()`) inject directly into `App.inbox.tx` on the same thread, opening no sockets and needing no sleeps.
- `CoreThread::set_nonblocking_wait_for_test(true)` replaces `idle_cadence = Duration::ZERO` so headless `step()` tests never block when the mailbox is empty.

## Risks / Trade-offs

- [A background worker forgets to emit into `App.inbox.tx` or drops silently without `CompletionGuard`] → Every per-subsystem `mpsc::Receiver` is deleted at compile time, so a worker cannot compile without sending to `App.inbox.tx`; one-shot setup/startup helpers wrap spawns in `CompletionGuard` centrally.
- [A missed timer in `App::next_deadline` causes a time-based update to wait for the next event] → All 6 timers are enumerated in Context (item 7) and covered by unit tests on `next_deadline`; `DeadlineMarks` and `ToastList` expose explicit `next_*` queries rather than relying on polling.
- [Skipping `collect()` when nothing changed hides a missed mark or a silent `App` mutation in tests] → Tests that run with `set_section_audit_for_test(true)` still audit whenever `collect()` runs, and test helpers seed through `App`'s event seams (Invariant 32). `CoreInput::Art` and `CoreInput::Layout` are explicitly verified to change no section.
- [A source of `Snapcast` or `Reader` misses a mark] → The audit panics in any core-thread test that changes one without a mark; every path is listed in Context (item 8).
- [Event ordering regresses during migration from per-channel loops to the single mailbox] → `run_owner_phase` and `run_worker_phase` preserve today's exact phase precedence (Owner overlay + restart short-circuit before workers; Library before `ClientLibraryFetch` and `Search`; `Library` before `Snapcast` adoption).
- [Merge overlap with active change `colocate-service-runtimes`] → This change lands first on `main`; `colocate-service-runtimes` then relocates the simpler, receiver-free Service structs cleanly.
