# Spec Delta

## MODIFIED Requirements

### Requirement: A tile keeps the row's marks and acts

A tile SHALL show the marks its row shows: the played or unplayed mark, the played look, and the progress mark along the bottom edge of its art. A tile SHALL offer the same hover controls, press, double-click, right-press menu, and Enter and `a` keys as its row. A tile SHALL start no drag.

#### Scenario: A press on a tile picks it

- **WHEN** the user presses a movie's tile
- **THEN** the Hero shows that movie and the tile shows as the Hero's item

#### Scenario: A partly played tile

- **GIVEN** an episode played to 40%
- **WHEN** its tile paints
- **THEN** the tile shows the unplayed mark and 40% progress along the bottom edge of its art

#### Scenario: Enter plays the hovered tile

- **WHEN** the pointer rests on a tile and the user presses Enter
- **THEN** the tile's item plays as a double-click on its row plays it

### Requirement: Each destination names its Fact columns

The Fact columns SHALL be, in priority order after the title: a plain Emby library (including a Movies library in both Grouped and Flat modes): year, runtime, genre. Audiobooks: duration, narrator, genre. Feeds: date, duration. Home: its trailing text. An item with no value SHALL leave its cell empty.

#### Scenario: A Podcasts row at full width

- **GIVEN** a Podcasts destination painting its grouped tree
- **WHEN** a wide Podcasts tree paints an episode row
- **THEN** no Fact columns paint on the tree row, and the row shows its played mark, its title, and its trailing publish date, with no art and no subtitle

#### Scenario: A movie with no genre

- **WHEN** a wide Movies list (Grouped or Flat) paints a movie that has no genre
- **THEN** the genre cell of that row is empty and the other rows keep their genre cells in the same place

### Requirement: A fact shows in one place on a row

A fact that a Fact column holds SHALL NOT also show in the row's subtitle or trailing text. The played or unplayed mark SHALL keep its one place at the trailing end of a flat row and on a tile, after the Fact columns, and SHALL never drop with a column. On an expanded tree row that carries a play state, the mark SHALL lead the title instead. The progress mark SHALL stay on the thumb.

#### Scenario: A movie's year is a column

- **WHEN** a Movies list paints a movie row that shows the year column
- **THEN** the year shows in its column and not under the title

#### Scenario: A narrow list keeps the played mark

- **GIVEN** a list too narrow for any Fact column
- **WHEN** a played row paints
- **THEN** the row shows its played mark at its trailing end
