## ADDED Requirements

### Requirement: Receiver display sleeps after inactivity and wakes on remote input

The Android TV app SHALL fade its entire display out until nothing is visible
after a fixed interval with no remote input, and SHALL restore the display on
the next remote input. The interval and the fade SHALL be fixed constants that
no setting or web setup surface exposes. Display sleep SHALL NOT alter playback
state.

#### Scenario: Idle receiver display sleeps and wakes

- **GIVEN** the receiver shows the idle shell with no active playback
- **WHEN** no remote input arrives for the display-sleep interval
- **THEN** the entire display fades out until nothing is visible
- **AND** the next remote input restores the display

#### Scenario: Display sleep while a snapclient stream plays

- **GIVEN** the receiver shows the idle shell and the snapclient process is connected to a snapserver
- **WHEN** no remote input arrives for the display-sleep interval
- **THEN** the entire display fades out until nothing is visible
- **AND** the snapclient stream keeps playing

#### Scenario: Display sleep during audio-only playback

- **GIVEN** the receiver shows the full-screen render of an audio-only item
- **WHEN** no remote input arrives for the display-sleep interval
- **THEN** the entire display fades out until nothing is visible
- **AND** the audio item keeps playing

#### Scenario: Real video never sleeps

- **GIVEN** the receiver shows the bound video surface of a playing item
- **WHEN** no remote input arrives for longer than the display-sleep interval
- **THEN** the display stays visible and the video is never hidden

#### Scenario: Remote input restarts the interval

- **GIVEN** the display has faded out
- **WHEN** a remote input arrives
- **THEN** the display returns immediately
- **AND** the interval starts again from that input
