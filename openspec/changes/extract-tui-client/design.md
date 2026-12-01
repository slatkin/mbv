# Design

## Context

See `proposal.md` for the motivation. Four facts shape the approach.

1. The cut line sits at four crates. `mbv-tui`, `mbv-components`, `mbv-render`, and `mbv-tui-support`
   are depended on by no crate outside that family. About 77,000 lines and 320 files leave.
2. `mbv-surfaces`, `mbv-ui-model`, and `mbv-ui-msg` are depended on by `mbv-client-core` and
   `mbv-gui`, so they stay. Many of their items have no reader outside the TUI family (census in D1).
3. The TUI reaches about twenty crates of this repository: the core, the Services, the player, ctrl,
   queue, images, keybinds, `mbv-desktop`, `mbv-visualizer`, and `mbv-daemon`. It is not a client of
   `mbv-core` alone.
4. The Owner no longer launches the TUI: `add-gui-pin-window` (PR 1089) removed the TUI Pin swap.
   `mbv-owner` holds only `mbv` and starts it for Open and, as `mbv --pin`, for the Tray's Pin with
   no GUI window attached: one launch slot, one admission token, one 10 second deadline. What is
   left of the TUI in the Owner is the pinned TUI panel branch of the pinned toggle and the retired
   Pin swap wire vocabulary.

The `.deb` metadata (`[package.metadata.deb]`) lives in `crates/mbv-tui/Cargo.toml`, and the release
workflow runs `cargo deb -p mbv-tui`. It must move before the crate leaves.

## Goals / Non-Goals

**Goals:**
- This repository builds, tests, lints, and packages with no TUI crate and no terminal UI dependency.
- The TUI repository builds against a pinned revision of this repository, with its history.
- Every spec that survives describes the GUI-era product. No spec names a program this repository does
  not ship.

**Non-Goals:**
- Keeping the parked TUI working against a newer Owner. It updates its pin.
- Reshaping `mbv-surfaces`, `mbv-ui-model`, `mbv-ui-msg`, or `mbv-client-core` around the GUI. That is a
  later change, fed by the census in D1.
- Publishing the TUI repository or packaging it.
- Any change to `add-gui-pin-window`. It is on `main`.

## Decisions

### D1. The cut line is the four crates; the shared crates stay whole

The four crates move. `mbv-client-core`, `mbv-surfaces`, `mbv-ui-model`, and `mbv-ui-msg` stay with every
item they hold today. Pruning them is item-level surgery that the compiler cannot guide, because an
unused `pub` item in a library crate raises no warning. Keeping them whole also keeps the parked TUI
buildable against later revisions of this repository for longer.

A census run now found these items with no reader in `mbv-client-core`, `mbv-gui`, `mbv-surfaces`,
`mbv-owner`, `mbvd`, `mbv-daemon`, `mbv-images`, or `mbv-desktop`. It is the input to the later change,
and it is not a task here.
- `mbv-ui-msg` (15): `AlbumCursorKind`, `AudiobookshelfBookIntent`, `AudiobookshelfBookMove`,
  `ConfirmIntent`, `ContextMenuIntent`, `FeedsManageIntent`, `HomeRequest`, `PlaylistsTarget`,
  `PodcastEpisodeIntent`, `SavePlaylistIntent`, `SettingsIntent`, `TerminalObserverEvent`,
  `TvTreeTarget`, `TwitchUrlIntent`, `UserEvent`.
- `mbv-surfaces` (about 30): the hit map, list capacity, `Viewported`, `RowFlow`, the pointer gesture
  state, the mark-selection types, the breakpoint types, and the status-bar and queue frame reports.
- `mbv-ui-model` (about 60): the zebra helpers, the multi-select and library-route popup models, the
  feed form, the grouped-album catalog, the age-group and letter-bucket helpers, the `fmt_*` list
  formatters, and the panel image paint types.

Alternative: prune now. Rejected: it grows this change by a second, riskier refactor for items that
cost nothing to carry.

### D2. The TUI repository is a local checkout, built from this history

The new repository is `~/Dev/mbv-tui`. A fresh clone of this repository is filtered with
`git filter-repo --path crates/mbv-tui --path crates/mbv-components --path crates/mbv-render --path
crates/mbv-tui-support` so the four crates keep their history. If `git filter-repo` is not installed,
the crates are copied in one import commit whose message names the source commit. The workspace holds
the four crates, its own `[workspace.lints]` copy, `rust-toolchain.toml`, `rustfmt.toml`,
`clippy.toml`, a Makefile with `checks`, `format`, `test`, and `build`, and the moved docs. The removed
TUI-only specs land under `docs/specs/` as frozen reference. Publishing to GitHub is out of scope,
because it is an outward-facing act that the user does.

Every crate of this repository that the TUI uses is a git dependency with `rev` set to one commit: the
`main` commit recorded when the repository is created, which still holds the four crates and the Pin
swap code they build against. That commit stays on `main` for good, and every removal commit follows
it. The order of the tasks keeps it so: the TUI repository is created first, the four crates leave
second, and the Pin swap code leaves the shared crates last, so the TUI never has to be edited to
compile. The TUI repository bumps `rev` when it chooses to, and pays the breaking-change cost then.

