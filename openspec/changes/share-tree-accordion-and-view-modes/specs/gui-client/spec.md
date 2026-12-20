# Spec Delta

## ADDED Requirements

### Requirement: A launch location from an earlier build still restores Movies view modes

A launch-location file that an earlier build saved with Movies view modes SHALL restore each saved mode by stable destination identity, as a file that the current build saved does. A saved mode that no Movies view offers SHALL leave that library in Grouped mode.

#### Scenario: A Flat mode saved by an earlier build restores

- **GIVEN** a launch-location file that an earlier build wrote with a Movies library in Flat mode
- **WHEN** the GUI Client starts and the user opens that Movies library
- **THEN** the library opens in Flat mode

#### Scenario: A mode no view offers opens Grouped

- **GIVEN** a launch-location file that holds a view mode for a Movies library which the Movies views do not offer
- **WHEN** the GUI Client starts and the user opens that Movies library
- **THEN** the library opens in Grouped mode
