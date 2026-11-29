## ADDED Requirements

### Requirement: A left click on the Tray icon does nothing

A left click on the Tray icon SHALL run no action: it SHALL NOT hide or show a panel, open a window, or start a process. The Tray's menu items stay the only Tray actions.

#### Scenario: Left click

- **WHEN** the user left-clicks the Tray icon
- **THEN** nothing happens and no process starts

## REMOVED Requirements

### Requirement: The Tray icon toggles the pinned panel
**Reason**: The pinned panel is the TUI's pinwin panel. The `--toggle` request and the Tray's panel toggle leave with the TUI.
**Migration**: *A left click on the Tray icon does nothing*. The GUI pins its own window from its header (`gui-pin-window`).
