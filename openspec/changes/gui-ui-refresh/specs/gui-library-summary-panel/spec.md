## ADDED Requirements

### Requirement: A carousel card shows its titles over its art

In Carousel mode, each card SHALL be the item's art alone, at one height for every card. The card's title and its subtitle SHALL show over the lower part of the art, inside the card's bounds, and no text SHALL show below the art. The card's played state SHALL show on the card: an unplayed mark, a resume run, or a watched mark. The card the destination's pick names SHALL show the same mark as a card under the pointer.

#### Scenario: The titles show on the art

- **GIVEN** a Shows summary panel in Carousel mode on the Recent tab
- **WHEN** a card paints for an episode
- **THEN** the series title and the episode title show over the lower part of the card's art
- **AND** no text shows under the card's art

#### Scenario: Every card has one height

- **GIVEN** a Movies summary panel in Carousel mode with portrait posters, and a Podcasts summary panel with square covers
- **WHEN** each panel paints its cards
- **THEN** every card of both panels has the same height

#### Scenario: A partly played item shows its resume run on the card

- **GIVEN** a Recent episode that is partly played
- **WHEN** its card paints
- **THEN** the card shows the resume run along the edge of its title band

#### Scenario: The picked card shows the hover mark

- **GIVEN** the destination's pick names the second card of the strip
- **WHEN** the strip paints with the pointer outside it
- **THEN** the second card shows the same mark a card under the pointer shows

### Requirement: List mode displays three scrollable rows inside the fixed height

In List mode, the summary panel SHALL display three item rows at a time inside the fixed content area, which is the height of one Carousel card, and SHALL scroll vertically independently of the main list when more than three items are present. Rows SHALL preserve the destination's row actions, played and resume marks, context menu, and drag-to-queue.

#### Scenario: More than three items scroll vertically in List mode

- **GIVEN** a Movies summary panel in List mode with twelve recent movies
- **WHEN** the summary panel paints
- **THEN** three rows are visible at a time inside the fixed height and scrolling vertically reveals the remaining nine rows without scrolling the main list below

#### Scenario: List mode rows keep item actions and drag

- **GIVEN** a Homevideos summary panel in List mode on the Recent tab
- **WHEN** the user presses, double-clicks, right-clicks, or drags a row to the Queue
- **THEN** the row selects into the Hero, plays, opens its context menu, or enqueues onto the Queue as a library row does

### Requirement: The carousel's stepping controls sit in the panel's toolbar row

The Carousel's previous and next controls SHALL sit in the panel's tab and toolbar row, after the toolbar's other controls, and SHALL NOT sit beside the strip. The strip SHALL take the panel's full content width.

#### Scenario: The stepping controls sit in the toolbar row

- **GIVEN** a Shows summary panel in Carousel mode
- **AND** the tab holds more items than the strip shows
- **WHEN** the panel paints
- **THEN** the previous and next controls show at the right end of the panel's tab and toolbar row
- **AND** the strip's first card starts at the panel's left content edge and its last card ends at the panel's right content edge

#### Scenario: List mode shows no stepping controls

- **GIVEN** a Shows summary panel in List mode
- **WHEN** the panel paints
- **THEN** the tab and toolbar row shows no previous or next control

## REMOVED Requirements

### Requirement: List mode displays five scrollable rows inside the fixed height

**Reason**: The panel's fixed body is now one Carousel card's height, which holds three List rows, not five (user decision 2026-12-17).

**Migration**: "List mode displays three scrollable rows inside the fixed height" replaces it, with the same row actions, marks, menu, and drag.
