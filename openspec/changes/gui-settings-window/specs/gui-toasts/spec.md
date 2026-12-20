# Spec Delta

## MODIFIED Requirements

### Requirement: Toasts float over the window

The GUI Client SHALL show each presented toast as a card that floats at the bottom-right of the window. The cards SHALL paint over every panel, the Settings screen, and modal overlays, in every arrangement. A card SHALL show the toast's text and its severity. The cards SHALL NOT change the layout of what is under them. While the Settings window is open, the cards SHALL show only in the Settings window, and the main window SHALL show no card.

#### Scenario: A toast arrives while the Library panel shows

- **GIVEN** the Library panel and the Queue column show
- **WHEN** a toast is presented
- **THEN** a card shows the toast at the bottom-right of the window, over the Library column
- **AND** the Library list and the footer line do not move or change

#### Scenario: A toast arrives while the Settings screen shows

- **GIVEN** the Settings window is open
- **WHEN** a setting change is refused with a notice
- **THEN** the notice shows as a card at the bottom-right of the Settings window
- **AND** the main window shows no card

#### Scenario: A toast arrives while a confirmation modal shows

- **GIVEN** a confirmation modal shows
- **WHEN** a toast is presented
- **THEN** the card paints over the modal and its scrim
