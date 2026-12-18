## ADDED Requirements

### Requirement: Each season of a series Hero is a separate block

In a Shows series Hero's list band, each season's section SHALL be its own block, with a space between it and the next season's block. The next season's header SHALL NOT follow the previous season's last episode row directly. A label naming the band as the seasons SHALL show above the first block.

#### Scenario: An open season is separated from the next header

- **GIVEN** the Hero shows a series with two seasons and the first season's section is open
- **WHEN** the list band paints
- **THEN** the first season's last episode row ends its block, and a space separates it from the second season's header

#### Scenario: Closed seasons are separate blocks

- **GIVEN** the Hero shows a series with three seasons and every section is closed
- **WHEN** the list band paints
- **THEN** the band shows three season headers, each in its own block with a space between consecutive blocks

#### Scenario: The seasons label heads the band

- **WHEN** a Shows series Hero's list band paints
- **THEN** a seasons label shows above the first season's block

### Requirement: A season header shows the season's total runtime

Each season header of a Shows series Hero SHALL show the season's total runtime beside its episode count once the season's episodes have arrived, whether the section is open or closed. The total SHALL be the sum of the runtimes of the season's episodes, in whole minutes. Before the episodes arrive, or when no episode of the season names a runtime, the header SHALL show the episode count alone. The total SHALL give way to the header's hover controls as the episode count does.

#### Scenario: A landed season shows its total

- **GIVEN** a season of the shown series holds six episodes whose runtimes add up to 2 hours 23 minutes
- **WHEN** its header paints
- **THEN** the header shows the episode count and a total runtime of 2 hours 23 minutes

#### Scenario: A closed season shows its total

- **GIVEN** the second season's episodes have arrived and its section is closed
- **WHEN** its header paints
- **THEN** the header shows the season's episode count and its total runtime

#### Scenario: A season whose episodes have not arrived shows only its count

- **GIVEN** a season of the shown series whose episodes have not arrived
- **WHEN** its header paints
- **THEN** the header shows the episode count and no total runtime

#### Scenario: The hover controls take the total's place

- **GIVEN** a season header that shows its episode count and total runtime
- **WHEN** the pointer moves over the header
- **THEN** the season's Play, Shuffle, and Enqueue controls show in the place of the count and the total, and the open state mark stays visible