Alternative: path dependencies on `~/Dev/mbv`. Rejected: they tie the parked app to a moving
checkout, which is the cost this change removes.

### D3. A Client has no CLI in this repository

`-q`, `--pin`, `--toggle`, `--swap-panel`, `--open`, `--in-panel`, `--help`, and `--version` belong to
the TUI repository. Its `-q` calls `mbv_daemon::signal_owner` and `mbv_config::owner_lock_path`, both
of which stay here. `mbv` and `mbv-owner` gain no flag. The Owner keeps accepting an Owner-action
connection for `open` through `run_local_owner_action`, so the TUI's `--open` can work.

### D4. The Owner keeps the window launches and names them for the window

`add-gui-pin-window` already reduced `crates/mbv-daemon/src/event_loop/pin_swap.rs` to the window
launch: the launch slot, the one-shot token, the admission exception, the 10 second deadline, the
Tray's Pin and Unpin of an attached GUI window, and the `Open` and `OpenPinned` launches. This change
renames it for what it does: the file becomes `window_launch.rs`, `PinSwapState` becomes
`WindowLaunchState`, `SwapDirection` becomes `WindowLaunch` (values `Open` and `OpenPinned`),
`SwapCommandHook` becomes `WindowLaunchHook`, `PendingSwapToken` becomes `PendingLaunchToken`, and
`DaemonEvent::PinSwapChildExited` becomes `WindowLaunchChildExited`. The log names (`daemon.pin_swap.*`)
become `daemon.window_launch.*`. No behavior changes.

The wire names stay: `swap_token`, `MBV_SWAP_TOKEN`, `open-terminal`, and `swap-panel`. The launched
window still presents the token, and the Tray still sends the action. A rename adds wire churn with
no behavior change. Their doc comments say what they do now.

`TogglePanelHook` and the `toggle_panel` runtime hook go, with `PinnedSurfaceTarget::Panel`: the
pinned toggle then targets only a pinned GUI window. `mbv-owner` drops its `toggle_panel` use and
names `launch_swap_command` for the window launch.

### D5. The Tray keeps its GUI window items and loses the TUI panel

The Tray keeps Open, Pin and Unpin, Show/Hide, the left click, Quit, and transport, because
`add-gui-pin-window` made them act on the pinned GUI window. `TransportCommand::TogglePanel` stays:
the left click and Show/Hide send it. `PinnedSurfaceState::Panel` and its **Show/Hide** label go, so
the item reads only **Show** or **Hide**. `mbv_desktop::launch` drops `toggle_panel`,
`terminal_prefix`, and the pinwin panel request code where no GUI reader remains. `detach`,
`launch_exe`, and `notify` stay.

### D6. The ctrl protocol bumps to v11 and removes Pin swap

Removed from the wire: `CtrlEvent::SwapPrepare`, `CtrlEvent::SwapQuit`, `PlayerEvent::SwapPrepare`,
`PlayerEvent::SwapQuit`, `CtrlCmd::SwapPrepared`, and the `CTRL_CAP_PIN_SWAP` and
`CTRL_CAP_PINNED_SURFACE` capabilities with `ClientHello::with_pinned_surface` and
`supports_pinned_surface`. The `OwnerAction` CLI helpers (`cli_flag`, `help`, `from_cli_flag`, `ALL`)
go, because only `mbv-tui` reads them.

Kept on the wire, because the GUI pin window uses them: `OwnerAction::Open` (`open-terminal`),
`OwnerAction::SwapPanel` (`swap-panel`, the Tray's Pin and Unpin), `OwnerAction::TogglePanel`
(`toggle-panel`, `mbv --toggle`), `CTRL_CAP_OWNER_ACTION`, `CTRL_CAP_PINNED_WINDOW`,
`CtrlCmd::ReportPinnedWindow`, `CtrlEvent::TogglePinnedWindow` and `SetPinnedWindow` with their
`PlayerEvent` twins, and `TransportCommand::TogglePanel`. Their doc comments drop the TUI wording. `protocol/ctrl/v11/` opens with regenerated schemas and fixtures, and `protocol/ctrl/v10/` stays
unchanged as the record. The user approved the bump on 2026-11-29 ("remove it"); the repository rule
requires explicit approval.

A v10 TUI is rejected by a v11 Owner at the handshake, which already rejects every other version.

### D7. The core loses the pinned-panel code the TUI alone reads

`mbv-client-core` drops the pinwin argument builders and reserve modes (`pin.rs`), the pinned request
seam (`state/pinned_request.rs`), `claim_panel_identity`, `claimed_socket`, `is_pinned` and the
pinned Hello claim (`with_pinned_surface`), and the pinned-view collapse inside the collapse-after-play
call. (`claim_pin_swap_participant` and the Pin swap Hello claim are already gone.) The call itself stays,
reduced to the `user_play_epoch` increment that `add-gui-pin-window` adds to it, because the GUI pin
window's play-collapse reads that counter. It keeps the open token claim (`claim_swap_token` and
`swap_token`), which the GUI calls at startup, in a smaller module. Removing a `pub` item breaks the
compile of every reader, so the compiler lists the readers once the delete is done. Where a GUI
reader appears, the item stays and the task notes why.

