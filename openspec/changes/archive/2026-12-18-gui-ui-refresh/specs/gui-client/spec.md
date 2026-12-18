## MODIFIED Requirements

### Requirement: The Shows series Hero body groups the series by season

A Shows series Hero's list band SHALL show each season of the series as one section: a season header, then that season's episode rows. Each season's section SHALL be its own block, and a space SHALL separate it from the next season's block, so the next season's header never follows the previous season's last episode row directly. The band SHALL show no column header row, no season dropdown, and no label above the blocks. One season SHALL be selected at a time, and the selected season's section SHALL be the only open one. The selected section SHALL show the season's name, its episode count, and its overview before its episode rows; every other season SHALL show its header alone. A season section SHALL show no season image. A season header's hover controls SHALL take the episode count's place and SHALL leave the open state mark visible.

#### Scenario: Every season has a header

- **GIVEN** the Hero shows a series with three seasons
- **WHEN** its list band paints
- **THEN** the band shows three season headers in the series' season order, one of them open

#### Scenario: The selected season heads its own block

- **GIVEN** a season of the shown series holds an episode count and an overview
- **WHEN** the user selects that season
- **THEN** its section shows the season's name, its episode count, and its overview, then its episode rows

#### Scenario: A season without a Service fact shows none

- **GIVEN** the Service names no overview for a season
- **WHEN** its section opens
- **THEN** the section shows the season's name and its episode count, and no overview

#### Scenario: The band shows no column header and no dropdown

- **WHEN** a Shows series Hero's list band paints
- **THEN** it shows no column header row above the season headers and no season dropdown

#### Scenario: The band shows no label above the blocks

- **WHEN** a Shows series Hero's list band paints
- **THEN** the first season's block starts the band, with no label above it

#### Scenario: A season whose episodes have not landed

- **GIVEN** a season of the shown series has no episode rows yet
- **WHEN** the user selects that season
- **THEN** its section shows the season's name, episode count, and overview, and no episode rows

#### Scenario: An open season is separated from the next header

- **GIVEN** the Hero shows a series with two seasons and the first season's section is open
- **WHEN** the list band paints
- **THEN** the first season's last episode row ends its block, and a space separates it from the second season's header

#### Scenario: Closed seasons are separate blocks

- **GIVEN** the Hero shows a series with three seasons and every section is closed
- **WHEN** the list band paints
- **THEN** the band shows three season headers, each in its own block, with a space between consecutive blocks

### Requirement: A Shows episode's detailed row shows its title, runtime, and description

An episode row of a series Hero's selected season SHALL be its own block, with a space between it and the next episode's block. The block SHALL show the episode's title, its runtime, and its description. The row SHALL carry the episode's play state: a played episode SHALL show its played mark, and a partly played one SHALL show its progress. The row SHALL keep its hover Play and Enqueue controls and its double-click play.

#### Scenario: A detailed episode row's facts

- **WHEN** the selected season's episode rows paint in a Hero pane wide enough for every fact
- **THEN** each row shows the episode's title, its runtime, and its description

#### Scenario: A played episode keeps its mark

- **GIVEN** an episode of the selected season is played, and another is partly played
- **WHEN** their rows paint
- **THEN** the played episode's row shows the played mark and the partly played episode's row shows its progress

#### Scenario: A detailed row plays the episode

- **WHEN** the user double-clicks an episode row of the selected season
- **THEN** the queue is replaced and playback starts at that episode, as a double-click on a Hero list row starts it today

#### Scenario: Each episode is its own block

- **GIVEN** the selected season holds four episodes
- **WHEN** its episode rows paint
- **THEN** each episode shows in its own block with its title line and its description line
- **AND** a space separates consecutive episode blocks, and no line divides them
