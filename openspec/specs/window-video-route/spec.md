# window-video-route Specification

## Purpose

The window video route capability gives the GUI Client a Queue footer toggle for playing local video inside the GUI window instead of an external `mpv` window, and hands off an active local video playback run seamlessly between the two hosts when toggled.

## Related

- [ADR 0032: mpv Runs in a Child Process](../../../docs/adr/0032-mpv-runs-in-a-child-process.md)
- [ADR 0039: The GUI Client Renders With Dioxus Native on Blitz](../../../docs/adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)
- [ADR 0042: The Client Core Names No Client](../../../docs/adr/0042-the-client-core-names-no-client.md)
- [ADR 0050: The GUI Window Can Host a Video Playback Run](../../../docs/adr/0050-the-gui-window-can-host-a-video-playback-run.md)
- [Window video route](../../../CONTEXT.md#window-video-route)
- [Playback output](../../../CONTEXT.md#playback-output)
- [Playback run](../../../CONTEXT.md#playback-run)
- [Player owner](../../../CONTEXT.md#player-owner)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Client core](../../../CONTEXT.md#client-core)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [gui-queue-chooser](../gui-queue-chooser/spec.md)
- [gui-settings-screen](../gui-settings-screen/spec.md)
- [owner-playback-output](../owner-playback-output/spec.md)
- [22 The mpv child never outlives the Owner process and never serves two runs](../../../docs/invariants/22-mpv-child-never-outlives-the-owner.md)
- [25 The observed active slot is the slot the output plays](../../../docs/invariants/25-observed-active-slot-follows-the-output.md)
- [36 Start slot follows the run](../../../docs/invariants/36-start-slot-follows-the-run.md)
- [44 A submitted run reports nothing until it loads its file](../../../docs/invariants/44-a-submitted-run-reports-nothing-yet.md)

## Requirements

### Requirement: The Queue footer carries the video-in-window toggle

The GUI Client SHALL show a pointer-only video-in-window toggle on the leading edge of the Queue footer bar, immediately after the Speaker control, when the Wayland compositor supports the window video route, and SHALL omit it otherwise. The control SHALL reflect `[mpv] video_in_window`, carry no keyboard chord, and persist changes to configuration across launches.

#### Scenario: Toggle shown on a supported Wayland compositor

- **GIVEN** the GUI window runs on a Wayland compositor that supports the window video route
- **WHEN** the Queue footer paints
- **THEN** the leading edge shows the video-in-window toggle after the Speaker control, reflecting the current `video_in_window` setting

#### Scenario: Toggle hidden when the compositor lacks route support

- **GIVEN** the GUI window's route support probe failed
- **WHEN** the Queue footer paints
- **THEN** no video-in-window toggle is shown

#### Scenario: Toggle persists across launches

- **GIVEN** `video_in_window` is off
- **WHEN** the user activates the Queue footer toggle
- **THEN** `video_in_window` turns on and is saved to configuration

### Requirement: Toggling during an active local video hands off playback to the other host

When the user toggles video-in-window during an active local video run (`PlaybackOutput::Local`) hosted on the opposite host, the Owner SHALL update its route, stop the current run, and resume the same slot on the new host. The resumed run SHALL start at the captured position regardless of any resume-threshold gate, and SHALL preserve paused state, audio and subtitle track selection (including subtitles off), volume, and mute. Where the outgoing run reports no track selection at all, the resumed run SHALL select its tracks the normal way instead of keeping a selection nobody made.

#### Scenario: Switch from inline video to external mpv window while playing

- **GIVEN** a local video item is playing inside the GUI window at 0:04 with a non-default audio track and subtitles turned off
- **WHEN** the user toggles video-in-window off
- **THEN** the inline video stops, an external `mpv` window opens for the same slot at 0:04, and playback continues unpaused with the same audio track, subtitles off, volume, and mute state

#### Scenario: Switch from external mpv window to inline video while paused

- **GIVEN** a local video item is paused in an external `mpv` window at 12:30 with a selected subtitle track and muted audio
- **WHEN** the user toggles video-in-window on
- **THEN** the external `mpv` window closes, the same slot opens inside the GUI window at 12:30, and playback remains paused with the same subtitle track, volume, and muted state

#### Scenario: Switch within the first few seconds preserves position

- **GIVEN** a local video item is playing at 0:02 (below the 1% resume threshold)
- **WHEN** the user toggles video-in-window
- **THEN** playback resumes on the other host at 0:02 rather than restarting from 0:00

#### Scenario: Switch again before the replacement run reaches its first frame

- **GIVEN** a switch has resumed the same slot on the other host, and that run has not yet loaded its file
- **WHEN** the user toggles video-in-window again
- **THEN** the second switch carries the track selection and pause the first switch asked for, and the slot's own recorded position, rather than the track ids and position of the run before it

#### Scenario: Switch after another item was submitted into the same run

- **GIVEN** a local video plays, a different item was just submitted into that same run, and the run has not loaded the new item yet
- **WHEN** the user toggles video-in-window
- **THEN** the switch carries no track ids, and the replacement run selects its tracks from the user's preferences rather than keeping the track selection of the item that played before

#### Scenario: Switch after the run advanced to another item

- **GIVEN** a switch resumed the same slot on the other host, that run has not loaded its file yet, and it then advanced (or was jumped) to another slot
- **WHEN** the user toggles video-in-window
- **THEN** the switch carries no track ids and no pause for the new slot, and the replacement run selects its tracks from the user's preferences rather than inheriting the paused hand-off of the item that went away

#### Scenario: Mute the GUI never asked for survives the switch

- **GIVEN** a local video plays muted, muted in the `mpv` window or by an Emby remote rather than by the GUI
- **WHEN** the user toggles video-in-window
- **THEN** the replacement run starts muted, and the Client adopts the mute that run reports instead of sending the owner an unmute, even when its own last report of the outgoing run predates that mute

#### Scenario: A mute the user asks for after the switch wins

- **GIVEN** a switch resumed the same slot on the other host, and the Client is waiting to adopt the mute that run reports
- **WHEN** the user mutes or unmutes through the GUI before that run reports
- **THEN** the Client keeps the user's mute, sends it to the owner, and adopts nothing

### Requirement: A withdrawn core request ends the window's core

When the Owner withdraws a run's core request before the route holder answers it, it SHALL tell the holder to end the core it is making, so no core and no render thread stay alive with no run to serve. A withdrawal naming another run SHALL NOT stop the window's route.

#### Scenario: The route is withdrawn while the window makes the core

- **GIVEN** the Owner asked the window to host a run's mpv core and the window is still making it
- **WHEN** the route is withdrawn before the window answers
- **THEN** the Owner tells the window to end that core, and the run that asked for it starts no playback

#### Scenario: A stop naming another run changes nothing

- **GIVEN** the window was asked to host run 7's core
- **WHEN** the Owner's withdrawal names run 8
- **THEN** the window keeps the core it is making for run 7

### Requirement: Toggling does not interrupt non-video, stopped, or remote playback

When the user activates the Queue footer toggle while playback is stopped, while a local audio-only item is playing (including when `show_audio_window` is on), or while a remote playback output (Cast receiver or Emby Session) is active, the Owner SHALL update the window video route for future local video runs and SHALL NOT stop or restart current playback.

#### Scenario: Toggle while an audio item plays locally

- **GIVEN** a local audio track is playing
- **WHEN** the user toggles video-in-window
- **THEN** the setting is saved, the route updates for future video runs, and the playing audio track continues uninterrupted

#### Scenario: Toggle while casting

- **GIVEN** a video is playing on a Cast receiver
- **WHEN** the user toggles video-in-window
- **THEN** the setting is saved and Cast playback continues uninterrupted

#### Scenario: Toggle while stopped

- **GIVEN** local playback is stopped
- **WHEN** the user toggles video-in-window
- **THEN** the setting is saved, playback remains stopped, and the next local video run starts on the newly chosen host

### Requirement: Passive route registration does not hijack an active run

Offering or withdrawing the window video route passively on launch, reconnect, or window close SHALL update the Owner's route for future runs and SHALL NOT stop or hand off an already-running local video.

#### Scenario: GUI reconnects while an external mpv window is already playing

- **GIVEN** the Owner is already playing a local video in an external `mpv` window and `video_in_window` is on
- **WHEN** the GUI Client launches and offers its window video route
- **THEN** the running external `mpv` window continues uninterrupted, and the next local video run uses the GUI window
