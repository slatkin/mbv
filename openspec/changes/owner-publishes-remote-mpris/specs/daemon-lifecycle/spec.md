# Spec Delta

## MODIFIED Requirements

### Requirement: Stay Alive off admits one client

While `stay_alive` is false, the local daemon SHALL admit at most one attached client. A connection
attempt made while a client is already attached SHALL be refused with a reason identifying the
exclusive owner, before any queue or playback state is sent, and the refused connection SHALL NOT
affect the attached client. Clients already attached when Stay Alive is turned off SHALL remain
attached. Three exceptions apply. The GUI window the daemon itself started for an Open or Pin launch in
progress SHALL be admitted once; any other Client connection during the launch SHALL still be refused. A
local Owner action request (`owner-actions`) is not a client and SHALL be admitted. A follower
(`ctrl-protocol`) is not a client: it SHALL be admitted, SHALL NOT take the one place, and SHALL NOT
keep the daemon running.

#### Scenario: Second Client with Stay Alive off

- **WHEN** `stay_alive` is false, one Client is attached, and a second Client connects
- **THEN** the daemon SHALL refuse the new connection with the exclusive-owner reason
- **THEN** the first Client SHALL remain attached and playback SHALL be unaffected

#### Scenario: Packaged mbvd with Stay Alive off

- **WHEN** `stay_alive` is false and a second client attaches to packaged `mbvd`
- **THEN** `mbvd` SHALL admit it
- **THEN** `mbvd` SHALL keep running when every client has left

#### Scenario: Stay Alive turned off with two clients attached

- **WHEN** two Clients are attached and the user turns Stay Alive off
- **THEN** both Clients SHALL remain attached
- **THEN** a third connection attempt SHALL be refused with the exclusive-owner reason

#### Scenario: Pin launch with Stay Alive off

- **WHEN** `stay_alive` is false, one Client is attached with no GUI window, and the user chooses
  **Pin** from the Tray
- **THEN** the daemon SHALL admit the pinned GUI window it started
- **THEN** any other Client that connects during the launch SHALL be refused with the
  exclusive-owner reason

#### Scenario: `mbv --swap-panel` with Stay Alive off

- **WHEN** `stay_alive` is false, one Client is attached, and the user runs `mbv --swap-panel`
- **THEN** the daemon SHALL admit the request and run the Pin action
- **THEN** the request SHALL NOT count as a second attached client

#### Scenario: A follower beside the one client

- **WHEN** `stay_alive` is false, one Client is attached, and a follower connects
- **THEN** the daemon SHALL admit the follower
- **THEN** the attached Client SHALL be unaffected

#### Scenario: A client connects while only a follower is connected

- **WHEN** `stay_alive` is false, only a follower is connected, and a Client connects
- **THEN** the daemon SHALL admit the Client

#### Scenario: The last client leaves while a follower is connected

- **WHEN** `stay_alive` is false and the only attached Client leaves while a follower is connected
- **THEN** the daemon SHALL stop playback and exit as it does with no follower
