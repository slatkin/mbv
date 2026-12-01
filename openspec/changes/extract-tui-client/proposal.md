# Proposal

## Why

The GUI Client won. The TUI Client stays as a parked artifact: it must still build and run, but this
repository no longer develops it. Carrying it costs four crates, the TuiRealm, ratatui, crossterm,
ratatui-image, and tui-scrollbar dependency trees, the pinned TUI panel and the retired Pin swap
remnants in the Owner and the wire, a TUI half in about 40 specs, and a TUI gate in every make target and CI job. None of that
serves the GUI. The TUI moves to its own repository, where it depends on this repository's crates at
a pinned revision and updates only when it wants to.

## What Changes

- **BREAKING (packaging)**: the release no longer ships `mbv-tui`. The tarball, the `.deb`, and the
  Arch packages carry `mbv`, `mbv-owner`, and `mbvd`.
- New: a separate repository `mbv-tui` holds the crates `mbv-tui`, `mbv-components`, `mbv-render`, and
  `mbv-tui-support`, with their history. It depends on this repository's crates by git revision. This
  change creates it as a local checkout. Publishing it is not part of this change.
- Removed from this repository: those four crates, their docs (`docs/architecture/tui-frontend.md`,
  `interactive-tui-component-map.md`, `interactive-surface-ledger.md`, `crates/mbv-tui/AGENTS.md`),
  and the TUI-only specs.
- **BREAKING (wire)**: the ctrl protocol bumps from v10 to v11. The retired Pin swap vocabulary and
  the pinned TUI panel leave the wire: the `SwapPrepare` and `SwapQuit` events, the `SwapPrepared`
  command, and the `pin-swap` and `pinned-surface` Hello capabilities. The GUI pin window's wire
  items stay (see "As built in `add-gui-pin-window`"). A TUI built against v10 cannot attach to a
  v11 Owner. It updates its pin.
- Removed from the Owner and the Tray: the pinned TUI panel branch of the pinned toggle (the
  pinwin toggle hook), the **Show/Hide** label for a TUI panel, and the terminal prefix helper. The
  Tray's Pin, Unpin, Show/Hide, and left click stay, because `add-gui-pin-window` made them act on
  the pinned GUI window. Open and the pinned window launch (`mbv --pin`) stay, on the one launch
  slot and admission token.
- Removed: the CLI of a Client from this repository. The flags `-q`, `--pin`, `--toggle`,
  `--swap-panel`, `--open`, and `--help` of `mbv-tui` belong to the TUI repository. `mbv-owner` gains
  no flag. `mbv` keeps the two flags `add-gui-pin-window` gave it: `--toggle` and `--pin`. The Owner
  keeps accepting an Owner-action connection for `open` and `toggle-panel`.
- Removed from configuration: the TUI-only `[panel]` keys `width`, `width_expanded`, and
  `pin_terminal`, the TUI launch state, and the TUI UI-state reset. (`add-gui-pin-window` already
  removed `[panel] terminal`.) Saving the config keeps keys it
  does not own.
- Changed: specs, `CONTEXT.md`, `AGENTS.md`, `README.md`, the Makefile, CI, and the packaging files
  stop naming the TUI as a Client of this repository.
- Not changed: `mbv-client-core`, `mbv-surfaces`, `mbv-ui-model`, `mbv-ui-msg`, and the geometry types
  in them. They keep their TUI-shaped items until a later change reshapes them around the GUI. The
  census of those items is in `design.md`.

Depends on: `add-gui-pin-window`, which is on `main` (PR 1089). It gives the GUI its own dock, so
the repository never has a release without a way to pin. It also keeps the `[panel]` keys `side`,
`reserve`, the gutters, and the accent, which this change does not remove. Its change directory was
deleted without a sync (9212c3481), so `openspec/specs/` does not hold its text. The deltas here are
written against `openspec/specs/` as it is, and state the GUI pin rules they need where a removed
TUI rule leaves a gap.

## As built in `add-gui-pin-window`

`add-gui-pin-window` first kept the TUI Pin swap and kept the pinned GUI separate from it. The user
ruled that wrong in live testing (2026-12-01): the GUI pin supersedes the TUI pin entirely. PR 1089
merged that on `main` (25abf7c01). This change follows the merged tree, checked on 2026-12-01:

- The Tray's Pin and Unpin pin and unpin the GUI window. An attached GUI window that reported itself
  pinned counts as the pinned Client in the Tray state. Pin asks an unpinned GUI window to dock
  itself, Unpin asks a pinned one to undock, and Pin with no GUI window starts `mbv --pin`, a GUI
  window that starts pinned. No Tray path starts `mbv-tui` any more.
- The Tray's left click, its Show/Hide item, and `mbv --toggle` hide and show the newest pinned
  surface. That surface is a pinned GUI window or a pinned TUI panel. This change removes only the
  TUI panel branch: `PinnedSurfaceTarget::Panel`, `PinnedSurfaceState::Panel`, the
  `TogglePanelHook`, and `mbv_desktop::launch::toggle_panel`. `TransportCommand::TogglePanel` stays.
- New wire items stay in v11: the `pinned-window` capability, `CtrlCmd::ReportPinnedWindow`,
  `CtrlEvent::TogglePinnedWindow`, the event that asks a window to pin or unpin
  (`SetPinnedWindow`), and `OwnerAction::TogglePanel` (wire value `toggle-panel`). This change must not
  remove them. Their hard-coded names belong in the v11 fixtures.
