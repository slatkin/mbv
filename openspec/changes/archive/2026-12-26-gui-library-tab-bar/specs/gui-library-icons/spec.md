# Spec Delta

## MODIFIED Requirements

### Requirement: The rail and the tab bar show the same icon

The navigation rail and the full tab bar SHALL show the same icon for a section. In the full tab bar each tab SHALL show its icon, and its name when the row has room for it. An icon-only tab SHALL give its name in a tooltip. Pins and rail overflow SHALL NOT apply to the tab bar.

#### Scenario: Full tab bar

- **GIVEN** the window is Wide and presents Movies and Music
- **WHEN** the window paints
- **THEN** each tab shows its icon, and its name when the row has room for it
