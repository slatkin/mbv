# Proposal

## Why

The GUI Client won. The TUI Client stays as a parked artifact: it must still build and run, but this
repository no longer develops it. Carrying it costs four crates, the TuiRealm, ratatui, crossterm,
ratatui-image, and tui-scrollbar dependency trees, the pinned-panel and Pin swap machinery in the
Owner, a TUI half in about 40 specs, and a TUI gate in every make target and CI job. None of that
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
- **BREAKING (wire)**: the ctrl protocol bumps from v10 to v11. The retired Pin swap vocabulary
  leaves the wire: the `SwapPrepare` and `SwapQuit` events, the `SwapPrepared` command, and the
  `pin-swap` and `pinned-surface` Hello capabilities. The `swap-panel` Owner action stays with its
  wire value unchanged: it is the Tray's Pin and Unpin of the GUI window now, and the stale name
  stays as `open-terminal` and `swap_token` do (see "As built in `add-gui-pin-window`").
  A TUI built against v10 cannot attach to a v11 Owner. It updates its pin.
- Removed from the Owner and the Tray: the TUI Pin swap (the `mbv-tui --pin` launch), the Unpin swap
  of a TUI pinned panel to a terminal, the pinned TUI panel toggle, and the Owner's hold on a sibling
  `mbv-tui` program. The Tray's Pin, Unpin, and left click stay, because `add-gui-pin-window` made
  them act on the pinned GUI window. The Open launch (Tray Open, which starts `mbv`) stays, on the
  same launch slot and admission token.
- Removed: the CLI of a Client from this repository. The flags `-q`, `--pin`, `--toggle`,
  `--swap-panel`, `--open`, and `--help` of `mbv-tui` belong to the TUI repository. `mbv-owner` gains
  no flag. `mbv` keeps the two flags `add-gui-pin-window` gave it: `--toggle` and `--pin`. The Owner
  keeps accepting an Owner-action connection for `open` and `toggle-panel`.
- Removed from configuration: the TUI-only `[panel]` keys `width`, `width_expanded`, and
  `pin_terminal` (the `terminal` key left with `add-gui-pin-window`), the TUI launch state, and the
  TUI UI-state reset. Saving the config keeps keys it does not own.
- Changed: specs, `CONTEXT.md`, `AGENTS.md`, `README.md`, the Makefile, CI, and the packaging files
  stop naming the TUI as a Client of this repository.
- Not changed: `mbv-client-core`, `mbv-surfaces`, `mbv-ui-model`, `mbv-ui-msg`, and the geometry types
  in them. They keep their TUI-shaped items until a later change reshapes them around the GUI. The
  census of those items is in `design.md`.

Depends on: `add-gui-pin-window` lands first. It gives the GUI its own dock, so the repository never
has a release without a way to pin. It also keeps the `[panel]` keys `side`, `reserve`, the gutters,
and the accent, which this change does not remove.

## As built in `add-gui-pin-window`

`add-gui-pin-window` first kept the TUI Pin swap and kept the pinned GUI separate from it. The user
ruled that wrong in live testing (2026-12-01): the GUI pin supersedes the TUI pin entirely. The branch
`feat/add-gui-pin-window` (PR 1089) therefore changed after this proposal was written. This change
must follow what that branch ships:

- The Tray's Pin and Unpin pin and unpin the GUI window. An attached GUI window that reported itself
  pinned counts as the pinned Client in the Tray state. Pin asks an unpinned GUI window to dock
  itself, Unpin asks a pinned one to undock, and Pin with no GUI window starts `mbv --pin`, a GUI
  window that starts pinned. No Tray path starts `mbv-tui` any more.
- The Tray's left click and `mbv --toggle` hide and show the newest pinned surface.
- New wire items stay in v11: the `pinned-window` capability, `CtrlCmd::ReportPinnedWindow`,
  `CtrlEvent::TogglePinnedWindow`, the event that asks a window to pin or unpin
  (`SetPinnedWindow`), and `OwnerAction::TogglePanel` (wire value `toggle-panel`). This change must not
  remove them. Their hard-coded names belong in the v11 fixtures.
- The TUI Pin swap behavior is removed in `add-gui-pin-window`, not here: `SwapDirection::Pin` and
  `Unpin`, the Preparing phase, the terminal launch, `SwapSurface`, the Hello participant claims, the
  client swap handlers, and the `[panel] terminal` key. The wire vocabulary is NOT removed there,
  because a removal needs a protocol bump: `CtrlCmd::SwapPrepared`, `CtrlEvent::SwapPrepare` and
  `SwapQuit`, `PlayerEvent::SwapPrepare` and `SwapQuit`, and `CTRL_CAP_PIN_SWAP` stay, documented as
  retired. `OwnerAction::SwapPanel` (`swap-panel`) stays too: it is the Tray's Pin/Unpin action now.
  This change removes the retired vocabulary in the v11 bump and keeps `swap-panel` unchanged, as
  `open-terminal` and `swap_token` stay unchanged. `tasks.md` and `design.md` are already reconciled
  with the merged tree: their removal lists name only what the branch left behind.
- Pinned GUI window code (`mbv-gui` pin module, `mbv-config` GUI launch state and panel widths, the
  `user_play_epoch` counter, `local_owner_connections`) is not TUI code and stays.

`add-gui-pin-window` is merged (PR 1089). The delta specs `pin-swap`, `owner-actions`,
`local-daemon-tray`, `pinned-launch`, `owner-program`, and `ctrl-protocol`, design D4 to D7, and
`tasks.md` follow the merged state described above.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

Every entry is a delta spec under `specs/`. The exact removed and modified requirement headers are
in each delta. The capabilities that leave whole are marked (whole).

- `pin-swap` (whole): the TUI Pin swap leaves — Pin replacing a Client, Unpin to a terminal, and
  the `--swap-panel` CLI. The Tray's Pin and Unpin of the GUI window are not part of it and stay.
  Open keeps its launch rules and moves to `owner-actions`.
- `panel-mode` (whole): the terminal Panel modes leave.
- `tui-launch-state` (whole) and `tui-state-reset` (whole): the TUI snapshot and its reset leave.
- `interactive-component-framework` (whole) and `mouse-input` (whole): the TuiRealm component
  framework and terminal mouse capture leave.
- `pill-selector-presentation` (whole), `dimmed-backdrop-images` (whole), `library-list-columns`
  (whole), `library-hero-overlay` (whole), `queue-artwork-title-overlay` (whole), and
  `right-panel-arrangements` (whole): terminal presentation that the GUI restates in `gui-client`.
- `pinned-launch`: the pinwin program launch, the `mbv-tui` `--pin` and `--toggle` flags, and the
  TUI-only `[panel]` keys leave. The `mbv` `--pin` and `--toggle` flags and the `mbv.desktop` rule
  stay.
- `owner-actions`: the `mbv-tui` CLI flags leave. The Open, `swap-panel`, and `toggle-panel`
  actions, the connection rule, and the Tray rule stay.
- `owner-program`: the Owner launches only `mbv`, and ships beside `mbv` and `mbvd`.
- `local-daemon-tray`: the pinned TUI panel's cases leave. Pin, Unpin, and the left click keep
  their pinned-window behavior, as `add-gui-pin-window` built it (see "As built in
  `add-gui-pin-window`").
- `ctrl-protocol` and `ctrl-protocol-conformance`: the v11 bump and the removed Pin swap wire items.
- `daemon-lifecycle`: the TUI wording, the Pin swap admission exception, and the `-d` and
  `--connect-daemon` flag scenarios leave. The Open launch keeps its exception.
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
