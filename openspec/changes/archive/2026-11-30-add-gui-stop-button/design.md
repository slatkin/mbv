# Design

## Context

See proposal.md for motivation. The plumbing exists: `PlaybackRequest::Stop` dispatches
`PlaybackIntent::Stop` in `mbv-client-core`; the GUI press map in `crates/mbv-gui/src/leaves.rs`
already resolves `QueuePlaybackTargetId::Stop` when `availability.stop` holds; the projection sets
`stop` from the active playback state. Nothing in the GUI paints a control that targets it.
The expanded transport row (`art_stage.rs`) paints the play/pause circle (`IconButtonLook::Play`),
then a group of 30 px `Toolbar` controls: previous, back 10, forward 30, next.

## Goals / Non-Goals

**Goals:**
- Paint one Stop control in the expanded panel's transport row.
- Reuse the existing Stop request, target id, and availability.

**Non-Goals:**
- No Stop in the collapsed rail or the strip (they stay play/pause and next).
- No new keybinding, TUI change, confirmation prompt, or Owner protocol change.

## Decisions

**D1. Reuse the `Toolbar` icon-button look.** It is the 30 px square the seek and skip controls use,
so "same size as the seek buttons" holds by construction. Alternative: a new look with its own size;
rejected, because it can drift from the seek size.

**D2. Add a `Danger` icon-button tone mapped to the theme's red role.** Existing tones have no red.
The theme already carries `Red` (`window/theme.rs`); the tone reads that token. The `Muted` tone
paints the unavailable state, as for previous and next. Alternative: inline colour on the call
site; rejected, because tones are the control layer's one colour seam.

**D3. Add a `Stop` glyph (a filled square) to `ControlGlyph`.** Matches the lucide set the other
glyphs use.

**D4. Placement: a new control directly after the play/pause button, before the skip group.** The
user asked for "next to the play/pause button". It goes in the row's leading cluster, outside the
`transport` group, so the gap between play/pause and Stop equals the row gap.

**D5. Wire a `stop` press act in `ControlRowHandles`** with `RegionTarget::QueuePlayback(Stop)`,
like the other handlers. Availability gating stays in the existing `leaves.rs` arm; the tone uses
the same `availability.stop` flag the panel already receives for previous and next tones.

**D6. Stop ends the session.** A user or keybind Stop reaches the Owner's `handle_stop`, which calls
`stop_active_output(..., StopScope::Everything)`. The Local arm calls `Player::stop`. The Emby
Session arm sends the Emby transport Stop command, ending the device session through
`POST /Sessions/{id}/Playing/Stop`. The Cast arm sends
`device.media.stop(transport_id, media_session_id)` to end receiver media; it does not merely
pause. A literal `Player::stop` is therefore local-run only, and D6 does not claim that
`Player::stop` itself directly ends a remote session. This is the same behaviour the existing
`stop` keybind path has. The spec states the user-visible result, not the mechanism. Citations:
`crates/mbv-player/src/proxy.rs:115` → `crates/mbv-remote-player/src/lib.rs:380` sends
`PlaybackIntentAction::Stop`; `crates/mbv-daemon/src/control/playback.rs:270` →
`crates/mbv-daemon/src/control.rs:284` `handle_stop` → `crates/mbv-daemon/src/cast.rs:289`
`stop_active_output(..., StopScope::Everything)`; Emby:
`crates/mbv-daemon/src/cast.rs:603-608` → `crates/mbv-daemon/src/emby_session/command.rs:157,170-172`
→ `POST /Sessions/{id}/Playing/Stop`; Cast: `crates/mbv-daemon/src/cast.rs:550-581` →
`crates/mbv-cast/src/client.rs:319-324` → `device.media.stop(transport_id, media_session_id)`.

## Risks / Trade-offs

- [Stop is destructive and sits next to play/pause] → Red tone and separate size mark it; no
  confirm prompt, to match the keybind.
- [A remote output may keep its session after Stop if the output driver does not end it] → The
  task list includes a check of the Emby Session and Cast stop paths in the existing Owner code;
  a defect found there is a bug fix, not a change in this design.
