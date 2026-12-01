# Tasks

Every unit runs `make format`, `make checks PKG=<package>`, and `make test PKG=<package>` in the
foreground for the packages it changes, and waits for each to finish. Never run a gate in the
background, and never poll or sleep. Task groups 1 to 8 build against the `PanelHost` mock
(design D3) and need no pinwin code. Only task group 9 needs the pinwin `v0.5.0` tag (design D2).

## 1. Records, config, and core facts

- [x] 1.1 Write `docs/adr/0045-the-gui-hosts-pinwin-in-its-own-process.md` (read
  `docs/adr/README.md` first). It amends ADR 0033 for the GUI only, records design D1 and its
  rejected options, and states the GPL-3.0-or-later combined-work consequence. Add an
  "Amended by ADR 0045 for the GUI Client" line to ADR 0033. In the root `AGENTS.md`, change
  "mbv links no pinwin library" to say that the GUI links pinwin's `embed` library (ADR 0045)
  and the TUI runs the `pinwin` program. Verify: both ADR files exist, ADR 0033 names 0045, and
  `rg -n 'links no pinwin library' AGENTS.md` finds nothing.
- [x] 1.2 Add the `CONTEXT.md` terms *Pinned window* (the GUI window docked by its in-process
  panel host; Avoid: pinned panel, which stays the TUI's term), *Queue view*, *Full view*, and
  *Panel host*. Add a sentence to *Pinned panel* that says it is the TUI's surface. Verify:
  `rg -n '^Pinned window:|^Queue view:|^Full view:|^Panel host:' CONTEXT.md` finds four lines.
- [x] 1.3 Add `pinned: bool` (serde default `false`) to `mbv_config::GuiLaunchState`, and
  `full_view: Option<u32>` (serde default) to `GuiPanelWidths` (design D6, D10). Extend the
  existing round-trip tests in `crates/mbv-config/src/tests/` with one case each that loads a
  file without the field. Verify: `make test PKG=mbv-config` passes.
- [x] 1.4 In `crates/mbv-client-core`, add `user_play_epoch: u64` to `App`, increment it in
  `collapse_pinned_view_after_play` before the pinned-width check, and add the
  `pub fn user_play_epoch(&self) -> u64` read (design D7). Add one test to the
  `mbv-client-core` test binary (`crates/mbv-client-core/tests/core_api/`), not to the TUI's
  `pinned_view_toggle.rs`: `collapse_pinned_view_after_play_for_test` on an unpinned app moves
  the counter. Verify: `make test PKG=mbv-client-core` passes and runs that test.
- [x] 1.5 Remove `WAYLAND_SOCKET` from the Owner spawn in
  `crates/mbv-client-core/src/app/owner_link/start.rs`, next to `CLAIMED_ENV` (design D4).
  Verify: `make checks PKG=mbv-client-core` passes.
- [x] 1.6 Change `SettingKey::scope` in `crates/mbv-ui-model/src/settings.rs`: `PanelSide`,
  `PanelReserve`, the four gutters, `PanelAccent`, `PanelAccentColor`, and `PanelAccentWidth`
  become `AllClients`, and `PanelWidth`, `PanelWidthExpanded`, and the navigation key `Panel`
  stay `TuiOnly` (design D9). Update the existing scope test cases. Verify:
  `make test PKG=mbv-ui-model` passes.

## 2. Spike: the live window re-create

- [x] 2.1 In `crates/mbv-gui/src/window/launch.rs`, split out `pub fn create_event_loop()`.
  Make `launch` take the event loop, and update `main.rs` to create the loop before it spawns
  the core thread (design D4, steps 6 to 8). Verify: `make checks PKG=mbv-gui` passes.
- [x] 2.2 Add the `RedockEvent` embedder event and its handler in `MbvApplication::proxy_wake_up`.
  The handler moves the doc and the renderer from the old `View` into a new one, calls
  `view.resume()`, re-provides the root contexts, and registers the new `WindowId` as the
  current window (design D5 steps 2 to 4). It has no panel host yet. Remove the root's
  `use_window()` hook and the drain's `WindowId`: seed `use_container_size` from a
  `consume_context` read inside its seed closure, and make the drain's `Quit` send
  `ShellCommand::CloseCurrent`, which `proxy_wake_up` answers with `CloseWindow` for the current
  window (design D5). Add the pure `redock_attributes(pinned, restore_size)` with a `#[case]`
  test for the pinned (no minimum size) and unpinned (minimum and restore size) attributes.
  Verify: `make test PKG=mbv-gui` passes, and
  `rg -n 'use_window\(|window_id' crates/mbv-gui/src/window/app.rs` finds nothing.
- [x] 2.3 Add `RedockGuard` (design D5): it is set when a re-dock starts and cleared by the new
  window's first presented frame. Forward `Focused(false)` from `window_event` as
  `WindowEvent::FocusLost` on the window channel. Add one test: a focus loss while the guard is
  set reports as guarded. Verify: `make test PKG=mbv-gui` passes.
- [x] 2.4 Record the re-dock in `docs/architecture/gui-client.md` (doc hand-over, contexts,
  guard). Verify: `rg -n 'RedockEvent' docs/architecture/gui-client.md` finds the section.

## 3. The pin module

- [x] 3.1 Create `crates/mbv-gui/src/window/pin.rs` with `pin/host.rs`: `trait PanelHost` with
  the design D2 control methods, the GUI-side `PanelOptions`, `Reserve`, `Edge`, and `Gutters`
  types, `PinAvailability`, and a recording test mock in `pin/tests.rs` that can answer a
  scripted `Err`. Verify: `make checks PKG=mbv-gui` passes.
- [x] 3.2 Add `pin/state.rs`: `PinState`, `PinnedView`, and the pure `pinned_columns`,
  `queue_view_width` (over the stored dragged width, not the painted `panel_widths` value),
  `full_view_width` (with the design D6 clamp), `pinned_reserve`, and `pinned_tween` functions.
  Add one `#[case]` table per function, with only cases that have different outcomes. Verify:
  `make test PKG=mbv-gui` passes.
- [x] 3.3 Add `PanelWidthsStore::drag_full_view_width` and the `full_view` signal, and include it
  in `save` and `reset_panel_widths` (design D6, D8). Add
  `PanelWidthsStore::drag_pinned_queue_width`, which clamps to 400..800 px with no container
  room (design D8). Extend the existing reset test so that it covers `full_view`. Verify:
  `make test PKG=mbv-gui` passes.
- [x] 3.4 Add the root effect that sends one `set_size` when the computed pinned width changes
  (design D6), with the reserve and tween functions from 3.2. Add one test against the mock: a
  collapse in the Queue view sends exactly one `set_size` with the rail width. Verify:
  `make test PKG=mbv-gui` passes.

## 4. Pin and Unpin

- [x] 4.1 Provide `PinAvailability` as a root context from `launch`, with `Unavailable` from
  `main.rs` for now. Add the pin control to `LibraryTopBar` beside the Settings control
  (`HeaderIconButton` with the Lucide `pin` and `pin-off` glyphs added to the icon set). Paint it
  only while `Available` (design D7). Its press sends `RedockEvent` through the
  `BlitzShellProxy` context. Verify: a headless test finds no pin control with `Unavailable` and
  one with the mock `Available`.
- [x] 4.2 Wire the host into the `RedockEvent` handler: `open_panel` with the Queue view width,
  the `[panel]` edge, gutters, accent, and reserve before a pinned re-create; `release_panel`
  before an unpinned one; `GuiPinCommand::Pinned(bool)` to the core thread after each accepted
  re-create (design D10); and a refusal that sends `GuiPinCommand::Refused { reason }` and skips
  the re-create (design D5 step 1). Handle `GuiPinCommand` in `crates/mbv-gui/src/core_thread.rs`
  with `App::flash`. Add one test: a scripted `open_panel` refusal leaves `PinState::Unpinned`
  and sends one `Refused`. Verify: `make test PKG=mbv-gui` passes.
- [x] 4.3 Remember the logical window size at a pin and pass it as the restore size at an Unpin
  (design D5 step 3). Verify: the 2.2 attributes test covers the restore size.

## 5. The views

- [x] 5.1 Change `destination_pressed` in `crates/mbv-gui/src/window/app.rs` for the pinned rules
  (design D7 *Header*). While pinned, make the root read `pinned_columns` in place of
  `queue_column_shows` and `library_column_shows` (design D6). Extend the existing
  `destination_pressed` tests with the three pinned cases from spec `gui-pin-window` "The header
  moves between the views". Add a `#[case]` table for `pinned_columns` (Queue view with
  `MiniView::Library`, Full view). Verify: `make test PKG=mbv-gui` passes.
