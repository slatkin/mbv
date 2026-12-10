# snapcast-snapclient Specification

## Purpose

*Play here*: the per-user Owner process runs a `snapclient` child — the mbv
Snapclient — under the host id `mbv-<hostname>`, so this machine plays what the
Snapserver distributes. The Snapclient's launch options are per-machine
preferences saved with the Snapcast setup.

## Related

- [ADR 0004: Tray Observer And Non-Takeover Commands](../../../docs/adr/0004-tray-observer-and-non-takeover-commands.md)
- [ADR 0030: The Owner Process Is the Only Local Player Owner](../../../docs/adr/0030-owner-process-is-the-only-local-player-owner.md)
- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [Play here](../../../CONTEXT.md#play-here)
- [mbv Snapclient](../../../CONTEXT.md#mbv-snapclient)
- [Snapclient player](../../../CONTEXT.md#snapclient-player)
- [Snapcast Service](../../../CONTEXT.md#snapcast-service)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Owner program](../../../CONTEXT.md#owner-program)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Tray](../../../CONTEXT.md#tray)
- [gui-settings-screen](../gui-settings-screen/spec.md)
- [snapcast-service](../snapcast-service/spec.md)
- [service-enablement](../service-enablement/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [local-daemon-tray](../local-daemon-tray/spec.md)

## Requirements

### Requirement: The Owner process hosts the mbv Snapclient

Only the Stay-alive owner (the Local role) hosts a Snapclient output. The
packaged `mbvd` daemon never starts one. Setup values never cross the ctrl
connection: a Client signals the Owner with the saved record's revision and the
Owner rereads the record from disk.

#### Scenario: A packaged mbvd owner

- **GIVEN** the Player owner is a packaged `mbvd`
- **WHEN** a saved setup carries *Play here* on
- **THEN** no `snapclient` child SHALL start

#### Scenario: The Stay-alive owner

- **GIVEN** the Player owner is the per-user Owner process and a saved setup
  carries *Play here* on
- **WHEN** the Owner starts
- **THEN** the Owner SHALL run the mbv Snapclient for that setup

### Requirement: A disabled Snapcast runs no Snapclient

While the Snapcast Service is disabled, the effective *Play here* setting is off
whatever the saved record says. The saved record is never changed by the
disable, so re-enabling restores the saved setting on the next reread.

#### Scenario: Snapcast disabled at the Owner start

- **GIVEN** the saved record carries *Play here* on and the enabled flag is
  false
- **WHEN** the Owner starts
- **THEN** no `snapclient` child SHALL start
- **THEN** the saved record SHALL stay unchanged

### Requirement: The command line names the host id, the player, and the launch options

The mbv Snapclient launches the `snapclient` program with the host id
`mbv-<hostname>`, where the hostname is this machine's, the chosen Snapclient
player, logs on stderr, and the stream address. The stream is `tcp://` for a
plaintext setup and `wss://` for a TLS setup, where the certificate flags name
the server verification and the client pair. The launch adds no `--daemon` and
no key-password argument. An absent option adds no argument, so the Snapclient's
own default applies.

The stream address takes the Snapclient host override, or the Snapserver host
when no override is saved, and the Snapclient port override, or the default
streaming port 1704 — with a TLS setup, the setup's control port instead.

#### Scenario: A plaintext setup with no overrides

- **GIVEN** the saved setup names `music.local` and carries *Play here* on
- **WHEN** the Owner starts the mbv Snapclient
- **THEN** the command line SHALL name the host id `mbv-<hostname>` and the
  stream `tcp://music.local:1704`

#### Scenario: A TLS setup

- **GIVEN** the saved setup carries TLS with a CA file and a client pair
- **WHEN** the Owner starts the mbv Snapclient
- **THEN** the stream SHALL be `wss://` and the command line SHALL name the CA
  file and the client certificate and key

### Requirement: The soundcard and the latency apply only to the ALSA player

The soundcard and the latency configure the Snapclient player that applies
them, ALSA. A Snapclient launched with the Pulse player takes neither argument,
whatever the saved record holds. Their saved values stay in the record, so
switching the player back re-applies them. An empty soundcard names no device
and behaves as an absent one.

#### Scenario: A Pulse Snapclient with saved ALSA options

- **GIVEN** the saved record holds a soundcard and a latency and the player is
  Pulse
- **WHEN** the Owner starts the mbv Snapclient
- **THEN** the command line SHALL carry neither the soundcard nor the latency
- **THEN** the saved record SHALL keep both values

### Requirement: The supervisor follows the play-here setting

The Owner runs one supervisor thread that owns the child. *Play here* off stops
the running child and holds none. *Play here* on starts a child when none runs.
A change to the whole setting — endpoint or any launch option — restarts the
child. A child that exits restarts while *Play here* stays on.

A spawn that fails because the `snapclient` program is missing gives up: no
further attempt runs until the setting changes, and turning *Play here* off
clears the give-up so the next on tries again. Any other spawn failure retries
after a capped reconnect backoff. The child lives exactly as long as its
supervisor thread. A stop is bounded: SIGTERM first, then SIGKILL after a short
wait, so a child that ignores the signal holds neither the supervisor nor the
Owner's shutdown open.

#### Scenario: *Play here* turns off

- **GIVEN** a `snapclient` child runs
- **WHEN** *Play here* turns off
- **THEN** the child SHALL stop
- **THEN** no new child SHALL start while the setting stays off

#### Scenario: The program is missing

- **GIVEN** `spawn` fails because the `snapclient` program is not installed
- **WHEN** the child later exits or the setting is applied unchanged
- **THEN** no further spawn attempt SHALL run until the setting changes

#### Scenario: Only an option changes

- **GIVEN** a `snapclient` child runs
- **WHEN** a saved launch option changes
- **THEN** the child SHALL restart with the new option

### Requirement: The Snapclient settings save with the Snapcast form's Save

The Snapclient host, port, soundcard, and latency fields and the player and mixer picks SHALL be fields of the Snapcast setup form. A typed change or a pick SHALL save nothing until the user presses the form's Save. A successful Save SHALL write the connection and Snapclient fields to the committed record in one save under the configuration lock, keep its Play here preference, raise its revision when its content changes, and signal the local Owner once. An empty Snapclient field SHALL clear its override. A port or latency that is not a valid number SHALL refuse the Save with an error under the field. The Snapclient fields SHALL show only while a setup is saved.

#### Scenario: Typing a host saves nothing

- **GIVEN** a saved setup exists
- **WHEN** the user types part of a Snapclient host and stops typing
- **THEN** nothing is saved and the local Owner is not signalled

#### Scenario: Picking a mixer saves nothing

- **GIVEN** a saved setup exists
- **WHEN** the user picks a Snapclient mixer
- **THEN** nothing is saved and the local Owner is not signalled

#### Scenario: Saving a typed host and a picked mixer

- **GIVEN** the user typed a Snapclient host and picked a Snapclient mixer
- **WHEN** the user presses Save
- **THEN** one durable save carries the new host and the new mixer
- **THEN** the local Owner is signalled once with the persisted revision

### Requirement: Play here saves at once

The Play here preference SHALL save at once when the user changes it, and SHALL signal the local Owner with the persisted revision. It is not a field of the Snapcast setup form.

#### Scenario: Turning on Play here

- **GIVEN** a saved setup exists
- **WHEN** the user turns on Play here
- **THEN** one durable save carries the new preference and the local Owner is signalled

### Requirement: The Tray item toggles play here

The Tray shows a Snapclient item while a Snapcast setup is saved. The item
toggles *Play here*: it flips the saved setting under the configuration lock and
reconciles the supervisor. The lock is taken without waiting, so a save another
process holds refuses the toggle and the Tray keeps its last state. The
supervisor is queued the new setting without waiting, so the Owner's event loop
never blocks on a child stop or a backoff. A disabled Snapcast refuses the
toggle and saves nothing.

The Tray item's state reads the saved setting, not the child process: a missing
`snapclient` program still reads as on until the user turns *Play here* off. A
configuration that cannot be read leaves the last published state in place.

#### Scenario: The Tray toggle

- **GIVEN** a Snapcast setup is saved
- **WHEN** the user presses the Tray's Snapclient item
- **THEN** the saved *Play here* setting SHALL flip
- **THEN** the supervisor SHALL apply the new setting

#### Scenario: The Tray toggle while Snapcast is disabled

- **GIVEN** the Snapcast Service is disabled
- **WHEN** the user presses the Tray's Snapclient item
- **THEN** nothing SHALL be saved and no child SHALL start

### Requirement: A setup reread reconciles the hosted Snapclient

The Owner answers the Snapclient setup reread with the revision it carries. A
missing `[snapcast]` record applies *Play here* off and answers Applied whatever
revision the reread carried. A committed record whose revision differs from the
reread's answers Rejected `RevisionMismatch` and touches no child. A disabled
Snapcast applies *Play here* off whatever the record says. An applied setting
whose `snapclient` program is missing answers Rejected `ProgramMissing`. A
configuration that cannot be read or parsed answers Rejected `StorageUnavailable`
and the hosted Snapclient keeps its current setting: an unreadable file is no
evidence that the setup was removed. A peer that hosts no Snapclient output
answers Rejected `Unsupported`.

#### Scenario: A stale reread

- **GIVEN** the committed record's revision is 5
- **WHEN** the Owner receives a reread for revision 4
- **THEN** the Owner SHALL answer Rejected `RevisionMismatch`
- **THEN** the hosted Snapclient SHALL keep its current setting

#### Scenario: An unreadable configuration

- **GIVEN** the configuration file cannot be read
- **WHEN** the Owner receives a reread
- **THEN** the Owner SHALL answer Rejected `StorageUnavailable`
- **THEN** the hosted Snapclient SHALL keep its current setting
