# Proposal

## Why

The GUI Client works around two engine gaps that `dioxus-native` 0.8.0-alpha.4 on Blitz
0.3.0-beta.6 closes. Blitz had no pointer capture, so every drag routes its moves through
listeners at the app root and loses the release outside the window. Blitz had no
`ResizeObserver`, so every measured box re-measures through an async `get_client_rect` after each
presented frame. That is at least one frame late, and the window must stay highly responsive.
The new stack also fixes the hit-test panic that the launch copy's `G-Hit` resolve guards against.

This change lands after `gui-component-architecture` merges and archives, and it works against
the structure that change leaves: `components/gesture.rs`, the PANEL BASE divider, and the LIST
BASE viewport.

## What Changes

- Move the window stack to `dioxus-native` 0.8.0-alpha.4 and Blitz 0.3.0-beta.6, with its peers
  (`parley` 0.13, `anyrender` 0.15, `usvg` 0.50, `winit` 0.31.0-beta.4). The `vello-hybrid`
  renderer feature is now named `vello-gpu`. It is the same renderer.
- Re-sync the launch copy (`window/launch.rs`) with alpha.4's `launch_cfg_with_props` and
  `DioxusNativeApplication`, and take Blitz's parallel style traversal.
- Retire the `G-Hit` pre-hit resolve. Blitz beta.6 skips a dropped node in the hit test.
- **BREAKING (behaviour)**: every drag (a Queue row, the scrubber, the two dividers) captures the
  pointer on the element that owns it (the Queue at the drag threshold, so clicks on row
  controls still work; the scrubber and the dividers on the press). A drag follows the pointer outside the window and ends
  on the release there. A pointer that leaves the window no longer cancels a drag. The app-root
  drag listeners and the `DividerDrag` root store go.
- Every size measure (the container size, the top bar and tab strip widths, the `Truncate`
  width, the LIST BASE measured viewport, the player stage) reads `onresize` and no longer
  re-measures after each frame. The cursor reveal re-runs on the list's `onresize`. The
  `LayoutEpoch`, its bump, and the frame change fact that only the bump reads go.
- Fix the API breaks: `BlitzPointerId` is now a struct, and blitz-shell's `handle_winit_event`
  takes the event loop first. Parley 0.13 keeps every item mbv uses.
- Update ADR 0039 (by amendment), `docs/architecture/gui-client.md`'s gap table, and the
  `dioxus-native-blitz` skill.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-client`: "One drag gesture serves every drag" covers the dividers, and a drag continues
  outside the window and ends on the release there. "The window content follows a resize" adds
  that a box's measured layout follows its own size change, not only a surface resize, with no
  wait for a later presented frame.

## Impact

- Code: `crates/mbv-gui` only. The pins in its `Cargo.toml`, the profile entries in the root
  `Cargo.toml` (`anyrender_vello_hybrid` becomes `anyrender_vello_gpu`), the launch copy, the
  drag gesture, the divider, the measure helpers in `window/layout.rs`, `window/truncate.rs`, and
  the headless test helpers that build a `BlitzPointerEvent`.
- Dependencies: the whole Dioxus/Blitz/wgpu tree in `Cargo.lock`.
- No persisted data and no ctrl protocol change. The TUI and `mbv-client-core` do not change.
- Order: after `gui-component-architecture` is archived, because this change modifies a
  requirement that change adds.