- [x] 5.2 Project `user_play_epoch` and the `[panel]` config in the GUI frame's `panel` section
  (`crates/mbv-gui/src/bridge/frame.rs`), and set the Queue view when the counter changes in the
  pinned Full view (design D7 *Play*). Add one test: a counter change in the Full view sets the
  Queue view, and a change in the Queue view sends nothing. Verify: `make test PKG=mbv-gui`
  passes.
- [x] 5.3 Set the Queue view on `WindowEvent::FocusLost` in the pinned Full view with the guard
  clear (design D7 *Drawer*). Add one test for the Full view case. Verify:
  `make test PKG=mbv-gui` passes.
- [x] 5.4 In `crates/mbv-gui/src/window/components/panel.rs`, mask `collapsed` with
  `library_visible || pinned`, and give `QueueFooter` the same condition for its collapse
  control (issue #1066). A collapse in the Full view sets the Queue view first. Skip the
  `LibraryTopBar` mount while the window is pinned and collapsed (design D7 *Rail*). Update the
  existing "queue-only window does not collapse" test so that it names the unpinned case, and add
  the pinned case. Verify: `make test PKG=mbv-gui` passes.
- [x] 5.5 Update `docs/architecture/gui-client.md` with the pin state, the views, and the
  transitions. Verify: `rg -n 'Full view' docs/architecture/gui-client.md` finds the section.
- [x] 5.6 Remove the Playlists-specific pin path from the code. Delete `pinned_playlists_view`
  from `crates/mbv-gui/src/window/pin/state.rs`, the `playlists_pressed` helper and the
  `on_playlists_pressed` callback plumbing from `crates/mbv-gui/src/window/app.rs`,
  `crates/mbv-gui/src/window/app/views.rs`, and
  `crates/mbv-gui/src/window/components/library_top_bar.rs`, the root effect that forces the
  Full view when the Playlists screen opens in the Queue view, and the test
  `pinned_playlists_press_picks_the_view` in `crates/mbv-gui/src/window/pin/tests.rs`. The
  Playlists icon then goes through the same generic destination-press path as every other
  header destination, keyed on whether its own screen shows. Verify: `make checks PKG=mbv-gui`
  passes.

## 6. The inner edge handle

- [x] 6.1 Add `crates/mbv-gui/src/window/pin/edge_handle.rs` (design D8): the handle at the edge
  away from the docked edge in the Queue view and the Full view, none in the rail, pointer capture
  through `PanelDivider`'s rules, the distance-from-docked-edge measure, and one `set_size` per
  presented frame. Save through `drag_pinned_queue_width` or `drag_full_view_width` at the
  release. Add
  the pure `drag_target_width(edge, pointer_x, window_width, press_offset)` with a `#[case]`
  table for the left and the right dock. Verify: `make test PKG=mbv-gui` passes.
- [x] 6.2 Add one mock test: a drag from 400 px to 500 px in the Queue view, whose container is
  the 400 px window, saves 500 px at the release, and a refused `set_size` during the drag
  keeps the last accepted width. Verify:
  `make test PKG=mbv-gui` passes.

## 7. The Panel settings section

- [x] 7.1 Add `GuiSettingsCommand::PanelStep { setting, delta }` and route it in
  `crates/mbv-gui/src/gui_core/gui_settings/command.rs` to `App::apply_panel_setting` (design D9).
  Verify: `make checks PKG=mbv-gui` passes.
- [x] 7.2 Add the Panel section to the GUI Settings sidebar after Display, with the cycle,
  toggle, and stepper controls of design D9 (the Shift press steps by 10). Its rows are
  `PANEL_SETTING_KEYS` filtered to `AllClients`, not the `SETTING_SECTIONS` "Panel" entry. Extend the existing
  sidebar-order test and hidden-settings test for spec `gui-settings-screen` "The sidebar lists
  the sections in a fixed order" and "Settings with no effect on the GUI are hidden". Verify:
  `make test PKG=mbv-gui` passes.
- [x] 7.3 Add `App::set_panel_config(key, config)` in `crates/mbv-client-core` and
  `GuiSettingsCommand::PanelSet { setting, config }` routed to it (design D9 step 4). Add the
  pinned interception of design D9 steps 1 to 4 and `GuiPinCommand::AccentDeferred`. Add one
  mock test: a refused gutter step sends `Refused` and no `PanelSet`. Add one more: a Reserve
  space step in the Full view sends `PanelSet` and calls no host method. Verify:
  `make test PKG=mbv-gui` passes.

## 8. Pinned at start

- [x] 8.1 Hold the value of `GuiPinCommand::Pinned` in `GuiCore`, and carry it in
  `GuiCore::gui_launch_state`, so the core thread's orderly-exit save writes it (design D10). In
  `main.rs`, load the `[panel]` section with the launch state (design D4 step 3) and pass it to
  `launch`. Open the first window pinned in `can_create_surfaces`, with that `[panel]` value,
  when the saved value is `true` and the host is `Available`. A refusal logs a warning and opens
  a normal window. Add one test: a saved `true` with `Unavailable` creates unpinned attributes.
  Extend the existing launch-state test: a held `Pinned(true)` appears in `gui_launch_state`. Verify: `make test PKG=mbv-gui`
  passes.

## 9. The pinwin wiring

- [x] 9.1 Add the dependency `pinwin = { git = "https://github.com/slatkin/pinwin", tag = "v0.5.0", default-features = false, features = ["embed"] }`
  to `crates/mbv-gui/Cargo.toml` with a comment that names design D1 and D2. Verify:
  `cargo tree -p mbv-gui -i pinwin` shows the tag, and `cargo tree -p mbv-gui -i ksni` shows no
  path through pinwin.
- [x] 9.2 Add `PinwinHost` in `crates/mbv-gui/src/window/pin/pinwin_host.rs`: the `PanelHost`
  implementation over `pinwin::embed::Host` that maps the GUI-side types to pinwin's. This is the
  untested boundary. Verify: `make checks PKG=mbv-gui` passes.
- [x] 9.3 In `main.rs`, add design D4 steps 3 to 5: start the host when `WAYLAND_DISPLAY` is set,
  log one warning on an error, set `WAYLAND_SOCKET` with its SAFETY note, and pass
  `PinAvailability::Available(PinwinHost)` to `launch`. Record the start order and the
  `WAYLAND_SOCKET` rule in `crates/mbv-gui/AGENTS.md`. Verify: `make checks PKG=mbv-gui` passes
  and `rg -n WAYLAND_SOCKET crates/mbv-gui/AGENTS.md` finds the rule.

## 10. Licence notices

- [x] 10.1 Add `LICENSES/GPL-3.0.txt`, copied from `~/Dev/pinwin/LICENSE`. Add it to the `.deb`
  assets in `crates/mbv-tui/Cargo.toml`, the tarball step and the `dpkg-deb` check in
  `.github/workflows/build.yml`, `PKGBUILD` and `PKGBUILD-git` (with
  `license=('MIT' 'GPL-3.0-or-later')`), and the `Makefile` install. Add the `README.md` sentence
  (design D11). Verify: `rg -n 'GPL-3.0' PKGBUILD PKGBUILD-git Makefile crates/mbv-tui/Cargo.toml .github/workflows/build.yml README.md`
  finds each file.

## 11. Gates

- [x] 11.1 Run `make format`, `make checks`, and `make test` in the foreground, and fix every red
  gate, whoever introduced it. Verify: all three exit 0.
- [x] 11.2 Run `make check-code-file-lines` and split any file over 800 lines along its
  responsibility seam. Verify: exit 0.

## 12. Hide and show

Design D12, spec "The pinned window hides and shows" and "A hidden pinned window keeps its
state". Rows 12.2 to 12.6 build against the `PanelHost` mock and need no pinwin code; only 12.7
needs the `v0.5.1` tag.

- [x] 12.1 In `~/Dev/pinwin` (authorized 2026-11-30): add `Host::hide`, `Host::show`, and
  `Host::toggle` to the embed API over the proxy's existing hide path (`src/proxy/hide.rs`),
  compiled for the `embed` feature with no bus event; document them in the README and the
  embed module docs; bump to `0.5.1` and tag `v0.5.1`. pinwin's rules for the embed library
  hold: no new automated tests, and the gates are `cargo fmt`, `cargo clippy -D warnings`, and
  the build, with no test run. Verify: `cargo build --no-default-features --features embed`
  passes and `git tag` lists `v0.5.1`.
- [x] 12.2 In `crates/mbv-ctrl`, follow `docs/recipes.md` "Add a ctrl protocol variant" for
  each new item: `OwnerAction::TogglePanel` (wire `toggle-panel`, `cli_flag` `--toggle`, kept
  out of `OwnerAction::ALL` with a doc line that says why), the capability `pinned-window`,
  `CtrlCmd::ReportPinnedWindow { pinned }`, and `CtrlEvent::TogglePinnedWindow`. Every
  boundary-crossing variant gets an exhaustive arm or a documented no-op. Verify:
  `make checks PKG=mbv-ctrl` and `make test PKG=mbv-ctrl` pass.
- [x] 12.3 In `crates/mbv-daemon`, keep the reported pinned-window fact per Client and drop it
  with the Client. Add one toggle resolver that `owner_action::run` and
  `TransportCommand::TogglePanel` both call: the newest pinned surface of either kind gets
  `CtrlEvent::TogglePinnedWindow` (a pinned GUI) or the existing `TogglePanelHook` (a
  `pinned-surface` Client); none refuses with "no pinned mbv window is open". Pin swap reads
  only `pinned-surface`, unchanged. One test per outcome: a pinned GUI gets the event, a TUI
  pinned panel runs the hook, the newer of the two wins, and none refuses. Verify:
  `make test PKG=mbv-daemon` passes.
- [x] 12.4 In `crates/mbv-client-core`, let a Client advertise `pinned-window`, send
  `ReportPinnedWindow` through an `App` intent method, and land `TogglePinnedWindow` as a
  neutral Client fact that the Client drains. The TUI never advertises the capability, so its
  arm is a documented no-op. Verify: `make checks PKG=mbv-client-core` and
  `make test PKG=mbv-client-core` pass.
- [x] 12.5 In `crates/mbv-gui`, add `toggle` to `PanelHost` and the recording mock. Advertise
  `pinned-window`, report the pinned state on attach and after each committed re-dock (design
  D5 step 4), and forward a drained toggle to the window as
  `WindowEvent::TogglePinnedWindow`. The window calls `PanelHost::toggle` while pinned, ignores
  the event while unpinned, and logs one warning on an `Err`. Mock tests: a toggle while pinned
  calls the host, and a toggle while unpinned does not. Verify: `make test PKG=mbv-gui` passes.
- [x] 12.6 In `crates/mbv-gui/src/main.rs`, handle `--toggle` before anything else runs: run
  `OwnerAction::TogglePanel` through the local Owner-action client path, exit 0 when accepted,
  and exit 1 with the reason on stderr when stdin is a terminal, otherwise as a desktop
  notification. Verify: `make checks PKG=mbv-gui` passes.
- [x] 12.7 Move the `pinwin` dependency to tag `v0.5.1` and implement `PinwinHost::toggle` over
  `Host::toggle`. This is the untested boundary. Verify: `cargo tree -p mbv-gui -i pinwin`
  shows `v0.5.1` and `make checks PKG=mbv-gui` passes.
- [x] 12.8 Docs: add the *Pinned surface* term to `CONTEXT.md` (a TUI pinned panel or a pinned
  GUI window; the toggle acts on the newest). Describe the hide and show in
  `docs/architecture/gui-client.md` and `crates/mbv-gui/AGENTS.md`, and rewrite the guide's
  stale passages that still say the pinwin adapter, the edge handle, and the pinned start are
  not built. Verify: `rg -n 'Not built yet|until the pinwin adapter lands' docs/architecture/gui-client.md`
  finds nothing.

## 13. Gates again

- [x] 13.1 Run `make format`, `make checks`, and `make test` in the foreground, and fix every red
  gate, whoever introduced it. Verify: all three exit 0.
- [x] 13.2 Run `make check-code-file-lines` and split any file over 800 lines along its
  responsibility seam. Verify: exit 0.

## 14. Pinned close control

- [x] 14.1 Show a Close control in the header while the window is pinned (`close_available`,
  `close_slot` in `library_top_bar.rs`). Its press sends `ShellCommand::CloseCurrent` through the
  shell proxy, as Quit does. Spec *A pinned window can be closed*. Verify:
  `make checks PKG=mbv-gui` and `make test PKG=mbv-gui` pass.

## 15. Tray Pin and Unpin drive the GUI window

- [x] 15.1 Protocol: add the additive `CtrlEvent::SetPinnedWindow { pinned }` (design D13) and the
  neutral `PlayerEvent::SetPinnedWindow`, the remote-player mapping, the conformance shapes, and the
  bless of `protocol/ctrl/v10` (no version bump). Verify: `cargo nextest run -p mbv-ctrl` passes.
- [x] 15.2 Owner: `SwapPanel` picks GUI first (design D13): a pinned GUI gets
  `SetPinnedWindow { pinned: false }`, a pinned TUI panel keeps its Unpin swap, an unpinned GUI gets
  `SetPinnedWindow { pinned: true }`, and none opens `SwapDirection::OpenPinned` (`mbv --pin`). The
  Pin direction to `mbv-tui --pin` is removed. The attached state counts a reported pinned window.
  Tests: a pinned GUI unpins with no process, an unpinned GUI pins with no process, Pin with only a
  TUI attached asks for `OpenPinned` and sends no `SwapPrepare`, and a reported pinned window sets
  the state to Pinned. Verify: `cargo nextest run -p mbv-daemon -p mbv-owner` passes.
- [x] 15.3 Client core and TUI: the new lifecycle arm is a documented no-op in the TUI drains and
  the player-event dispatch. The TUI never advertises `pinned-window`. Verify:
  `cargo nextest run -p mbv-client-core -p mbv-tui` passes.
- [x] 15.4 GUI: the Owner's `SetPinnedWindow` reaches the window as `WindowEvent::SetPinnedWindow`.
  The window's drain re-docks through the shared `redock_event` (the same options math as a header
  press), and a satisfied request does nothing (`set_pin_changes`). `mbv --pin` starts the window
  pinned. Tests: the core forwards `Set(value)` once, and the pin-change table. Verify:
  `cargo nextest run -p mbv-gui` passes.
