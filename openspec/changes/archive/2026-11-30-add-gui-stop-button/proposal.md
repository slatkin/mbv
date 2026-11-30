# Proposal

## Why

The GUI playback panel has pause but no stop. Pause leaves the playback session alive on a remote
server (an Emby Session or a Cast receiver), and the GUI gives the user no way to end it. The Stop
intent, its pointer target, and its availability flag already exist in the Client core and the GUI
bridge. Only the control is missing.

## What Changes

- The GUI Client's expanded playback panel paints a Stop control in the transport row, directly
  after the play/pause control.
- The Stop control is red and has the size of the seek controls, not the size of the play/pause
  control.
- A press on Stop ends playback on the shown queue's output, through the existing Stop request.
- A Stop control with no active playback does not act and paints in the muted state.
- No change to the TUI, the collapsed rail, the strip, keybindings, or the Owner protocol.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `queue-playback-panel`: adds a requirement for the GUI Stop control (placement, size, colour
  role, availability, and press behaviour).

## Impact

- `crates/mbv-gui`: the expanded panel's transport row (`window/components/queue_playback_panel/art_stage.rs`,
  `queue_playback_panel.rs`), the icon-button tone set and glyph set under `window/components/control/`,
  and the press-act wiring.
- No change in `mbv-client-core`, `mbv-surfaces`, `mbv-ctrl`, or the Owner. The `Stop` request,
  `QueuePlaybackTargetId::Stop`, and `availability.stop` already exist.
- No new dependency.
