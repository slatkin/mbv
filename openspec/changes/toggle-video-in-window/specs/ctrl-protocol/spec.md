# ctrl-protocol Spec Delta

## ADDED Requirements

### Requirement: Window video route switching is additively negotiated

The local Player owner SHALL advertise `window-video-handoff` in its ctrl hello and accept the additive window-video-route switch command (`in_window: bool`) within protocol version 10 without a version bump. Packaged `mbvd` SHALL NOT advertise it. Only a local Controller that advertised `window-video-route` MAY issue it; ineligible peers SHALL be ignored. Clients SHALL send it only when advertised, falling back to passive offer/withdraw otherwise.

#### Scenario: Local owner advertises window-video-handoff

- **WHEN** the per-user local Owner sends its ctrl hello
- **THEN** the hello advertises `window-video-handoff` and keeps protocol version 10

#### Scenario: Packaged mbvd does not advertise window-video-handoff

- **WHEN** packaged `mbvd` sends its ctrl hello
- **THEN** the hello does not advertise `window-video-handoff`

#### Scenario: Client connected to an owner without window-video-handoff

- **GIVEN** the connected local Owner advertised `window-video-route` but not `window-video-handoff`
- **WHEN** the user toggles video-in-window
- **THEN** the Client sends the passive offer or withdraw command instead of the switch command

#### Scenario: Ineligible peer sends the switch command

- **GIVEN** a connection that did not advertise `window-video-route` or is not a local Controller
- **WHEN** that connection sends the window-video-route switch command
- **THEN** the Owner does not change its window video route or active playback

#### Scenario: The Owner withdraws a core request additively

- **GIVEN** the route holder has not answered the Owner's core request for a run
- **WHEN** the Owner withdraws that request
- **THEN** it sends `window_video_core_stop` for that run, inside protocol version 10, to the route holder only

### Requirement: A run's mute change is reported as it happens

The Owner SHALL relay a run's muted property transition to attached Clients as the additive player event `MutedChanged(bool)`, inside `CTRL_PROTOCOL_VERSION` 10 and with no version bump, so a Client's mirror of that owner's status carries a mute change without waiting for the next periodic status broadcast. A peer that does not know the event SHALL skip that line and keep its connection, which is how every additive player event travels.

#### Scenario: A mute change reaches a Client at once

- **GIVEN** a Client attached to a local Player owner whose run plays
- **WHEN** the run's mute changes, from the GUI, from inside the `mpv` window, or from a remote
- **THEN** the Owner relays `MutedChanged` with the new value, and the Client's mirror of the owner's status carries it before the next periodic status broadcast

#### Scenario: A peer that predates the event keeps its connection

- **GIVEN** a Client that does not know `MutedChanged` is attached to a newer local Owner
- **WHEN** the run's mute changes
- **THEN** the Client skips the line it cannot decode, stays connected, and keeps playing
