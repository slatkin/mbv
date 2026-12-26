# Spec Delta

## ADDED Requirements

### Requirement: The tab bar fits its destinations in one row

The destination tabs SHALL form one row in one of three layouts: all names; icons, with the current name as far as the room allows; or icons for the tabs that fit, and a "+N" menu button. The current destination SHALL always be in the row, last when it does not fit among the first tabs. When the room is too small, the current name SHALL be shortened or left out, and a tooltip SHALL give the full name. The layout SHALL depend only on the width, the destinations, and the current one.

#### Scenario: Twelve destinations in a narrow row

- **GIVEN** the tab bar holds twelve destinations and the current destination is YouTube
- **WHEN** the row has room for seven tabs and the menu button
- **THEN** the row shows seven tabs, and YouTube is one of them
- **AND** the menu holds the other five destinations

#### Scenario: The current destination stays in the row

- **GIVEN** the row fits seven tabs of twelve destinations and the current destination is the ninth in library order
- **WHEN** the window paints the top bar
- **THEN** the current destination is the last tab in the row
- **AND** the seventh destination in library order is in the menu

#### Scenario: The bar narrows and then widens again

- **GIVEN** the top bar is wide enough to show every destination
- **WHEN** the window narrows until some tabs leave the row, and then widens to its first width again
- **THEN** the row shows the same tabs and the same menu entries as it showed at that width the first time
- **AND** no tab extends past the edge of the bar

### Requirement: The tab bar's menu holds the destinations that do not fit

The "+N" button SHALL show the number of destinations in the menu. The menu SHALL list each destination that is not in the row, in library order, with its icon and name. A press on an entry SHALL make that destination the current destination and close the menu. Escape and a press outside the menu SHALL close it.

#### Scenario: A menu entry is picked

- **GIVEN** the "+N" menu lists a destination
- **WHEN** the user picks that destination from the menu
- **THEN** it is the current destination and it is in the row
- **AND** the menu closes

#### Scenario: Escape closes the menu

- **GIVEN** the "+N" menu is open
- **WHEN** the user presses Escape
- **THEN** the menu closes and no tab changes
