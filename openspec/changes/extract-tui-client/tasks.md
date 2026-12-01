# Tasks

The groups run in order. Group 1 creates the TUI repository from the current `main` and records the
pinned revision. Group 2 removes the four crates. Group 3 removes the Pin swap and pinned-panel code
from the shared crates and bumps the protocol. A unit may leave the workspace unable to build, as long
as it records what the next unit must fix in its commit message. Run every `make` target in the
foreground and wait for it. The gates for the whole change are `make format`, `make checks`, and
`make test`.

## 1. The TUI repository

- [ ] 1.1 Record the `main` commit hash as `TUI_PIN_REV` in the commit message of the first
  commit of this group, and check that `add-gui-pin-window` is merged or archived (its directory is
  under `openspec/changes/archive/` or its code is on `main`). The pinned commit must be reachable
  on the GitHub remote, because cargo fetches the git dependencies by `rev` from it: confirm it is
  an ancestor of `origin/main`, and if it is not, stop and ask the user to push `main` before this
  group continues. Verify with `git rev-parse HEAD`,
  `git merge-base --is-ancestor HEAD origin/main && echo pushed`, and
  `ls openspec/changes/archive | rg add-gui-pin-window`.
- [ ] 1.2 Create `~/Dev/mbv-tui` from a fresh clone of this repository, filtered with
  `git filter-repo` to `crates/mbv-tui`, `crates/mbv-components`, `crates/mbv-render`, and
  `crates/mbv-tui-support`. If `git filter-repo` is not installed, copy the four crates into one import
  commit that names `TUI_PIN_REV`. Verify with `git -C ~/Dev/mbv-tui log --oneline | wc -l` and
  `ls ~/Dev/mbv-tui/crates`.
- [ ] 1.3 Write `~/Dev/mbv-tui/Cargo.toml` as a workspace of the four crates, with a copy of
  `[workspace.lints]` and `[workspace.package]` from this repository, and set every `mbv-*` dependency
  of the four crates to `git = "https://github.com/slatkin/mbv"` with `rev = TUI_PIN_REV`. Copy
  `rust-toolchain.toml`, `clippy.toml`, and `.config/nextest.toml` (this repository has no `rustfmt.toml`:
  it uses stock `cargo fmt`). Verify with
  `cargo metadata --no-deps` in that directory.
- [ ] 1.4 Add a Makefile to `~/Dev/mbv-tui` with `checks`, `format`, `test`, and `build`, copied from
  this repository's flags. Move `docs/architecture/tui-frontend.md`,
  `interactive-tui-component-map.md`, `interactive-surface-ledger.md`, and
  `crates/mbv-tui/AGENTS.md` into it, and write a short `AGENTS.md` and `README.md` that state the
  pin, how to bump it, and that the repository is parked. Copy the removed specs named in this
  change's REMOVED deltas to `docs/specs/<capability>/spec.md`. Verify the files exist.
- [ ] 1.5 Build and test the TUI repository at the pin: run `make checks`, `make test`, and
  `make build` in `~/Dev/mbv-tui`, and fix only the repository's own wiring (paths, workspace
  inheritance, feature names). Verify all three exit 0 and `target/debug/mbv-tui --version` prints a
  version.
- [ ] 1.6 Add the TUI-owned CLI at the pin: confirm `mbv-tui -q`, `--pin`, `--toggle`,
  `--swap-panel`, `--open`, and `--help` are still the TUI's own code in `startup.rs`, and that `-q`
  uses `mbv_daemon::signal_owner` and `mbv_config::owner_lock_path`. Verify with
  `rg -n 'signal_owner|owner_lock_path' ~/Dev/mbv-tui/crates/mbv-tui/src`.

## 2. Remove the four crates

- [ ] 2.1 Delete `crates/mbv-tui`, `crates/mbv-components`, `crates/mbv-render`, and
  `crates/mbv-tui-support`. Remove them from `members` and `default-members` in the root
  `Cargo.toml`. Verify with `cargo metadata --no-deps | jq '.packages[].name'`: none of the four names
  appears.
