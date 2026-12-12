# Spec Delta

## ADDED Requirements

### Requirement: The window video route is additively negotiated

The per-user Owner process SHALL advertise the `window-video-route` capability in its ctrl hello. Packaged `mbvd` SHALL NOT. A GUI Client SHALL advertise it too. The route offer, its withdrawal, the Owner's request for a new mpv core, and the Client's ready or failed reply SHALL be additive within protocol version 10. A Client SHALL NOT offer the route to a peer that does not advertise the capability.

#### Scenario: The Owner greets a Client

- **WHEN** the per-user Owner process sends its hello
- **THEN** the hello advertises `window-video-route`

#### Scenario: Packaged mbvd greets a Client

- **WHEN** packaged `mbvd` sends its hello
- **THEN** the hello does not advertise `window-video-route`

#### Scenario: A Client meets a peer without the capability

- **WHEN** the connected peer does not advertise `window-video-route`
- **THEN** the Client SHALL NOT offer the route

### Requirement: The Owner asks only the route's Client for an mpv core

The Owner SHALL send its request for a new mpv core only to the Client whose offer it holds, and only when that Client advertised `window-video-route`. The request SHALL carry the IPC socket path and the mpv options for the run. A Client's disconnect SHALL withdraw its offer.

#### Scenario: A run starts on the route

- **GIVEN** the Owner holds the route of one Client
- **WHEN** a video run starts on the route
- **THEN** only that Client gets the request, with the socket path and the run's options

#### Scenario: The Owner connects only after the ready reply

- **GIVEN** the Owner sent a request for a new mpv core
- **WHEN** the route's Client replies that the core is ready
- **THEN** the Owner connects to the socket and starts the run

#### Scenario: The core cannot start

- **GIVEN** the Owner sent a request for a new mpv core
- **WHEN** the route's Client replies that the core failed, or gives no reply within the start time limit
- **THEN** the run fails with an error that names the window video route, and no `mpv` child process starts for it

#### Scenario: The route's Client disconnects

- **GIVEN** the Owner holds the route of a Client
- **WHEN** that Client's ctrl connection closes
- **THEN** the Owner holds no route

### Requirement: The single GUI window is additively negotiated

The per-user Owner process SHALL advertise the `single-gui-window` capability in its ctrl hello, and a GUI Client SHALL advertise it too. The launch's request to bring the window forward, its reply, the Owner's focus request to the attached window, and the refusal of a second GUI window SHALL be additive within protocol version 10. The launch's request SHALL be an Owner action request, not a Client.

#### Scenario: A launch meets an Owner with the capability

- **WHEN** a launch of `mbv` asks an Owner that advertises `single-gui-window`
- **THEN** the Owner replies whether it brought a window forward, and the launch opens its window only when none was

#### Scenario: A launch meets an Owner without the capability

- **WHEN** a launch of `mbv` reaches an Owner that does not advertise `single-gui-window`
- **THEN** the launch opens its window as before

#### Scenario: The focus request carries the token

- **WHEN** the Owner asks the attached window to come forward for a launch with an activation token
- **THEN** the request carries that token to the window
