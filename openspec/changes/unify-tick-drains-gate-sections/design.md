# Design

## Context

See `proposal.md` for the motivation. This section states the facts the approach rests on.

`ClientCore::tick(host, now)` calls the drains in a fixed order. Three facts constrain a new shape:

1. **The pending overlay has one slot.** An Owner event can raise the daemon-lost dialog through `App::pending_overlay`. The host takes it immediately after the Owner event. A later drain (`drain_notif_actions`, which can dismiss a confirmation) can replace it.
2. **A restart ends the tick.** When an Owner event asks for a restart, the tick runs no other drain and no input.
3. **The Library build closes screens.** `library::build` runs `ensure_gui_active_destination`, which takes `pending_library_find` and closes the Snapcast, Settings, and Playlists screens. Only a user command or a library event sets `pending_library_find`.

`SectionLedger::collect` builds `snapcast` and `reader` on each tick, before the gated sections. `gui_snapcast_request_stream_art` also runs on each tick with the frame just built. The cache skips a key it holds or fetches, so the repeat is what retries an interrupted or evicted image.

These sources can change the two sections:

| Section | Source | Path |
| --- | --- | --- |
| Snapcast | held Snapserver state, Service state | Snapcast drain, startup drain, Settings command |
| Snapcast | saved host, port, Play here | user command |
| Snapcast | screen open | user command, Library build (fact 3) |
| Reader | open book, start position, serial | library drain (`LibEvent::Opds`), reader command, startup drain, Settings command |
| Reader | reader settings | user command |

This machine's Snapclient id is constant for the process.

## Goals / Non-Goals

**Goals:**

- A drain that lands work always names its source, and the compiler forces a mark row for each source.
- The tick is one straight function that a reader can follow without a trait.
- `Snapcast` and `Reader` build only with a mark, and the audit covers them.
- The Snapserver state is copied one time on its way to the frame.

**Non-Goals:**

- The bodies of the setup and startup drains.
- The place of `SnapcastRuntime` or the reader's state machine.
- The split between `state/shell_reads.rs` and `state/client_reads.rs`. It is a naming question and has no effect on the tick. The new read methods go in `client_reads.rs`.
- A change to the compared sections, the deadline sampler, or the revision rules.
- The group label in Snapcast toasts. It uses the group's name or id, while the screen also falls back to a Snapclient's name. Both stay as they are.

## Decisions

### D1. Delete `ClientTickHost` and `ClientCore`

The trait has one implementer, so it is not a seam. `CoreThread` calls the `App` directly.

After the trait goes, `ClientCore` holds only a clone of the `App`'s `ClientWaker`. `CoreThread::install_waker` calls `App::client_waker().install(..)`. `client_core.rs` keeps `ClientWaker` and `CLIENT_IDLE_CADENCE` and is renamed `client_waker.rs`. `WorkspaceRelayout` has no reader and is deleted. `TickOutcome` moves to `mbv-gui` with `input_received`, `restart_requested`, and `quit_requested`.

The drain order stays in the core, as ADR 0043 requires, because D2 puts it in `App` methods.

*Alternative: keep a trait with three or four methods.* It keeps the indirection and the mark calls in the host. No second Client uses it: the Android Client does not link the client core.

### D2. Three `App` steps

A new module `app/client_tick.rs` holds the order:

```rust
impl App {
    /// Startup workers, Audiobookshelf events, the suspended home link, one Owner event.
    pub fn drain_owner_phase(&mut self, report: &mut DrainReport);
    /// Every other drain, in today's order, through `run_periodic_maintenance`.
    pub fn drain_worker_phase(
        &mut self,
        stores: &mut dyn ClientLibraryStores,
        now: Instant,
        report: &mut DrainReport,
    );
    /// `sync_volume_from_player`, then `advance_idle_feed_rotation`.
    pub fn finish_tick(&mut self);
}
```

`CoreThread` runs one tick in this order:

1. `drain_owner_phase`.
2. The GUI's reactions: start playback-target discovery when the report says Emby started, restore the launch location, send the lifecycle events to the pinned-window sink, and apply the pending overlay request.
3. On a restart request: set the marks and return.
4. `drain_worker_phase`.
5. The GUI's own drains: the Client-only library fetches, then the search results.
6. Restore the launch location, then set the marks from the report.
7. The input phase, with no change except D5's reader row.
8. `finish_tick`.

The GUI's own drains move from the middle of the worker drains to their end. This is safe. Their results install in `GuiClientState`, and the only core drain that reaches that state is the library drain, which still runs before them.

The existing per-event methods (`drain_startup_workers`, `drain_home_event`, `drain_player_event`, `drain_lib_event`, and the others) stay public, because tests drive them one at a time.

*Alternative: one drain call for the whole tick.* Facts 1 and 2 prevent it: the GUI must take the overlay between the Owner event and the worker drains.

### D3. One `DrainReport`

```rust
pub enum DrainSource {
    StartupWorkers, Audiobookshelf, HomeLink, OwnerEvents,
    QueueTransfer, NotifActions, Library, Sessions, Cast, FeedTab, FeedAdd,
    CardImages, Transport, EmbySocket, AudiobookshelfSocket, Snapcast, IdleFeed,
}
```

`DrainReport` holds the landed sources, the `ClientLifecycle` events in arrival order, `emby_started`, and `restart_requested`. Its fields are private, with read methods for the Client. Only `client_tick.rs` writes it. A Client-owned lifecycle event also lands its link's source.

`input_received` is true when the report holds a source. A new drain therefore cannot wake the window without a source, and a new source does not compile until the GUI gives it a mark row.