- [x] 15.5 Dead-code report: after 15.2, the TUI pin-swap launch machinery has no Pin caller. The
  `pin-swap` capability and `SwapSurface::Terminal` have no reader beyond their own marker. Listed
  for a user decision in the final report; nothing removed in this row.
- [x] 15.6 Specs and docs: rewrite the GUI requirement in `specs/gui-pin-window/spec.md`, add the
  `specs/pin-swap/spec.md` MODIFIED deltas, and amend the proposal, design (non-goals, D12, D13), and
  `CONTEXT.md` (Tray, Pin swap). Add a paragraph to `docs/architecture/gui-client.md` and
  `crates/mbv-gui/AGENTS.md`. No sync or archive. Verify: `rg -n "starts .mbv-tui --pin." openspec/changes docs CONTEXT.md`
  finds nothing.

## 16. Remove the TUI Pin swap

- [x] 16.1 Owner launch (commit 434284daf): the window launch machine starts GUI windows only (`Open`
  and `OpenPinned`). `SwapDirection::Unpin`, the `Preparing` phase, the `SwapPrepare` and `SwapQuit`
  sends, and the terminal Unpin launch in `mbv-owner` are removed. Tests cover Open, the Pin launch
  that opens a window born pinned, the launch deadline, the busy refusal, the admission, and a
  stale admission. A pinned TUI panel is not a Tray target. Verify:
  `cargo nextest run -p mbv-daemon -p mbv-owner -p mbv-ctrl` passes (454 tests).