- [ ] 2.2 Remove `ratatui`, `crossterm`, `tuirealm`, `ratatui-image`, `tui-scrollbar`, and any other
  `[workspace.dependencies]` entry that no remaining crate uses. Find the unused entries with
  `rg -n '<name>\.workspace|<name> =' crates/*/Cargo.toml`. Verify the lockfile no longer lists the
  five named crates, with `rg -n 'name = "(ratatui|crossterm|tuirealm|ratatui-image|tui-scrollbar)"' Cargo.lock`
  returning nothing.
- [ ] 2.3 Remove the make targets and CI steps that name the four crates, and change `make run`,
  `make build`, and the release build to `-p mbv-owner -p mbv-gui` (Makefile lines that build
  `mbv-tui`). Leave the packaging for group 4. Verify with `make checks` and `make test` passing, and
  record in the commit message that the install targets still name `mbv-tui` until 4.1.
- [ ] 2.4 Run `make format`, `make checks`, and `make test`. Fix compile and lint failures that the
  deletion exposes in shared crates (for example, a `dev-dependency` or a doc link that names a
  removed crate). Do not change behavior. Verify the three commands exit 0.

## 3. Remove Pin swap and the pinned panel from the shared crates

- [ ] 3.1 In `mbv-ctrl`, remove `CtrlEvent::SwapPrepare`, `CtrlEvent::SwapQuit`,
  `PlayerEvent::SwapPrepare`, `PlayerEvent::SwapQuit`, `CtrlCmd::SwapPrepared`, `CTRL_CAP_PIN_SWAP`,
  `CTRL_CAP_PINNED_SURFACE`, `ClientHello::with_pinned_surface`, and `supports_pinned_surface`.
  Remove the `OwnerAction` CLI helpers `help`, `from_cli_flag`, and `ALL`, and delete the two flag
  tests in `crates/mbv-ctrl/tests/ctrl/handshake.rs` that exercise them: their only reader was the
  `mbv-tui` CLI. Keep `cli_flag`: `restart_required_too_old` in `mbv-remote-player` formats it into
  the user-facing restart error. Keep `OwnerAction::SwapPanel` unchanged — it is the Tray's Pin and
  Unpin of the GUI window, and its wire value `swap-panel` stays, as `open-terminal` and
  `swap_token` do — plus `OwnerAction::Open`, `OwnerAction::TogglePanel`, `RunOwnerAction`,
  `CTRL_CAP_OWNER_ACTION`, `CTRL_CAP_PINNED_WINDOW` with the pinned-window wire items
  (`ReportPinnedWindow`, `TogglePinnedWindow`, `SetPinnedWindow`), `swap_token`, and
  `SWAP_TOKEN_ENV`, and change the swap-token doc comments to say they admit an Open-launched
  Client. Set `CTRL_PROTOCOL_VERSION` to 11 and write the version history in the doc comment of
  `protocol.rs` as the `ctrl-protocol` delta states. Verify with `make checks PKG=mbv-ctrl` (it may
  fail in other crates; record which).
- [ ] 3.2 Open `protocol/ctrl/v11/`: copy `protocol/ctrl/v10/` to `v11/`, delete the fixtures for the
  removed items (`commands/SwapPrepared.json`, `events/SwapPrepare.json`, `events/SwapQuit.json`,
  `events/Player.SwapPrepare.json`, `events/Player.SwapQuit.json`, `hello/pin-swap.json`,
  `hello/pinned-surface.json`), and keep the fixtures of every retained item
  (`commands/RunOwnerAction.SwapPanel.json`, `commands/RunOwnerAction.TogglePanel.json`,
  `commands/ReportPinnedWindow.json`, the `SetPinnedWindow` and `TogglePinnedWindow` events with
  their `Player.*` twins). Regenerate the schemas there as `docs/recipes.md` (*Add a ctrl protocol
  variant*) says, and update the README's version. Leave `protocol/ctrl/v10/` unchanged. Update
  `crates/mbv-ctrl/tests` to the v11 directory. Verify with `make test PKG=mbv-ctrl`, and
  `git diff --stat protocol/ctrl/v10` showing no change.
