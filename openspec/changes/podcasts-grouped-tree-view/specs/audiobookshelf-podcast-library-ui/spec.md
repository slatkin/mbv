# Spec Delta

## ADDED Requirements

### Requirement: Podcast libraries render a grouped accordion tree browser

An Audiobookshelf podcast library SHALL render through the GUI Library panel as a grouped accordion tree list. Its top-level category bands SHALL be Incoming (with an inline 7, 14, or 30 day window switch) followed by a spacer and one band per subscribed show holding downloaded episodes, ordered alphabetically by show title. Open bands SHALL list episodes newest-first by publish date with no age-group or letter headings. Selecting an episode SHALL show its Hero; activating it SHALL play it.

#### Scenario: Podcast library paints its grouped tree

- **WHEN** an Audiobookshelf podcast library paints with subscribed shows available
- **THEN** the list shows Incoming (with its 7 / 14 / 30 day window switch), a spacer, and one band per non-empty subscribed show
- **AND** no pill row, collection dropdown, sort control, List layout switch, or letter rail renders

#### Scenario: Selecting an episode updates the Hero

- **WHEN** the user selects a downloaded episode row under Incoming or a show band
- **THEN** the Hero updates to that episode's title, parent show name, duration, publish date, description, and parent show cover

#### Scenario: Activating an episode plays it

- **WHEN** the user double-clicks or presses Play on a downloaded episode row
- **THEN** the episode is submitted for playback through the Audiobookshelf playback boundary

## REMOVED Requirements

### Requirement: Podcast libraries render a flat episode browser

**Reason**: Replaced by the grouped accordion tree browser (`Podcast libraries render a grouped accordion tree browser` and `gui-tree-navigation`) in the GUI Client.
**Migration**: Browse recent cross-show episodes under the `Incoming` band and per-show episodes under each subscribed show band.

### Requirement: Podcast tab uses one state-and-show pill selector

**Reason**: Replaced by the grouped accordion tree browser (`Incoming` with 7/14/30 day window plus per-show category bands) in the GUI Client, with open-group and window persistence defined in `gui-tree-navigation`.
**Migration**: Use the `Incoming` band (and its 7/14/30 day switch) for recent cross-show episodes and individual show bands for per-show browsing.
