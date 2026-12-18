## ADDED Requirements

### Requirement: A carousel card shows its titles on its art

In Carousel mode, each card SHALL be the item's art alone, at one height for every card. The card's title and its second line SHALL show on the lower part of the art, inside the card's bounds, and no text SHALL show below the art. The card SHALL show its played state on the card: an unplayed mark, a progress run, or a watched mark. The card the destination's pick names SHALL show the same mark as a card under the pointer.

#### Scenario: The titles show on the art

- **GIVEN** a Shows summary panel in Carousel mode on the Recent tab
- **WHEN** a card paints for an episode
- **THEN** the series title and the episode line show on the lower part of the card's art
- **AND** no text shows below the card's art

#### Scenario: Every card has one height

- **GIVEN** a Movies summary panel in Carousel mode with portrait posters, and a Podcasts summary panel with square covers
- **WHEN** each panel paints its cards
- **THEN** every card of both panels has the same height

#### Scenario: A partly played item shows its progress on the card

- **GIVEN** a Recent episode that is partly played
- **WHEN** its card paints
- **THEN** the card shows the episode's progress along the top edge of its title band

#### Scenario: A watched item shows its watched mark

- **GIVEN** a Recent episode that is played to the end
- **WHEN** its card paints
- **THEN** the card shows the watched mark in place of the unplayed mark

#### Scenario: The picked card shows the hover mark

- **GIVEN** the destination's pick names the second card of the strip
- **WHEN** the strip paints with the pointer outside it
- **THEN** the second card shows the same mark a card under the pointer shows