### D8. Configuration loses four keys and keeps the file

`PanelConfig` drops `width`, `width_expanded`, and `pin_terminal` (`add-gui-pin-window` already
dropped `terminal`). The save path edits the parsed TOML document and writes only keys it owns, so
the four TUI keys, `terminal` included, stay in a user's file untouched. A
test pins that. `[panel]` `side`, `reserve`, the gutters, and the accent stay for the GUI pin window.
The TUI launch state file and its loader (`TuiLaunchState`, `load_tui_launch_state`,
`save_tui_launch_state`) go. Its GUI twin (`GuiLaunchState`) stays. The `[keys]` registry in
`mbv-keybinds` stays whole, so no key action is removed or ignored.

### D9. Packaging moves to the GUI crate

`[package.metadata.deb]` moves from `crates/mbv-tui/Cargo.toml` to `crates/mbv-gui/Cargo.toml` with the
asset list minus `mbv-tui`. The workflow runs `cargo deb -p mbv-gui`, and its checks drop the
`/usr/bin/mbv-tui` assertion. The tarball step, `PKGBUILD`, `PKGBUILD-git`, and the Makefile install
and uninstall targets drop `mbv-tui`. `PKGBUILD` drops the `pinwin` optdepend. The unsafe audit comment
block in `build.yml` drops the `mbv-tui` entries. The `make run`, `build`, and `build-release` targets
build `mbv-owner` and `mbv-gui` only.

### D10. Specs and docs follow the code in the same change

Whole-capability removals are REMOVED deltas that list every requirement with a Reason and a Migration
that names the TUI repository. Mixed capabilities are MODIFIED deltas with the full new text.
`CONTEXT.md` drops or rewrites the TUI Client, Pin swap, Pinned panel, Pin terminal, Panel gutter,
Panel mode, Pinned launch, and TUI launch state terms. Its remaining Client terms say the GUI Client.
The deltas already in `specs/` cover the capabilities that this change's code removals touch directly,
and the whole-capability removals that are plainly terminal presentation. D11 covers the rest. A new
ADR, `0046-the-tui-client-lives-in-its-own-repository`, records the decision and the reason, and
amends the Clients rule of ADR 0043 by pointer only. ADRs 0042 to 0044 keep their text, as history.

### D11. The remaining specs follow one sweep rule

About 60 more capabilities name the TUI as a Client or describe a terminal presentation. A read-only
classification of them is in `spec-sweep.md`. Its many UNSURE entries share one decision rule, so the
sweep needs no user decision. For each requirement:

1. The code that satisfies it lives in `mbv-client-core`, `mbv-surfaces`, `mbv-ui-model`, `mbv-theme`,
   or a Service or player crate, and `mbv-gui` reaches it (search `crates/mbv-gui/src` for the named
   item). The requirement stays. Words that name the TUI, a terminal, a pill, a key chord, or a
   program become Client wording through a MODIFIED delta.
2. Only the four removed crates satisfied it, and `gui-client` or another GUI spec does not state it.
   A REMOVED delta removes it.
3. If the search leaves doubt, the requirement stays and is reworded. A wrong keep costs a stale
   sentence. A wrong removal erases a rule.

A MODIFIED delta keeps every scenario name of the old block, because the validator refuses a block
that drops one. A requirement that must lose a scenario is removed and added again under a new name, as
the deltas for `owner-program` and `daemon-lifecycle` do.

## Risks / Trade-offs

- [The shared crates keep TUI-shaped items] -> The census in D1 names them, and the next change
  reshapes them. The cost is a few thousand lines of dead `pub` code.
- [The TUI repository fails to build from the pinned revision] -> The first task builds it in its own
  directory with `make checks` and `make test` before the TUI leaves this repository.
- [A user config keeps TUI-only keys] -> The save path keeps them, and a test pins it, so the parked
  TUI still reads them.
- [A v10 TUI cannot attach to a v11 Owner] -> Accepted. The TUI updates its pin when it wants to run
  against a new Owner.
- [`openspec/specs/` lacks the GUI pin rules] -> `add-gui-pin-window` was deleted without a sync.
  The `local-daemon-tray`, `owner-actions`, and `pinned-launch` deltas state the GUI pin rules that
  a removed TUI rule would otherwise leave unstated.
- [The removed specs lose their only copy] -> They stay in this repository's git history and in the
  TUI repository's `docs/specs/`.

## Migration Plan

1. Create and verify the TUI repository from the pinned revision.
2. Remove the four crates.
3. Remove the Pin swap and pinned-panel code from the Owner, the daemon, ctrl, and the core,
   regenerate the protocol at v11, and remove the TUI launch state and the TUI config keys.
4. Move packaging, and update CI and the Makefile.
5. Apply the spec deltas and the doc changes, and add the ADR.

Rollback: revert the removal commits. The TUI repository stays unpublished until the user publishes it,
so a rollback needs no outside step.
