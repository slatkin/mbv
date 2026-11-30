# Tasks

## 1. Control layer

- [x] 1.1 Add a `Stop` glyph to `ControlGlyph` in `crates/mbv-gui/src/window/components/control/glyph.rs`; verify `make checks PKG=mbv-gui` compiles.
- [x] 1.2 Add an `IconButtonTone::Danger` (red theme role) in `control/icon_button.rs` and its stylesheet rule; verify the stylesheet regeneration step in `crates/mbv-gui/AGENTS.md` runs clean and `make checks PKG=mbv-gui` passes.

## 2. Panel

- [x] 2.1 Add a `stop` handler to `ControlRowHandles` and wire it with `press_act(... QueuePlaybackTargetId::Stop)` in `queue_playback_panel.rs`; verify it compiles.
- [x] 2.2 Paint the Stop `IconButton` (`Toolbar` look, `Danger` tone, `Muted` when `availability.stop` is false) directly after play/pause in `art_stage.rs`; verify `make checks PKG=mbv-gui` passes.
- [x] 2.3 Add one test that a press on the Stop target emits `PlaybackRequest::Stop` when available and nothing when unavailable (extend the existing `leaves.rs` press tests; name the contract: Stop intent and its gating); verify `make test PKG=mbv-gui` passes.

## 3. Remote end-of-session check

- [x] 3.1 Read the Emby Session and Cast stop paths in the Owner and confirm `Player::stop` ends the remote session; record the finding in design.md D6, and verify by a cited code path. A defect found is fixed in this task.

## 4. Docs

- [ ] 4.1 Run `make format` and `make check-code-file-lines`; verify both are clean.
