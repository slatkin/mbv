# Design

## Context

See proposal.md (Why). Today `main` in `crates/mbv-gui/src/main.rs` runs this order:

1. Owner-action flags, then `focus_attached_gui_window`. Either can end the launch.
2. The app log, the stall watch, the window channel, the launch state, and the panel widths.
3. The configuration load. The launch check `ensure_owner` (commit `cd8c11abd`) refuses the launch when the configuration does not load or no Owner can be found or started.
4. `start_panel_host`. It sets `WAYLAND_SOCKET` with `set_var`. That is sound only while no other thread can read the environment.
5. `create_event_loop`. winit reads `WAYLAND_SOCKET` and removes it.
6. `core_thread::spawn`. The core thread loads the configuration and runs `AttachCampaign::run` over the window channel's receiver. Then it runs the tick loop.
7. `launch`. The window opens and runs until it closes.

The campaign (`crates/mbv-gui/src/attach.rs`) uses the window. It sends `GuiAttachState` in the `attach` section, re-sends it on `Sync`, parks on a dead end until `Close`, and paces the shutting-down wait on `rx.recv_timeout`. It also holds the pinned fact and the video-route fact the window sends before the attach.

`App` is not `Send` (`Box<dyn AudioOutputHandle>`). The `App` that the handshake makes must stay on the thread that made it.

## Goals / Non-Goals

**Goals:**

- No window exists until `attach_owner` returned an `App`.
- One attach path. The campaign's find, start, wait, and attach logic stays the one implementation. Only its window side goes.
- The ordering rules that make the `set_var` calls in `main` sound stay as they are.

**Non-Goals:**

- No visible progress during the wait for an Owner that shuts down (up to `OWNER_WAIT_LIMIT`, 10 s). The user asked for no window until the attach completes.
- No change to the Owner, ctrl, the handshake, or the TUI Client.
- No change to the recovery dialog after an unannounced Owner loss. That happens after the window is open.

## Decisions

### D1. The core thread attaches. `main` waits for the outcome before `launch`

`core_thread::spawn` gets a one-shot `std::sync::mpsc` channel. The core thread loads the configuration, runs the campaign, and sends `Result<(), String>` to `main`: `Ok(())` once it holds an `App`, `Err(text)` on any failure. On `Ok`, it builds `CoreThread` and runs the tick loop, as now. On `Err`, the thread ends. `main` calls `recv()` on that channel after `core_thread::spawn` and before `TimerClock::new` and `launch`. On `Err(text)`, `main` calls `refuse_launch(text)`. That logs, reports, and exits 1. A closed channel means the core thread panicked: `main` calls `refuse_launch` with "the core thread ended before the attach" and does not go through `join_core` first, because `join_core` exits 1 on a panicked thread before any report runs. The thread has already ended, so no join is needed; if one is kept, it calls `handle.join()` directly and ignores the result before the report.

Alternatives:

- *Attach on the main thread, then move the `App` to the core thread.* Rejected: `App` is not `Send`.
- *A throwaway attach before the window, then a second attach on the core thread.* Rejected: with stay-alive off, the Owner can exit when its last Client leaves. The first Client's detach could stop the Owner that the second attach needs.
- *Move the whole attach before `start_panel_host`.* Rejected: the core thread would then run during the `set_var` of `WAYLAND_SOCKET`. Any environment read in the attach (the configuration paths read `XDG_*`) would make that `set_var` unsound.

### D2. The spawn order in `main` does not change. Only a wait is added before `launch`

`start_panel_host` → `create_event_loop` → `core_thread::spawn` → **wait for the attach outcome** → `launch`. Every `set_var` still happens before the core thread exists. The event loop exists during the wait but has no surface, so nothing is visible. A failure exits the process, which drops the event loop and the pinwin proxy.

The `ensure_owner` launch check and `LibraryOwnerSteps` being `pub` (commit `cd8c11abd`) are removed. The core thread's attach covers them. The configuration load in `main` stays: the panel host needs `config.panel` before the core thread exists. Its failure keeps calling `refuse_launch`, so a corrupt configuration never spawns the core thread.

### D3. The campaign returns an outcome and does not use the window

`AttachCampaign` loses `rx`, `sink`, `sent`, `theme_value`, `pinned_fact`, and `video_route_fact`. `run` returns `Result<App, AttachFailure>`, where `AttachFailure` is a crate error type that holds the report text. The project uses custom domain error types and no `thiserror`. Each place that calls `park(state)` today returns `Err` with the same text the state carried: the refusal text, the exclusive-owner text, `STILL_SHUTTING_DOWN`, "failed to start Owner process: …", "single-instance check failed: …", and "failed to attach to Owner process: …". The shutting-down wait paces with `std::thread::sleep(poll_interval)`. The tests keep `set_poll_interval_for_test(Duration::ZERO)`, so no test sleeps. The wait's one deadline (`LibraryOwnerSteps::wait_tick`) stays.

`CampaignEnd::Closed` goes away: no window can close during the attach.

### D4. The window's pre-attach surface is removed

The following go, each with its only users: `GuiAttachState`, the `attach` field of `GuiSectionBatch`, the `attach` slot in `sections.rs` and in `window/sections.rs`, `SentRevisions`, `CoreThread::resume_after_attach`, `apply_pre_attach_pin`, `apply_pre_attach_video_route`, the `AttachScreen` component, `DialogLook::Screen`, `PopupLook::Screen`, `DialogBody::Waiting`, and the CSS rules that only those looks read. The root in `window/app.rs` paints its main content once `connected` holds. Before the first batch, it paints nothing but the root's theme background. The window and the core now begin at the same section revisions, so no revision hand-over is needed.

The window's pin and video-route reports reach an attached core directly, because the core is attached before the window can send them.

### D5. Failure reporting reuses the Owner-action path

`refuse_launch` (from `cd8c11abd`) logs `gui_startup.launch_refused` and calls `report_owner_action_failure`. That writes to stderr when stdin is a terminal and otherwise sends a desktop notification, then exits 1. The attach failure text is reported unchanged. Texts that do not already start with `mbv:` are not given a prefix. This avoids the doubled `mbv: mbv:` that the shared refusal texts would get.

## Risks / Trade-offs

- [A long wait (Owner start or shutdown, up to 10 s) shows nothing on screen] → This is what the user asked for. A `gui.startup.attached` startup mark is logged when the outcome arrives, so a slow launch in `mbv-gui.log` separates attach time from window time.
- [The stall watch samples the main thread while it is blocked on the attach wait] → This is harmless log noise during a slow attach. The new startup mark explains it.
- [The core thread starts Services and ticks before the window drains its channel] → The window channel is unbounded. Batches queue until the window drains them, and the window's mount `Sync` asks for every section again.
- [An Owner request (focus, pin toggle, video route) arrives before the window runs] → It queues on the same unbounded channel, and the window applies it when its drain task starts, as it does for a request that arrives before the first frame today.

## Migration Plan

No data migration. A rollback is a revert of the change's commits.
