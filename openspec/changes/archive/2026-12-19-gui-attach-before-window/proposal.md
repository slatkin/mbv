# Proposal

## Why

The GUI Client opens its window before it attaches to the Owner process. When the attach cannot finish, the window stays on "Attaching to the Owner process" or on a dead-end text, and the user has a window that does nothing. On 2026-12-19 a corrupt `config.toml` stopped the core thread before the attach. The window showed "Attaching to the Owner process" and no Owner process started. Commit `cd8c11abd` added a launch check before the window: the configuration loads, and an Owner is found or started. The attach handshake still runs after the window opens, so an exclusive Owner, an Owner that shuts down, a wire-identity mismatch, or a failed attach still leaves a window that cannot work. The GUI Client must open its window only after the attach succeeds.

## What Changes

- The GUI Client completes the whole Owner attach before it opens a window: it loads the configuration, finds or starts the Owner process, waits for an Owner that shuts down, and completes the handshake. Only then does the window open.
- When the attach cannot complete, the launch opens no window. It reports the reason (stderr when stdin is a terminal, else a desktop notification) and exits with status 1. This includes a configuration that does not load, an Owner that does not start, an Owner that refuses connections, an exclusive Owner, a wire-identity mismatch, an Owner that is still shutting down at the wait's deadline, and any other attach error.
- The wait for an Owner that shuts down happens before the window opens. Nothing shows during that wait.
- **BREAKING** (GUI behaviour): the window's pre-attach screen goes away: the "Attaching to the Owner process" waiting state, the two refusal texts, and the attach-failed text no longer paint in a window. Before the window's first update arrives, the window paints only its theme background.
- **BREAKING** (spec): the scenario "The Owner process is from a different build" (the window offers Restart and Quit) is replaced. The code never built that dialog. A wire-identity mismatch now ends the launch with its text.
- The launch check `attach::ensure_owner` from commit `cd8c11abd` is removed: the attach before the window does its work.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `gui-client`: a new requirement, "The GUI Client opens its window only after the attach completes", holds the rule and its failure scenarios. In "The GUI Client attaches to the Owner process as a Client", the exclusive-Owner and different-build scenarios now open no window. "A window that opens receives every section" drops the pre-attach answer, and its waiting-state scenario now says no window content mounts during the attach.

## Impact

- `crates/mbv-gui/src/main.rs`: the launch waits for the core thread's attach outcome before it launches the window. It reports a failure and exits 1.
- `crates/mbv-gui/src/core_thread.rs`: the core thread loads the configuration and runs the attach before the window exists. It sends the outcome to `main` on a one-shot channel, then runs the tick loop.
- `crates/mbv-gui/src/attach.rs`: the campaign no longer reads the window channel or sends sections. It returns an `App` or the failure text. The waiting state, the parked state, the pinned fact, and the video-route fact go away.
- Removed: `GuiAttachState`, the `attach` section (`bridge/sections.rs`, `sections.rs`, `window/sections.rs`), `SentRevisions.attach`, the `AttachScreen` component, and `DialogLook::Screen` when nothing else uses it.
- Tests: `crates/mbv-gui/tests/attach.rs` is rewritten for the outcome-returning campaign. The paint case `attach_failed` in `window/app/tests/paint.rs` is removed.
- Docs: `docs/architecture/gui-client.md` ("The launch check and the attach states"), `crates/mbv-gui/AGENTS.md`.
- No change to the Owner, ctrl, or the TUI Client.