- [x] 16.2 Registry (commit 434284daf): `SwapSurface` is replaced by a `pinned_surface` flag, which
  only the pinned-panel toggle reads. `newest_swap_client` is removed. The attached-Clients state
  counts only a reported pinned GUI window. Verify: `cargo nextest run -p mbv-daemon` passes.
- [x] 16.3 Hello (commit f623de574): a TUI advertises `pinned-surface` only when it runs pinned. No
  Client advertises `pin-swap`. `ClientHelloClaims.pin_swap` becomes `pinned_surface: bool`, and
  `CtrlHello::with_pin_swap` becomes `with_pinned_surface`. `CTRL_CAP_PIN_SWAP` stays defined as a
  retired name. The committed Hello fixtures are unchanged. Verify:
  `cargo nextest run -p mbv-ctrl -p mbv-remote-player` passes (114 tests).
- [x] 16.4 Client lifecycle (commit f61ab91d6): the `ClientLifecycle` swap variants, the
  `SwapPrepared` reply, the TUI prepare and quit handlers, the swapped-out exit flag, the TUI token
  forwarding, and the TUI token claim are removed. Teardown takes no exit kind. Verify:
  `cargo nextest run -p mbv-client-core -p mbv-tui -p mbv-gui -p mbv-remote-player` passes (1873
  tests).