- The TUI Pin swap behavior is removed in `add-gui-pin-window`, not here: `SwapDirection::Pin` and
  `Unpin`, the Preparing phase, the terminal launch, `SwapSurface`, the Hello participant claims, the
  client swap handlers, and the `[panel] terminal` key. The wire vocabulary is NOT removed there,
  because a removal needs a protocol bump: `CtrlCmd::SwapPrepared`, `CtrlEvent::SwapPrepare` and
  `SwapQuit`, `PlayerEvent::SwapPrepare` and `SwapQuit`, and `CTRL_CAP_PIN_SWAP` stay, documented as
  retired. This change removes that vocabulary in the v11 bump. `OwnerAction::SwapPanel`
  (`swap-panel`) stays: it is the Tray's Pin/Unpin action now, and keeps its wire name as
  `open-terminal` and `swap_token` keep theirs (design D4). Its CLI helpers (`cli_flag`, `help`,
  `from_cli_flag`, `ALL`) serve only `mbv-tui` and go.
- Still in the tree for this change to remove: `CTRL_CAP_PINNED_SURFACE` with
  `ClientHello::with_pinned_surface` and `supports_pinned_surface`, the `SwapPrepare`/`SwapQuit`
  forwarding in `mbv-remote-player`, `launch::terminal_prefix`, the pinwin argument builders and
  `PanelReserveMode` in `mbv-client-core` `pin.rs`, `claim_panel_identity`,
  `state/pinned_request.rs`, the pinned-view branch of `collapse_pinned_view_after_play`, and
  `PanelConfig.width`, `width_expanded`, and `pin_terminal`. `SwapDirection` stays as the launch
  kind and is renamed (design D4).
- Pinned GUI window code (`mbv-gui` pin module, `mbv-config` GUI launch state and panel widths, the
  `user_play_epoch` counter, `local_owner_connections`) is not TUI code and stays.

The delta specs and design D4 to D8 are written against this merged state.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

Every entry is a delta spec under `specs/`. The exact removed and modified requirement headers are
in each delta. The capabilities that leave whole are marked (whole).

- `pin-swap` (whole): the Pin swap and `--swap-panel` leave. The Tray's Pin and Unpin of the GUI
  window move to `local-daemon-tray`. Open and the window launch rules move to `owner-actions`.
- `panel-mode` (whole): the terminal Panel modes leave.
- `tui-launch-state` (whole) and `tui-state-reset` (whole): the TUI snapshot and its reset leave.
- `interactive-component-framework` (whole) and `mouse-input` (whole): the TuiRealm component
  framework and terminal mouse capture leave.
- `pill-selector-presentation` (whole), `dimmed-backdrop-images` (whole), `library-list-columns`
  (whole), `library-hero-overlay` (whole), `queue-artwork-title-overlay` (whole), and
  `right-panel-arrangements` (whole): terminal presentation that the GUI restates in `gui-client`.
- `pinned-launch`: the pinwin program launch, `mbv-tui --pin`, `mbv-tui --toggle`, and the TUI-only
  `[panel]` keys leave. `mbv --pin` and `mbv --toggle` are added. The `mbv.desktop` rule stays.
- `owner-actions`: the `mbv-tui` CLI flags leave. The Open, `swap-panel`, and `toggle-panel` actions
  and the connection rule stay. Open and the pinned window launch share the launch rules.
- `owner-program`: the Owner launches only `mbv`, and ships beside `mbv` and `mbvd`.
- `local-daemon-tray`: the TUI panel toggle leaves. The Tray's Pin and Unpin, the Show/Hide item,
  and the left click are stated for the pinned GUI window.
- `ctrl-protocol` and `ctrl-protocol-conformance`: the v11 bump and the removed Pin swap wire items.
- `daemon-lifecycle`: the TUI wording, the Pin swap admission exception, and the `-d` and
  `--connect-daemon` flag scenarios leave. Open and the pinned window launch keep the exception.
- About 60 more specs that name the TUI as a Client or describe a terminal presentation: reworded,
  trimmed, or removed by the spec sweep in `design.md` (D11). `spec-sweep.md` holds its input.

## Impact

- Code: `crates/mbv-tui`, `crates/mbv-components`, `crates/mbv-render`, and `crates/mbv-tui-support`
  are removed. `crates/mbv-owner`, `crates/mbv-daemon`, `crates/mbv-desktop`, `crates/mbv-ctrl`,
  `crates/mbv-remote-player`, `crates/mbv-config`, and `crates/mbv-client-core` lose their Pin swap,
  pinned-panel, and TUI-launch code.
- Protocol: `protocol/ctrl/v11/` opens. `protocol/ctrl/v10/` stays as the record of v10.
- Dependencies: the lockfile drops `ratatui`, `crossterm`, `tuirealm`, `ratatui-image`, and
  `tui-scrollbar`.
- Build: `Cargo.toml` members and default members, the Makefile install, uninstall, run, and build
  targets, `.github/workflows/build.yml`, `PKGBUILD`, `PKGBUILD-git`, and `contrib/`.
- Docs: `CONTEXT.md` terms for the TUI Client, Pin swap, the Pinned panel, Pin terminal, Panel gutter,
  Panel mode, and TUI launch state; `AGENTS.md`; `README.md`; `docs/recipes.md`; the ADRs stay as
  history.
- Users: the next release has no `mbv-tui`. Anyone who wants it builds the TUI repository.
