## ADDED Requirements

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
**Reason**: The `--pin` flag belongs to `mbv-tui`, which leaves this repository, and a Client has no CLI here.
**Migration**: None in this repository. The GUI pins its own window (`gui-pin-window`). The TUI repository keeps this behavior at its pinned revision.

### Requirement: Panel start failure
**Reason**: It describes the failure of the `mbv-tui --pin` launcher.
**Migration**: None in this repository. The GUI pins its own window (`gui-pin-window`). The TUI repository keeps this behavior at its pinned revision.

### Requirement: Focus accent applies at launch
**Reason**: It fixes the accent when `mbv-tui --pin` starts. The GUI pin window applies the accent settings live (`gui-pin-window`).
**Migration**: None in this repository. The GUI pins its own window (`gui-pin-window`). The TUI repository keeps this behavior at its pinned revision.

### Requirement: Panel toggle
**Reason**: It describes `mbv-tui --toggle` driving pinwin directly and the pinwin panel's width behavior, which leave with the TUI. The GUI window's toggle — `mbv --toggle` and the Tray's left click — is an Owner action on the pinned window, not a pinwin request, and stays.
**Migration**: *The Tray icon toggles the pinned window* (`local-daemon-tray`). The TUI repository keeps the direct pinwin toggle at its pinned revision.

### Requirement: Panel width decides pushing or covering
**Reason**: It states the pushing and covering rule for the TUI's pinwin panels. The GUI states its own in `gui-pin-window`, *The covering follows the view*.
**Migration**: None in this repository. The GUI pins its own window (`gui-pin-window`). The TUI repository keeps this behavior at its pinned revision.

### Requirement: Hidden panel follows its width
**Reason**: It states how the TUI's hidden panel releases its strip.
**Migration**: None in this repository. The GUI pins its own window (`gui-pin-window`). The TUI repository keeps this behavior at its pinned revision.

### Requirement: Pinned Client identity
**Reason**: A Client is pinned when pinwin started it inside a panel (`PINWIN_PANEL` and `--in-panel`). Only the TUI runs that way.
**Migration**: None in this repository. The GUI pins its own window (`gui-pin-window`). The TUI repository keeps this behavior at its pinned revision.

### Requirement: Pin terminal
**Reason**: The Pin terminal hosts the TUI in its panel. The `[panel] pin_terminal` key leaves with it.
**Migration**: None in this repository. The GUI pins its own window (`gui-pin-window`). The TUI repository keeps this behavior at its pinned revision.

### Requirement: No panel library is linked
**Reason**: The GUI pin window links pinwin as a library (`gui-pin-window`), so the rule is false once that change lands.
**Migration**: None in this repository. The GUI pins its own window (`gui-pin-window`). The TUI repository keeps this behavior at its pinned revision.

### Requirement: Panel layout settings
**Reason**: It carries the TUI's F2 Panel page, its live width steps, and the `width`, `width_expanded`, `terminal`, and `pin_terminal` keys. *Panel layout keys*, *Panel keys from earlier versions are ignored*, and *The pinned window uses mbv's gutters* keep the rules the GUI pin window reads.
**Migration**: *Panel layout keys*; the live apply of the Panel settings is `gui-pin-window`, *Panel settings apply live while pinned*.
