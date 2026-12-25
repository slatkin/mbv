# Spec Delta

## MODIFIED Requirements

### Requirement: The Settings screen fills the window

While the Settings screen is open, the Settings sidebar SHALL take one fixed width that does not follow the Queue column's width, the 52 px right-edge Navigation rail (`gui-navigation-rail`) SHALL sit at the right window edge outside Mini so the user can navigate directly from Settings to any presented library destination, and the section content SHALL take the rest of the window's width and height. Outside Mini, no part of the window SHALL stay empty beside the content.

#### Scenario: A dragged Queue width does not move the sidebar

- **GIVEN** the user dragged the Queue column wider
- **WHEN** the Settings screen opens
- **THEN** the Settings sidebar has the same width it has with the default Queue column

#### Scenario: The content takes the remaining width

- **GIVEN** a window wider than the Mini threshold
- **WHEN** the Settings screen opens
- **THEN** the section content spans from the Settings sidebar's right edge to the 52 px right-edge Navigation rail
- **AND** pressing a destination in the right-edge Navigation rail closes Settings and opens that destination