- [x] 16.5 Config (commit d10a43492): the `[panel] terminal` key is removed. `[panel] pin_terminal`
  stays, because the TUI's pinned launch reads it. Verify: `cargo nextest run -p mbv-config` passes.
- [ ] 16.6 Protocol vocabulary: `CtrlCmd::SwapPrepared`, `CtrlEvent::SwapPrepare`, `CtrlEvent::SwapQuit`,
  `PlayerEvent::SwapPrepare`, `PlayerEvent::SwapQuit`, and `CTRL_CAP_PIN_SWAP` stay on the wire.
  Removing them is a protocol change. `docs/recipes.md` (step 1) requires a `CTRL_PROTOCOL_VERSION`
  bump for a removal, and a bump needs explicit user approval. Open: the user decides the bump.
- [x] 16.7 Specs and docs: the `pin-swap` delta is rewritten (REMOVED, MODIFIED, ADDED). The
  `pinned-launch` delta drops the `[panel] terminal` key. Design D13, the proposal, `CONTEXT.md`,
  `docs/architecture/gui-client.md`, and `docs/architecture/owner-client-operation-split.md` follow
  the removal. ADRs 0033 and 0044 get dated amendments. Not updated in this change: the main specs
  `tui-launch-state`, `daemon-lifecycle`, `owner-actions`, and `ctrl-protocol-conformance` still
  name the swap in some requirements. They need delta entries before sync.
