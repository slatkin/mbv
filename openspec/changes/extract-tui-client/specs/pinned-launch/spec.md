## ADDED Requirements

### Requirement: `mbv --pin` starts a pinned window

The `mbv` program SHALL accept `--pin`, which starts the GUI Client with its window pinned at the `[panel] side` edge. The Owner process SHALL start `mbv --pin` for the Tray's **Pin** with no GUI window attached (`local-daemon-tray`, *The Tray pins and unpins the GUI window*). The GUI SHALL need no `pinwin` program at run time.

#### Scenario: Start pinned

- **WHEN** the user runs `mbv --pin` on a compositor with layer-shell
- **THEN** the GUI window opens pinned at the `[panel] side` edge

#### Scenario: No pinwin program installed

- **GIVEN** the `pinwin` program is not installed
- **WHEN** the user runs `mbv --pin` on a compositor with layer-shell
- **THEN** the window docks

### Requirement: `mbv --toggle` hides and shows the pinned window

The `mbv` program SHALL accept `--toggle`, which asks the running Owner process to hide the most recently attached pinned GUI window if it is shown, or to show it if it is hidden, and exits with status 0. `mbv --toggle` SHALL NOT start the Owner process or a window. When no Owner process runs or no pinned GUI window is attached, it SHALL report the reason (stderr on a terminal, otherwise a desktop notification) and exit with status 1.

#### Scenario: Hide from a compositor key

- **GIVEN** the GUI window is pinned and shown with `[panel] reserve` on
- **WHEN** the user presses a compositor key bound to `mbv --toggle`
- **THEN** the window hides, the tiled windows take back the reserved strip, playback continues, and the process exits with status 0

#### Scenario: Unpinned window

- **GIVEN** the GUI window is open but not pinned
- **WHEN** the user runs `mbv --toggle` in a terminal
- **THEN** one line says that no pinned mbv window is open, the window does not change, and the process exits with status 1

#### Scenario: Nothing running from a key

- **GIVEN** no Owner process runs
- **WHEN** a compositor key runs `mbv --toggle`
- **THEN** a desktop notification gives the reason, and no Owner process or window starts

### Requirement: Panel layout keys

The `[panel]` section of `config.toml` SHALL hold `side` (`"left"` or `"right"`, default `"left"`), `reserve` (boolean, default `true`), the four gutters `gutter_top`, `gutter_bottom`, `gutter_left`, and `gutter_right` (integers in pixels, may be negative, default 0), `accent` (boolean, default `true`), `accent_color` (`"#RRGGBB"` or `"RRGGBB"`, default `"#dabc7f"`), and `accent_width` (integer pixels 1 through 65535, default 1).

#### Scenario: Malformed accent colour
- **WHEN** `config.toml` sets `accent_color = "orange"`
- **THEN** the colour falls back to `#dabc7f` with a logged warning, and the other `[panel]` keys keep their values

### Requirement: Panel keys from earlier versions are ignored

A `cover` key left in `[panel]` by an earlier version SHALL be ignored without a warning. `cols` and `cols_expanded` SHALL be ignored with one logged warning that names them. The keys `width`, `width_expanded`, `terminal`, and `pin_terminal` belong to the TUI: mbv SHALL ignore them without a warning and SHALL leave them in the file when it saves.

#### Scenario: Old column keys
- **WHEN** `config.toml` still sets `cols = 40` and `cols_expanded = 120` under `[panel]`
- **THEN** both keys are ignored, one logged warning names them, and the other keys keep their values

#### Scenario: Malformed cover value
- **WHEN** `config.toml` still sets `cover = "yes"` or `cover = true` under `[panel]`
- **THEN** the key is ignored without a warning, and the other `[panel]` keys keep their values

#### Scenario: TUI keys are left alone
- **WHEN** `config.toml` sets `width = 400`, `width_expanded = 1100`, `terminal`, and `pin_terminal` under `[panel]` and mbv saves a Panel setting
- **THEN** no warning is logged and the four keys stay in the file with their values

### Requirement: The pinned window uses mbv's gutters

The pinned window SHALL use mbv's four gutters, whatever pinwin's own configuration sets.

#### Scenario: mbv gutters win over pinwin's configuration
- **WHEN** `[panel] gutter_top = 8` in mbv and pinwin's `[panel.mbv]` sets `gutter_top = 30`, and the window is pinned
- **THEN** the window docks 8 pixels below the output's top edge

## MODIFIED Requirements

### Requirement: Desktop entry
`contrib/mbv.desktop` SHALL launch `mbv`, the GUI Client, with `Terminal=false`, SHALL NOT carry the `ConsoleOnly` category, and SHALL set `StartupWMClass` to the GUI app id `io.github.slatkin.mbv-gui`.

#### Scenario: Launcher entry
- **WHEN** the tarball, the `.deb` or an Arch package is installed
- **THEN** the mbv desktop entry opens the GUI Client without opening a terminal window

## REMOVED Requirements

### Requirement: Pin flag
**Reason**: It states `mbv-tui --pin`, which leaves this repository.
**Migration**: *`mbv --pin` starts a pinned window*. The TUI repository keeps `mbv-tui --pin` at its pinned revision.

### Requirement: Panel start failure
**Reason**: It describes the failure of the `mbv-tui --pin` launcher.
**Migration**: None in this repository. The TUI repository keeps this behavior at its pinned revision.

### Requirement: Focus accent applies at launch
**Reason**: It fixes the accent when `mbv-tui --pin` starts. The GUI pin window applies the accent settings live (the GUI pin window).
**Migration**: None in this repository. The TUI repository keeps this behavior at its pinned revision.

### Requirement: Panel toggle
**Reason**: It states `mbv-tui --toggle` and the pinwin request it sends to the TUI's panel. They leave with the TUI.
**Migration**: *`mbv --toggle` hides and shows the pinned window*, and `local-daemon-tray`, *The Tray icon toggles the pinned window*. The TUI repository keeps `mbv-tui --toggle` at its pinned revision.

### Requirement: Panel width decides pushing or covering
**Reason**: It states the pushing and covering rule for the TUI's pinwin panels. The GUI pin window has its own covering rule.
**Migration**: None in this repository. The TUI repository keeps this behavior at its pinned revision.

### Requirement: Hidden panel follows its width
**Reason**: It states how the TUI's hidden panel releases its strip.
**Migration**: None in this repository. The TUI repository keeps this behavior at its pinned revision.

### Requirement: Pinned Client identity
**Reason**: A Client is pinned when pinwin started it inside a panel (`PINWIN_PANEL` and `--in-panel`). Only the TUI runs that way.
**Migration**: None in this repository. The TUI repository keeps this behavior at its pinned revision.

### Requirement: Pin terminal
**Reason**: The Pin terminal hosts the TUI in its panel. The `[panel] pin_terminal` key leaves with it.
**Migration**: None in this repository. The TUI repository keeps this behavior at its pinned revision.

### Requirement: No panel library is linked
**Reason**: The GUI links pinwin's `embed` library to pin its window, so the rule is false.
**Migration**: None in this repository. The TUI repository keeps this behavior at its pinned revision.

### Requirement: Panel layout settings
**Reason**: It carries the TUI's F2 Panel page, its live width steps, and the `width`, `width_expanded`, `terminal`, and `pin_terminal` keys. *Panel layout keys*, *Panel keys from earlier versions are ignored*, and *The pinned window uses mbv's gutters* keep the rules the GUI pin window reads.
**Migration**: *Panel layout keys*; the GUI pin window applies the Panel settings live.
