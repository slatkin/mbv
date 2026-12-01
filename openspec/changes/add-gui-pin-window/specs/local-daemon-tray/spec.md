## ADDED Requirements

### Requirement: The Tray offers a Show/Hide item

The Tray menu SHALL show a **Show/Hide** item while a pinned surface is attached: a pinned GUI
window that reports itself pinned, or a TUI in a pinned panel. The item SHALL send the same panel
toggle request the Tray icon's left click sends, and no other request. The label SHALL NOT follow
the window's hidden or shown state, because the Owner process keeps no hidden fact. The Tray SHALL
start no process for the item. With no pinned surface attached, the menu SHALL NOT show the item.

#### Scenario: Pinned GUI window attached

- **WHEN** the user opens the Tray menu while a GUI window that reported itself pinned is attached
- **THEN** the menu SHALL show **Show/Hide**, and choosing it SHALL ask the Owner process to toggle
  the pinned window, as a left click does

#### Scenario: Pinned TUI panel attached

- **WHEN** the user opens the Tray menu while only a TUI in a pinned panel is attached
- **THEN** the menu SHALL show **Show/Hide**, and choosing it SHALL ask the Owner process to toggle
  the pinned panel, as a left click does

#### Scenario: No pinned surface attached

- **WHEN** the user opens the Tray menu while no pinned surface is attached
- **THEN** the menu SHALL NOT show **Show/Hide**