The core names sources, not sections, because ADR 0042 keeps Client surfaces out of it.

Steps that report nothing today stay unreported: `start_pending_playback_target_refresh`, `drain_image_fetches`, `flush_due_opds_kosync_uploads`, `sync_visualizer`, and `run_periodic_maintenance`. They change no gated source.

*Alternative: a revision counter for each `App` domain.* ADR 0038 rejects revisions inside `App`.

### D4. One mark table

`marks_for_source(DrainSource) -> &'static [Section]` in `sections/marks.rs` replaces `DrainHook` and `marks_for_hook`. It has no wildcard arm.

| Source | Marks |
| --- | --- |
| StartupWorkers, HomeLink | all gated sections |
| Library | Library, Settings, Playlists, Snapcast, Reader |
| Audiobookshelf, OwnerEvents, FeedTab, FeedAdd, EmbySocket, AudiobookshelfSocket, IdleFeed | Library, Settings, Playlists |
| CardImages | Library |
| Snapcast | Snapcast, Settings |
| QueueTransfer, NotifActions, Sessions, Cast, Transport | none |

The rows equal today's rows, except Library and Snapcast. Library adds Reader for `LibEvent::Opds`, and Snapcast for fact 3. Two constants beside the table name the marks of the GUI's own drains: the Client-only fetches mark Library, Settings, and Playlists, and the search results mark Search.

A lifecycle event that reaches only the pinned-window sink now also marks its row. The compare drops the equal builds, so the window receives nothing more.

`client_event_marks` has no caller and is deleted.

### D5. Gate `Snapcast` and `Reader`

Both join `GATED_SECTIONS`, `adopt_marked_gated`, and `audit_clean_gated`. `mark_all_gated` then covers them for each input that marks today.

- **Order.** `adopt_marked_gated` adopts Snapcast after Library, because the Library build can close the screen (fact 3). `audit_clean_gated` keeps the same order.
- **Stream art.** `collect` calls `gui_snapcast_request_stream_art` with the value the Snapcast slot holds, after the gated adopts. It runs on each tick, so the retry behaviour stays, and it builds no frame.
- **Reader input.** `CoreInput::Reader` marks Reader and Library. Library is there for the Progress fact in the Books Hero.

*Alternative: request the art only when the section builds.* An interrupted fetch would then have no retry until the next Snapserver event.

### D6. One copy from `SnapState` to `GuiSnapcastFrame`

`app/snapcast_view.rs` and its four types are deleted. The core gives three reads:

- `App::snapcast_state() -> ServiceState` (as today)
- `App::snapcast_server() -> Option<&SnapServer>`, `None` before the first snapshot and after a loss
- `App::snapcast_this_machine_id() -> &str` (today it returns a clone)

`gui_snapcast/neutral.rs` builds the frame from `ServiceState` and `Option<&SnapServer>`. It keeps the row keys, the connected-only filter, and this machine's mark.

The rules that read Snapserver objects move to a new module `mbv-snapcast/src/display.rs`: `client_label`, `group_label`, `stream_controls`, and `stream_text` (today `metadata_text`). `group_label` takes the `SnapGroup` alone and finds the first connected Snapclient itself. The core's toasts use `client_label` from there.

`mbv-gui` gains `mbv-snapcast = { path = "../mbv-snapcast" }`, a workspace crate, with its `test` feature off. The core already links that crate, so the build gains no new code.

*Alternative: build `GuiSnapcastFrame` in the core.* ADR 0042 and ADR 0043 keep a type that one Client reads in that Client.

*Alternative: put the rules in `mbv-gui`.* The core's toasts also need `client_label`, so there would be two copies.

### D7. Keep `gui_snapcast/commands.rs`

Its `match` maps each `GuiSnapcastCommand` to one `App` intent. It also refuses a command from a stale frame: when the screen is closed, or when the Service is not Ready. The enum is the window's vocabulary and holds commands with no `App` intent (`Toggle`, `Close`, `OpenSetup`). A deletion would move the same `match` and the two gates into `tick.rs`.

### D8. Test ownership

Invariant 14 gives each contract one owner:

| Contract | Owner |
| --- | --- |
| A landed source sends the sections it changed | the case table in `mbv-gui/tests/core_thread/sections.rs`, with new cases |
| A reader report updates the Books Hero | one regression test in the same file |
| A find that a library event lands closes the Snapcast screen in the same step | one regression test in the same file |
| The Snapserver label, control, and metadata rules | `mbv-snapcast/tests/display.rs`, moved from the core |
| The Snapcast frame's rows | `mbv-gui/src/gui_core/tests/gui_snapcast.rs`, with `SnapServer` fixtures |

The mark table gets no test of its own. The audit checks each row that a core-thread test exercises.

One new test seam lands a Snapserver event: `App::land_snapcast_event_for_test(SnapcastEvent)`. It records a worker start, so the event's tag is current, and sends the event on the runtime's channel. It opens no socket.

## Risks / Trade-offs

- [A source of Snapcast or Reader has no mark and the section goes stale] → The table in Context lists each source. The audit panics in any core-thread test that changes one without a mark.
- [The Reader compare reads the book on each mark] → The bytes are behind an `Arc`, and `reader` already compares on each tick today. Gating only lowers the count.
- [The drain order changes by accident in the move] → Task 1.2 copies the sequence line by line, and the existing overlay, pin, launch, and startup tests cover the order that the user can see.
- [Another change edits the same drains at the same time] → This change calls the setup drains by their present names and does not edit their bodies. A rename there changes one call in `client_tick.rs`.
- [A new Service change adds a drain later] → It adds one `DrainSource` variant, and the compiler asks for the mark row.