- [ ] 3.3 In `mbv-daemon`, rename `event_loop/pin_swap.rs` to `event_loop/open_launch.rs` and reduce
  it to the window launch machine it already is: keep the launch slot, the busy refusal, the
  10 second deadline, the child-exit abandon, the admission completion, `PendingOpenToken` (renamed
  from `PendingSwapToken`), and the admission exception. Keep both launch flavors — `Open` starts
  `mbv`, and the pinned flavor starts `mbv --pin` for the Tray's Pin with no GUI window attached —
  renaming `SwapDirection` and its variants for the Open launch rather than deleting them. Remove
  `TogglePanelHook` and the `PinnedSurfaceTarget::Panel` arm of `toggle_pinned_surface` (no Client
  can claim `pinned-surface` in v11), the retired `SwapPrepared` logging in `control.rs`, and the
  `SwapPrepare`/`SwapQuit` control-event arms in `control_events.rs`, `core_ctrl_spawn.rs`,
  `ctrl.rs`, `run.rs`, `core.rs`, and `lib.rs` that the variant removal leaves. Update the tests in
  `tests/loop.rs` and `core_ctrl_spawn/tests.rs`. Verify with `make test PKG=mbv-daemon`.
- [ ] 3.4 In `mbv-desktop`, remove `launch::toggle_panel` and `launch::terminal_prefix` with their
  tests: the first served the pinned TUI panel's pinwin toggle and the second the Unpin terminal
  launch, and neither has a reader left. Drop the pinned-TUI-panel cases of the tray's
  pinned-surface state (the `Panel` case of `PinnedSurfaceState` and its `Show/Hide` label rule).
  Keep everything else: the Pin and Unpin item, the Show/Hide item, the left click,
  `TransportCommand::TogglePanel`, Open, Quit, the transport items, `detach`, and `notify`. Update
  `tray.rs` and `launch/tests.rs`. Verify with `make test PKG=mbv-desktop`.
- [ ] 3.5 In `mbv-owner`, rename `launch_swap_command` and `swap_argv` for the Open launch, and
  remove the `toggle_panel` hook wiring in `local_daemon.rs` (the `mbv_desktop::launch::toggle_panel`
  import and the hook argument), which only served a pinned TUI panel. The held `mbv` program, the
  `Open` and `OpenPinned` branches with the inode check, and the detached launch stay. Update the
  `local_daemon.rs` tests to the renamed builder. Verify with `make test PKG=mbv-owner`.
- [ ] 3.6 In `mbv-remote-player`, remove the pinned-surface Hello claim in `connect.rs` and
  `connect/handshake.rs` (`with_pinned_surface` and the `pinned_surface` claim field), the
  `CtrlEvent::SwapPrepare` and `CtrlEvent::SwapQuit` arms in `connect.rs` that forward to the
  `PlayerEvent` variants 3.1 removes, and the matching tests in `connect/tests/hello.rs`. Keep the
  pinned-window claim (`with_pinned_window` and the `pinned_window` field), the swap token claim, and
  `run_local_owner_action`. Verify with `make test PKG=mbv-remote-player`.
