# Spec Delta

## MODIFIED Requirements

### Requirement: A carousel card shows its titles on its art

In Carousel mode, each card SHALL be the item's art alone, at one height for every card. The card's title and its second line SHALL show on the lower part of the art, inside the card's bounds, and the only text that SHALL show below the art is the card's date line (see *A carousel card shows its item's date under its art*). The titles SHALL sit on a solid band at the art's bottom edge, so the art never shows through the text. A watched card's art SHALL NOT be faded. The card SHALL show its played state on the card: an unplayed mark, a progress run, or a watched mark. The card the destination's pick names SHALL show the same mark as a card under the pointer.

#### Scenario: The titles show on the art

- **GIVEN** a Shows summary panel in Carousel mode on the Recent tab
- **WHEN** a card paints for an episode
- **THEN** the series title and the episode line show on the lower part of the card's art
- **AND** the only text below the card's art is its date line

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

### Requirement: A carousel card shows its item's date under its art

In Carousel mode, each card SHALL paint one date line of text below the art box, outside it, at its second line's type. The line SHALL show the date the item's own Service dates it by, as the one short `day month` date the Client paints for a row date: Emby's `DateCreated` on an Emby item, and a podcast episode's publish instant, which is the date its row trails. A card whose item carries neither date SHALL paint no line and SHALL NOT paint any other date in its place. The date line SHALL add its own height below the art box, and the art box SHALL keep its one height, so every card of a strip keeps one height and the panel's fixed body never clips it.

#### Scenario: A card shows its item's date under its art

- **GIVEN** a Shows summary panel in Carousel mode on the Recent tab, with an episode the library added on 21 September
- **WHEN** that episode's card paints
- **THEN** one line below the card's art box shows the short date `21 Sep`
- **AND** the card keeps the same height a card without a date keeps

#### Scenario: A podcast card shows its episode's publish date

- **GIVEN** a Podcasts summary panel in Carousel mode on the Recent tab, with an episode published on 14 November
- **WHEN** that episode's card paints
- **THEN** one line below the card's art box shows the short date `14 Nov`
