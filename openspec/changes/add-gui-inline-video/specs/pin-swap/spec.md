# Spec Delta

## MODIFIED Requirements

### Requirement: Open starts a GUI Client

Choosing **Open** SHALL start the `mbv` program, the GUI Client, as a new Client window when no GUI window is attached. When a GUI window is attached, Open SHALL bring it forward and SHALL start no program. Open SHALL use no terminal: `[panel] terminal` and `TERMINAL` SHALL have no effect on it. Open SHALL end no Client. The GUI Client SHALL present the launch token in its Hello, so its attach completes the Open launch.

#### Scenario: Open with no Client attached

- **WHEN** no Client is attached and the user chooses **Open**
- **THEN** mbv SHALL start the `mbv` program with no terminal
- **THEN** the new GUI Client SHALL attach, playback SHALL be unaffected, and no timeout
  notification SHALL be sent

#### Scenario: Open while a Client is attached

- **WHEN** one unpinned Client that is not a GUI window is attached and the user runs `mbv-tui --open`
- **THEN** a GUI Client window SHALL start
- **THEN** the first Client SHALL stay attached

#### Scenario: Open while a GUI window is attached

- **WHEN** a GUI window is attached and Open runs
- **THEN** that window SHALL come forward
- **THEN** no `mbv` program SHALL start

#### Scenario: Pin after Open with no GUI window

- **WHEN** Open started a GUI Client, that window is no longer attached, and the user chooses **Pin**
- **THEN** mbv SHALL start `mbv --pin` and SHALL end no Client