- [ ] 3.7 In `mbv-client-core`, remove the pinwin argument builders and `PanelReserveMode`
  (`pin.rs`: `PinnedSettingRequest`, `pinned_width_argv`, `set_edge_argv`, `set_gutters_argv`,
  `set_reserve_argv`, `size_arg`, `focus_ring_arg`, `collapsed_reserve`, `spawn_pinned_request`,
  `PINNED_REQUESTS`), `claim_panel_identity` and `is_pinned` (which also feeds the `pinned_surface`
  Hello claim in `owner_link.rs`), `state/pinned_request.rs`, the pinned cases of `panel_focus.rs`,
  the `pinned_width` field, `pinned_view_toggle`, `request_pinned_view`, `apply_pinned_view`, and the
  `is_pinned()` branch of `cycle_panel_mode` (`dispatch/action.rs`), the `SwapPrepare` and `SwapQuit`
  arms in `dispatch/session/player_event.rs`, and the pinned-request seams in `dispatch/settings.rs`,
  `client_core.rs`, and `app_stub/test_reads/presentation.rs`. The merged tree has no `pin/swap.rs`
  and no `tests/pin_swap.rs`: `add-gui-pin-window` removed them. Reduce
  `collapse_pinned_view_after_play` to the `user_play_epoch` increment that `add-gui-pin-window` adds
  to it, and rename it for the epoch: the GUI pin window's play-collapse reads that counter
  (`gui-pin-window`, *A play from the Full view returns to the Queue view*), so the increment and its
  call sites stay. Keep `claim_swap_token` and `swap_token`, in a module named for the Open token.
  Where a removal breaks a reader in `mbv-gui`, delete the reader if it only served the TUI, and keep
  the item if the GUI needs it. Verify with `make checks PKG=mbv-client-core` and
  `make checks PKG=mbv-gui`.
- [ ] 3.8 Change every user-facing message that tells the user to run `mbv -q`
  (`crates/mbv-client-core/src/app/owner_link.rs` twice, the five shutdown-failure messages in
  `crates/mbv-client-core/src/app/dispatch/run_loop/teardown.rs`, `crates/mbv-remote-player/src/error.rs`,
  `crates/mbv-gui/src/attach.rs`, and the matching assertion in `crates/mbv-gui/tests/attach.rs`) to
  say: stop the Owner with the Tray's Quit item, or end the `mbv-owner` process. Keep the
  `did not respond within timeout` fragment the teardown test asserts, and keep comments that explain
  history. Verify with `rg -n 'mbv -q' crates --glob '!**/tests/**'` returning only comments, and with
  `make test PKG=mbv-client-core`, `make test PKG=mbv-remote-player`, and `make test PKG=mbv-gui`.
- [ ] 3.9 In `mbv-config`, remove `PanelConfig.width`, `width_expanded`, and `pin_terminal` with
  their parsing (the `[panel] terminal` key already left with `add-gui-pin-window`),
  `TuiLaunchState` and its loader, saver, and path
  (`launch_state.rs`), and the whole `ui_state_reset.rs` module with its tests
  (`clear_saved_ui_presentation_state` has no reader outside the TUI: confirm with
  `rg -n clear_saved_ui_presentation_state crates`). Keep `GuiLaunchState`. Verify with
  `make checks PKG=mbv-config`.
- [ ] 3.9a Add one test that pins `Panel keys from earlier versions are ignored`: a config file that sets
  `[panel] width`, `width_expanded`, `terminal`, and `pin_terminal` loads with no warning, and after
  `save_config_settings` the four keys are still in the file. Name the
  contract in the test's doc comment. Verify with `make test PKG=mbv-config`.
- [ ] 3.10 In `mbvd`, remove the references that the grep for `SwapPrepare`, `swap_command`,
  `TogglePanel`, and the Pin swap capabilities found in `crates/mbvd/src/main.rs`. Verify with
  `make checks PKG=mbvd`.
- [ ] 3.11 Run `make format`, `make checks`, and `make test`. Verify all exit 0 and that
  `rg -n -i 'pin.swap|SwapPrepare|SwapQuit|pinned-surface' crates protocol/ctrl/v11` returns only
  history comments and the `swap_token` field, and that
  `rg -n 'claim_panel_identity|PanelReserveMode|PinnedSettingRequest|PinnedRequestPending|pinned_request_pending|drain_pinned_requests|pinned_width_argv|set_edge_argv|set_gutters_argv|set_reserve_argv|focus_ring_arg|claimed_socket|collapse_pinned_view' crates`
  returns nothing. The names `swap-panel` and `TogglePanel`
  stay in live code: they are the Tray's Pin and Unpin of the GUI window and the pinned-window
  toggle, not Pin swap vocabulary.

