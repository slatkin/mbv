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
4. The Owner launches the GUI Client. `mbv-owner` holds a sibling `mbv` program file open and runs
   `mbv` for Open and `mbv --pin` for the Tray's Pin with no GUI window attached. The Pin and Unpin
   of an attached GUI window are `SetPinnedWindow` requests and launch nothing. Both launch flavors
   share one machine: one launch slot, one admission token, one 10 second deadline.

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
- Any change to `add-gui-pin-window`. It lands first.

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

### D4. The Owner keeps the window launch machine and drops the TUI-panel arm

`add-gui-pin-window` already reduced the launch machine to GUI window launches: `mbv` for Open and
`mbv --pin` for the Tray's Pin with no GUI window attached, both through one slot, one one-shot
admission token, and one 10 second deadline. This change renames the machine for what it is:
`crates/mbv-daemon/src/event_loop/pin_swap.rs` becomes `open_launch.rs`, `PendingSwapToken` becomes
`PendingOpenToken`, and `SwapDirection` becomes a two-flavor launch kind (`Open`, `OpenPinned`)
named for the Open launch. Both flavors stay: the pinned flavor is how the Tray's Pin starts
`mbv --pin`.

What leaves is the pinned TUI panel's machinery. No Client can claim the `pinned-surface`
capability in v11, so the `PinnedSurfaceTarget::Panel` arm of the pinned-surface toggle and the
`TogglePanelHook` it runs go, and with them `mbv_desktop::launch::toggle_panel` and
`launch::terminal_prefix`, which have no other reader. The pinned-window arm — the
`TogglePinnedWindow` event to the newest pinned GUI window — stays.

The wire names `swap_token` and `MBV_SWAP_TOKEN` stay, because the Open launch still presents that
token and a rename adds churn with no behavior change. Their doc comments say that they admit an
Open-launched Client. `mbv-owner` renames `launch_swap_command` for the Open launch and drops the
`toggle_panel` hook wiring. It already holds only `mbv`.

### D5. The Tray keeps Pin, Unpin, Show/Hide, the left click, Open, Quit, and transport

`add-gui-pin-window` made every pinned-surface Tray path act on the pinned GUI window, and this
change keeps them all: the Pin/Unpin item whose label follows the pinned state, the Show/Hide item
and the left click — both of which send `TransportCommand::TogglePanel` to the one pinned-surface
resolver — plus Open, Quit, and the transport items. What leaves is the pinned TUI panel's
machinery: the `Panel` case of the tray's pinned-surface state with its `Show/Hide` label rule,
and the dead helpers `mbv_desktop::launch::toggle_panel` and `launch::terminal_prefix` (see D4).
The Open item still shows only while no local Client is attached, so the attached-Client count
stays.

Alternative: strip the Tray to Open, Quit, and transport. Rejected: the proposal keeps the Tray's
Pin, Unpin, and left click, and the release must never be without a way to pin.

### D6. The ctrl protocol bumps to v11 and removes the retired Pin swap vocabulary

Removed from the wire: `CtrlEvent::SwapPrepare`, `CtrlEvent::SwapQuit`, `PlayerEvent::SwapPrepare`,
`PlayerEvent::SwapQuit`, `CtrlCmd::SwapPrepared`, and the `CTRL_CAP_PIN_SWAP` and
`CTRL_CAP_PINNED_SURFACE` capabilities with the `with_pinned_surface` Hello builder. Everything
`add-gui-pin-window` added or repurposed stays: `OwnerAction::SwapPanel` with its wire value
`swap-panel` (the Tray's Pin and Unpin of the GUI window — the stale name stays for the same reason
`open-terminal`, `swap_token`, and `MBV_SWAP_TOKEN` do: a rename adds churn with no behavior
change), `OwnerAction::TogglePanel`, the `CTRL_CAP_PINNED_WINDOW` capability,
`CtrlCmd::ReportPinnedWindow`, `CtrlEvent::TogglePinnedWindow`, and `CtrlEvent::SetPinnedWindow`.
`OwnerAction::Open` keeps its wire value `open-terminal`, and `CTRL_CAP_OWNER_ACTION` stays. The
`OwnerAction` CLI helpers `help`, `from_cli_flag`, and `ALL` go, because their only reader was the
`mbv-tui` CLI. `cli_flag` stays: `restart_required_too_old` in `mbv-remote-player` formats it into
the user-facing restart error. `protocol/ctrl/v11/` opens with regenerated schemas and fixtures,
and `protocol/ctrl/v10/` stays unchanged as the record. The user approved the bump on 2026-11-29
("remove it"); the repository rule requires explicit approval.

A v10 TUI is rejected by a v11 Owner at the handshake, which already rejects every other version.

### D7. The core loses the pinned-panel code the TUI alone reads

`mbv-client-core` drops the pinwin argument builders and reserve modes, the pinned request seam
(`state/pinned_request.rs`), `claim_panel_identity`, `is_pinned` with the `pinned_surface` Hello claim
it feeds, the pinned-view toggle, and the pinned-view collapse inside the collapse-after-play call.
The call itself stays, reduced to the `user_play_epoch` increment that `add-gui-pin-window` adds to
it, because the GUI pin window's play-collapse reads that counter. It keeps the open token claim
(`claim_swap_token` and `swap_token`), which the GUI calls at startup, in a smaller module. Removing a
`pub` item breaks the compile of every reader, so the compiler lists the readers once the delete is
done. Where a GUI
reader appears, the item stays and the task notes why.

### D8. Configuration loses four keys and keeps the file

`PanelConfig` drops `width`, `width_expanded`, and `pin_terminal`; the `[panel] terminal` key already
left with `add-gui-pin-window`. The save path edits the parsed TOML document and writes only keys it
owns, so the retired keys stay in a user's file untouched. A test pins that. `[panel]` `side`, `reserve`, the gutters, and the accent stay for the GUI pin window.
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
- [`add-gui-pin-window` is not landed] -> This change lands after it. If it is not landed, the release
  has no way to pin. The first task checks that it is archived or merged.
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
