# Spec Delta

## MODIFIED Requirements

### Requirement: The player controls auto-hide when the user turns it on

The player controls over the artwork SHALL show at all times by default. A right-click on the expanded panel's artwork or controls SHALL open the panel's context menu at the pointer, whose single auto-hide entry SHALL turn auto-hide on and off and close the menu with the choice; Esc SHALL close the menu with no toggle, and a press outside the menu SHALL close it. With auto-hide on, the controls SHALL hide while an item plays and the pointer is not over the artwork, and SHALL show while the pointer is over the artwork and while the playback is paused. Auto-hide SHALL NOT hide the track chips or the badge. The choice SHALL persist across launches. While the stage shows video on the window video route, the `gui-inline-video` on-hover rule SHALL apply in place of this choice, and the choice SHALL stay as the user set it.

#### Scenario: The user opens the panel's menu

- **WHEN** the user right-clicks the expanded panel
- **THEN** the panel's context menu opens at the pointer, and its auto-hide entry carries the check the current setting holds

#### Scenario: The user toggles auto-hide from the menu

- **WHEN** the user presses the menu's auto-hide entry, or presses Enter while the menu is open
- **THEN** auto-hide flips, the choice persists across launches, and the menu closes with the choice

#### Scenario: Auto-hide is off

- **GIVEN** auto-hide is off
- **WHEN** an item plays and the pointer is away from the artwork
- **THEN** the player controls show

#### Scenario: Auto-hide hides the controls during playback

- **GIVEN** auto-hide is on
- **WHEN** an item plays and the pointer is away from the artwork
- **THEN** the player controls are hidden and the track chips and the badge still show

#### Scenario: The pointer comes over the artwork

- **GIVEN** auto-hide is on and an item plays
- **WHEN** the pointer moves over the artwork
- **THEN** the player controls show

#### Scenario: The playback is paused

- **GIVEN** auto-hide is on
- **WHEN** the playback is paused and the pointer is away from the artwork
- **THEN** the player controls show

#### Scenario: The choice persists

- **GIVEN** the user turned auto-hide on
- **WHEN** the GUI Client starts again
- **THEN** auto-hide is on

#### Scenario: The stage shows video

- **GIVEN** auto-hide is off and the stage shows video on the window video route
- **WHEN** the item plays and the pointer is away from the stage
- **THEN** the controls, the track chips, and the badge are hidden, and the auto-hide entry still carries the off check