## 4. Packaging and CI

- [ ] 4.1 Move `[package.metadata.deb]` from the removed `crates/mbv-tui/Cargo.toml` (read it from
  `git show HEAD~N:crates/mbv-tui/Cargo.toml`, where `N` is the group 2 commit) into
  `crates/mbv-gui/Cargo.toml`, without the `mbv-tui` asset, and with the asset paths adjusted to the
  crate directory. Remove `mbv-tui` from the Makefile `install` and `uninstall` targets. Verify with
  `make build` and `cargo deb -p mbv-gui --no-build` producing `target/debian/mbv_*.deb` that holds
  `/usr/bin/mbv` and `/usr/bin/mbv-owner` and no `mbv-tui`.
- [ ] 4.2 Update `.github/workflows/build.yml`: the tarball step drops `mbv-tui`, the deb step runs
  `cargo deb -p mbv-gui`, the `/usr/bin/mbv-tui` assertion becomes an assertion that the `.deb` holds
  `/usr/bin/mbv-owner`, and the unsafe audit comment block drops the `mbv-tui` entries. Update
  `PKGBUILD` and `PKGBUILD-git` to install `mbv`, `mbvd`, and `mbv-owner` only and to drop the `pinwin`
  optdepends line. Verify with `rg -n 'mbv-tui|pinwin' PKGBUILD PKGBUILD-git .github Makefile` returning
  nothing.
- [ ] 4.3 Run `make format-check` and `make check-code-file-lines`. Verify both exit 0.

## 5. Documentation and ADR

- [ ] 5.1 Rewrite `CONTEXT.md`: remove the terms *TUI Client*, *TUI launch state*, *Reset UI State*,
  *Pin swap*, *Pinned panel*, *Pinned launch*, *Pin terminal*, *Panel gutter*, *Panel reserve*,
  *Panel mode*, and *Panel focus*, and rewrite every remaining term that names the TUI or the
  `mbv-tui` program (*Local process*, *Owner action*, *Owner program*, *Client*, *Client core*,
  *Breakpoint class*, and the mentions in *Service-independent startup*). Keep the *Avoid* lines of the
  terms that stay. Verify with `rg -n -i 'tui|mbv-tui|pin swap|pinned panel' CONTEXT.md` returning only
  deliberate history.
- [ ] 5.2 Rewrite `AGENTS.md`: the overview, the workspace tree (drop the four crates), the
  architecture table (drop the TUI rows), the *Key Concepts*, *Common Patterns*, *Shared core*, and
  *Tests* sections where they name the TUI, and the `crates/mbv-tui/AGENTS.md` pointer. Rewrite
  `README.md`'s first paragraph and `docs/recipes.md`'s TUI steps and proofs. Verify with
  `rg -n -i 'mbv-tui|tuirealm|ratatui' AGENTS.md README.md docs/recipes.md crates/mbv-gui/AGENTS.md`
  returning nothing.
- [ ] 5.3 Write `docs/adr/0046-the-tui-client-lives-in-its-own-repository.md` after reading
  `docs/adr/README.md`. It records the decision, the reason, and the pin model, states no protocol
  version or branch status, and points at `ctrl-protocol` for the version. Add a one-line pointer to it
  in ADRs 0042 and 0043 without changing their text. Verify the file exists and `rg -n '0046' docs/adr`
  lists the two pointers.
- [ ] 5.4 Update `docs/invariants/` and `docs/architecture/` files that name the removed crates or the
  Pin swap (find them with `rg -l -i 'mbv-tui|mbv-components|mbv-render|pin swap' docs`). Verify the same
  search returns only ADRs and deliberate history.
