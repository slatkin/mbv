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
