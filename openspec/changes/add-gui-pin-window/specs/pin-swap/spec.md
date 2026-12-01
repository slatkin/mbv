## MODIFIED Requirements

### Requirement: The Tray offers one Pin swap action

The Tray SHALL show exactly one Pin swap item: **Unpin** while a pinned Client is attached to the
Owner process, otherwise **Pin**. A pinned Client is a GUI window that reported itself pinned
(`pinned-window`, add-gui-pin-window design D13) or a pinned TUI panel (`pinned-surface`). The
label SHALL reflect the attached Clients each time the menu opens. Only Clients attached over the
local transport SHALL count.

#### Scenario: Pinned Client attached

- **WHEN** the user opens the Tray menu while a pinned Client is attached
- **THEN** the menu SHALL show **Unpin** and no **Pin** item

#### Scenario: Pinned GUI window attached

- **WHEN** the user opens the Tray menu while a GUI window that reported itself pinned is attached
- **THEN** the menu SHALL show **Unpin** and no **Pin** item

#### Scenario: No pinned Client attached

- **WHEN** the user opens the Tray menu while no pinned Client is attached
- **THEN** the menu SHALL show **Pin** and no **Unpin** item

### Requirement: `mbv-tui --swap-panel` runs the Pin swap

`mbv-tui --swap-panel` SHALL run the same action the Tray item runs at that moment: **Unpin** while a
pinned Client is attached, otherwise **Pin**, with the same target Client and the same behavior. It
SHALL work whether or not the Tray is shown. When the Owner process refuses to start the swap, the CLI
SHALL report the reason and exit 1.

#### Scenario: Pin from a shell

- **WHEN** one unpinned GUI window is attached and the user runs `mbv-tui --swap-panel` in another
  terminal
- **THEN** the GUI window SHALL pin, and no `mbv-tui` process SHALL start
- **THEN** the CLI SHALL exit 0

#### Scenario: Swap already running

- **WHEN** a Pin swap is in progress and the user runs `mbv-tui --swap-panel`
- **THEN** no second process SHALL start
- **THEN** the CLI SHALL say a panel swap is already running and exit 1

#### Scenario: Unpin with no terminal command

- **WHEN** a pinned TUI panel is attached with no pinned GUI window, `[panel] terminal` and
  `TERMINAL` are both unset, and the user runs `mbv-tui --swap-panel`
- **THEN** the pinned Client SHALL stay attached and the desktop notification SHALL be sent
- **THEN** the CLI SHALL name `[panel] terminal` and `TERMINAL` on stderr and exit 1

### Requirement: Pin replaces the newest unpinned Client

Choosing **Pin** SHALL pin the most recently attached unpinned GUI window, by one request on its
Owner connection, and SHALL start no `mbv-tui` process. With no unpinned GUI window attached, **Pin**
SHALL start a GUI window that opens pinned (`mbv --pin`) and SHALL end no Client. Choosing **Pin**
SHALL NOT end any attached Client.

#### Scenario: Unpinned GUI window attached

- **WHEN** an unpinned GUI window and a terminal TUI Client are attached and the user chooses **Pin**
- **THEN** the GUI window SHALL pin
- **THEN** the terminal TUI Client SHALL stay attached

#### Scenario: No Client attached

- **WHEN** Stay-alive keeps the Owner process running with no Client attached and the user chooses
  **Pin**
- **THEN** a GUI window SHALL start pinned and nothing else SHALL change

### Requirement: Unpin replaces the pinned Client with a terminal Client

Choosing **Unpin** while a pinned GUI window is attached SHALL unpin that window and start no process.
Choosing **Unpin** while only a pinned TUI panel is attached SHALL start a terminal running `mbv-tui`
as a new Client and then end the pinned TUI panel. The terminal command SHALL be the `[panel] terminal`
config value when set, otherwise the `TERMINAL` environment variable followed by `-e`. mbv SHALL NOT
fall back to any other terminal.

#### Scenario: Config value set

- **WHEN** `[panel] terminal = ["wezterm", "start", "--"]`, only a pinned TUI panel is attached, and
  the user chooses **Unpin**
- **THEN** mbv SHALL run `wezterm start -- mbv-tui`

#### Scenario: Only TERMINAL set

- **WHEN** `[panel] terminal` is unset, `TERMINAL=ghostty`, only a pinned TUI panel is attached, and
  the user chooses **Unpin**
- **THEN** mbv SHALL run `ghostty -e mbv-tui`

#### Scenario: Neither set

- **WHEN** `[panel] terminal` is unset, `TERMINAL` is unset or empty, only a pinned TUI panel is
  attached, and the user chooses **Unpin**
- **THEN** mbv SHALL send a desktop notification naming `[panel] terminal` and `TERMINAL`
- **THEN** the pinned Client SHALL stay attached and no process SHALL start

#### Scenario: Pinned GUI window attached

- **WHEN** a pinned GUI window is attached and the user chooses **Unpin**
- **THEN** the GUI window SHALL unpin and no terminal or `mbv-tui` process SHALL start