- [ ] 5.5 Run `openspec validate extract-tui-client` and confirm it reports the change valid. Run
  `make format`, `make checks`, and `make test` one last time. Verify all four exit 0.

## 6. Spec sweep

Each task writes one delta file `specs/<capability>/spec.md` per capability it names, by the sweep rule
in `design.md` (D11), using the matching entry in `spec-sweep.md` as the lead and reading the main spec
in full first. A task is done when every capability it names has a delta, or a recorded reason in the
commit message that it needs none. Verify each task with `openspec validate extract-tui-client`
(exit 0) and a read of every match of
`rg -n -i '\bTUI\b|mbv-tui|terminal' openspec/changes/extract-tui-client/specs/<capability>/spec.md`.
A match is allowed in a REMOVED or RENAMED requirement header, in its Reason or Migration, and in a
scenario name the validator forces the delta to keep. Every other match is a defect the task fixes.
ADDED and MODIFIED requirement and scenario bodies use Client wording.

- [ ] 6.1 Daemon and playback family: `local-daemon-stay-alive`, `local-daemon-single-instance`,
  `local-daemon-thin-client`, `daemon-disconnect-handling`, `daemon-multi-connection`,
  `local-owner-mpris`, `emby-remote-play`, `cast-session-control`, `daemon-playback-intents`,
  `pipe-playout-latency`, `playback-resume`, `player-target-locality`, `non-audio-fall-through`,
  `unified-playback-queue`, `owner-playback-output`, `queue-handoff`, `remote-queue-disconnect`, and
  `named-queues`. Replace every `mbv -q` with the Tray's Quit item or an end of the `mbv-owner` process,
  to match task 3.8.
- [ ] 6.2 Startup, Service, logging, toast, and key specs: `service-independent-startup`,
  `service-management`, `audiobookshelf-progress-refresh`, `audiobookshelf-service-setup`,
  `application-logging`, `toast-notification-semantics`, `feed-subscriptions`, `configurable-keybinds`,
  `semantic-input-arbitration`, and `client-interaction-core`. Keep the `pinned-launch` requirement
  *Retired pinned width keybinding* where it is.
- [ ] 6.3 Presentation specs, part one: `shared-list-components`, `ui-design-language`,
  `ui-design-system`, `canonical-media-lists`, `library-panel`, `library-list-hero`,
  `music-library-hero`, `queue-playback-panel`, and `queue-canonical-list`.
- [ ] 6.4 Presentation specs, part two: `playlist-management`, `context-menu`,
  `media-list-multi-select`, `twitch-url-playback`, `stable-music-library-grouping`,
  `ast-grep-tripwires`, `system-audio-visualizer`, `idle-feed-rotation`, `sessions-sidebar`,
  `global-search-sidebar`, `inline-library-search`, and `grouped-music-tree-browser`.
- [ ] 6.5 Destination specs: `tv-tree-browsing`, `tv-letter-filtering`, `tv-library-content-modes`,
  `feeds-service-wide-list`, `artist-keyboard-navigation`, `audiobookshelf-podcast-library-ui`,
  `audiobookshelf-podcast-browsing`, `audiobookshelf-book-browsing`, `destination-latest-modes`,
  `home-latest-sections`, `emby-library-aggregation`, `feed-home-video-group-view`,
  `item-library-navigation`, and `service-browse-dispatch`.
- [ ] 6.6 GUI specs: `gui-client`, `gui-settings-screen`, and `gui-queue-chooser`. Write these after
  `add-gui-pin-window` is archived, so that each delta starts from the main spec that already holds that
  change's text for `gui-client` and `gui-settings-screen`.
- [ ] 6.7 Run `openspec validate extract-tui-client` and `rg -l -i '\bTUI\b|mbv-tui' openspec/specs`
  after a trial sync of the deltas into a scratch copy of `openspec/specs` (copy the directory into
  `.pi/scratch`, apply the deltas there by hand-checking each REMOVED and MODIFIED header against it).
  Verify the listed files are only specs that deliberately keep TUI history.

