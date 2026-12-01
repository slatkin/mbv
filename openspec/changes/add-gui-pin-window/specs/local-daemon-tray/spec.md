## ADDED Requirements

### Requirement: The Tray offers a Show/Hide item

The Tray menu SHALL show a Show/Hide item while a pinned surface is attached: a pinned GUI
window that reports itself pinned, or a TUI in a pinned panel. The item SHALL send the same panel
toggle request the Tray icon's left click sends, and no other request. The Tray SHALL start no
process for the item. With no pinned surface attached, the menu SHALL NOT show the item.

The item's label SHALL follow the pinned surface the Owner process reports. For a pinned GUI window,
the label SHALL read **Show** while the window reports its panel hidden and **Hide** while it reports
the panel shown. For a pinned TUI panel, the label SHALL read **Show/Hide**, because the Owner process
has no hidden fact for a TUI panel. The label SHALL update after each panel toggle, from any source.
A pinned GUI window's hidden state SHALL reset to shown when that window detaches, and a Pin of a
hidden panel SHALL open the new window shown.

#### Scenario: Pinned GUI window shown

- **WHEN** the user opens the Tray menu while a GUI window that reported itself pinned and shown is
  attached
- **THEN** the menu SHALL show **Hide**, and choosing it SHALL ask the Owner process to toggle the
  pinned window, as a left click does

#### Scenario: Pinned GUI window hidden

- **WHEN** the user opens the Tray menu while a GUI window that reported itself pinned and hidden is
  attached
- **THEN** the menu SHALL show **Show**, and choosing it SHALL ask the Owner process to toggle the
  pinned window, as a left click does

#### Scenario: Toggle from another source

- **WHEN** a pinned GUI window is hidden by `mbv --toggle` while the Tray menu shows **Hide**
- **THEN** the Tray SHALL show **Show** after the window reports the new state, and the item SHALL
  send the same toggle request when chosen

#### Scenario: Pinned TUI panel attached

- **WHEN** the user opens the Tray menu while only a TUI in a pinned panel is attached
- **THEN** the menu SHALL show **Show/Hide**, and choosing it SHALL ask the Owner process to toggle
  the pinned panel, as a left click does

#### Scenario: Hidden state ends with the window

- **WHEN** a pinned GUI window that reported itself hidden detaches, and a new GUI window then
  reports itself pinned
- **THEN** the menu SHALL show **Hide**, because the new window starts shown

#### Scenario: No pinned surface attached

- **WHEN** the user opens the Tray menu while no pinned surface is attached
- **THEN** the menu SHALL NOT show **Show/Hide**, **Show**, or **Hide**