- [x] 16.8 Gates: `make format`, `make checks`, `make test` (3750 tests), and
  `make check-code-file-lines` pass after the last code commit of this group.

## 17. Tray Show/Hide item

- [x] 17.1 Add a Show/Hide item to the Tray menu (user request 2026-12-01). It is shown while a
  pinned surface is attached, and it sends the same `TransportCommand::TogglePanel` the left click
  sends, so it reaches the one resolver of design D12. The label reads Show or Hide from the
  window's reported hidden state (Show/Hide for a TUI panel), so the Owner keeps a hidden fact
  (follow-up of the same request). Add the matching requirement to the
  `local-daemon-tray` delta. Verify: the item toggles a pinned GUI window and a pinned TUI panel.

## 18. Show after hide

- [x] 18.1 Fix the live defect of 2026-12-01: a second `mbv --toggle` left the pinned window
  hidden. A frame presented while the panel is hidden hung the GPU driver's FIFO present, so
  the event loop stopped. The shell's frame gate (`window/pin/visibility.rs`, design D12 *The
  window while hidden*) presents no frame while the panel is hidden, requests no frame on
  show (the first frame waits for the layer-shell configure), and shows a hidden panel before a Pin. Verify live: hide and show twice; unpin while
  hidden, then pin.

## Workflow follow-up

- Prerequisite outside this repository: the pinwin `embed` library (design D2) in tag `v0.5.0`,
  and its hide, show, and toggle calls in tag `v0.5.1` (design D12). Each is a pinwin change in
  `~/Dev/pinwin`; the user authorized both. Task group 9 waits for `v0.5.0`, and row 12.7 for
  `v0.5.1`.
- Manual checks for the user: a compositor key bound to `mbv --toggle` hides and shows the
  pinned window, the strip is released while hidden, the Tray left click does the same, and a
  show after a hide paints at once (design D12 risk).
- Sync the delta specs into `openspec/specs/` and archive the change only when the user approves
  the PR for merge, as the last commit before the merge.
