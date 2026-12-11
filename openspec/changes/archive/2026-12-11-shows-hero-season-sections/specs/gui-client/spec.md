# Spec Delta

## ADDED Requirements

### Requirement: The Shows series Hero body groups the series by season

A Shows series Hero's list band SHALL show each season of the series as one section: a season header, then that season's episode rows. The band SHALL show no column header row and no season dropdown. One season SHALL be selected at a time, and the selected season's section SHALL be the only open one. The selected section SHALL show the season's own image, the season's name, its episode count, and its overview before its episode rows; every other season SHALL show its header alone.

#### Scenario: Every season has a header

- **GIVEN** the Hero shows a series with three seasons
- **WHEN** its list band paints
- **THEN** the band shows three season headers in the series' season order, one of them open

#### Scenario: The selected season heads its own block

- **GIVEN** a season of the shown series holds an image, an episode count, and an overview
- **WHEN** the user selects that season
- **THEN** its section shows the season's image, its name, its episode count, and its overview, then its episode rows

#### Scenario: A season without a Service fact shows none

- **GIVEN** the Service names no overview and no image for a season
- **WHEN** its section opens
- **THEN** the section shows the season's name and its episode count, and no overview and no image

#### Scenario: The band shows no column header and no dropdown

- **WHEN** a Shows series Hero's list band paints
- **THEN** it shows no column header row above the season headers and no season dropdown

#### Scenario: A season whose episodes have not landed

- **GIVEN** a season of the shown series has no episode rows yet
- **WHEN** the user selects that season
- **THEN** its section shows the season's image, name, episode count, and overview, and no episode rows

### Requirement: A press on a season header selects and opens its section

A press on a season header SHALL select that season and open its section, and SHALL close the section that was open. A press on the selected season's header SHALL close its section and leave no season selected. The press SHALL NOT pick a row, start playback, change the queue, or change the series list. A pressed season row of the Shows All list SHALL show its series in the Hero, and SHALL select and open that season's section in the Hero body.

#### Scenario: A press opens a closed season

- **GIVEN** no season of the shown series is selected
- **WHEN** the user presses the second season's header
- **THEN** the second season is selected, its section opens, and no other section is open

#### Scenario: Selecting a season closes the open one

- **GIVEN** the first season's section is open
- **WHEN** the user presses the third season's header
- **THEN** the third season's section opens and the first season's section closes

#### Scenario: A press closes the selected season

- **GIVEN** the second season is selected and its section is open
- **WHEN** the user presses the second season's header again
- **THEN** the section closes, its episode rows do not show, and no season is selected

#### Scenario: A header press changes no playback

- **GIVEN** an episode plays and the queue holds three items
- **WHEN** the user presses a season header of the shown series
- **THEN** the same episode plays, the queue holds the same three items, and the series list's picked row does not change

#### Scenario: A season row press opens the Hero's section

- **GIVEN** the Hero shows a series and its list band holds no selected season
- **WHEN** the user presses that series' second season row in the Shows All list
- **THEN** the Hero's second season is selected and its section opens, the first season's section closes if it was open, and playback does not change

### Requirement: The series Hero's sections start from defaults and keep their state for the session

When the Hero first shows a series in a session, the season holding the playing episode SHALL start selected if the series has it. Else, a one-season series' only season SHALL start selected, and a series of several seasons SHALL start with no season selected. A later track change SHALL NOT select or open a section. When the Hero shows the series again in the session, its sections SHALL be as the user left them. A restart SHALL apply the defaults again.

#### Scenario: Several seasons start closed

- **WHEN** the user picks a series with four seasons and no episode of it plays
- **THEN** the Hero shows four season headers, every section is closed, and no episode row shows

#### Scenario: One season starts open

- **WHEN** the user picks a series with one season
- **THEN** that season's section is open and its episode rows show

#### Scenario: The playing episode's season starts open

- **GIVEN** an episode of a series' second season plays
- **WHEN** the user picks that series, with four seasons, for the first time in the session
- **THEN** the second season's section is open and every other section is closed

#### Scenario: A track change opens no section

- **GIVEN** the Hero shows the second season of a series open
- **WHEN** playback moves to an episode of the series' third season
- **THEN** the second season's section stays open and the third season's section stays closed

#### Scenario: The sections stay as the user left them

- **GIVEN** the user opened the third season's section of a series
- **WHEN** the user picks another series and then picks the first series again
- **THEN** the third season's section is open and every other section is closed

#### Scenario: A restart applies the defaults

- **GIVEN** the user opened the third season's section of a series with four seasons
- **WHEN** the GUI Client starts again, no episode plays, and the user picks that series
- **THEN** every section of the series is closed

### Requirement: Each season header carries the season's own actions

Each season header SHALL offer Play, Shuffle, and Enqueue that act on that season alone: every episode of the season, in the season's episode order. A control's press SHALL NOT select or open a section, and SHALL NOT change the Hero's own actions.

#### Scenario: A season plays on its own

- **GIVEN** the Hero shows a series with three seasons and each season holds episodes
- **WHEN** the user presses the second season's Play control
- **THEN** the queue holds the second season's episodes in their order, and no episode of the first or third season is in it

#### Scenario: A season is enqueued on its own

- **GIVEN** the queue holds one episode and the Hero shows a series with three seasons
- **WHEN** the user presses the third season's Enqueue control
- **THEN** the third season's episodes follow the episode the queue held, in their order

#### Scenario: A season's control opens no section

- **GIVEN** the first season's section is open
- **WHEN** the user presses the second season's Play control
- **THEN** the first season stays selected and open, and the second season's section stays closed

### Requirement: A Shows episode's detailed row shows its title, runtime, and description

An episode row of a series Hero's selected season SHALL show the episode's title, its runtime, and its description. The row SHALL carry the episode's play state: a played episode SHALL show its played mark, and a partly played one SHALL show its progress. The row SHALL keep its hover Play and Enqueue controls and its double-click play.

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

### Requirement: The series Hero body loads every season's episodes

When the Hero shows a series, the Client core SHALL load the episodes of every season of the series, a few at a time, without waiting for the reader to open a section, and SHALL keep what it holds. Sections SHALL show their episode rows as the loads land.

#### Scenario: Sections fill in as the episodes land

- **GIVEN** the Hero shows a series whose seasons' episodes have not landed
- **WHEN** the episodes of the seasons arrive
- **THEN** each season's rows show as its load lands, with no press needed

#### Scenario: The loads are bounded

- **GIVEN** a series with twelve seasons, none of whose episodes are held
- **WHEN** the Hero shows the series
- **THEN** the Client core loads a few seasons at a time and the rest wait their turn

## MODIFIED Requirements

### Requirement: The Hero list bands follow the destination

Music, a Shows series, Audiobooks, and Feeds SHALL show their Hero list band under the cast. Home, Podcasts, plain Emby libraries, and a flat Shows episode Hero SHALL NOT show a list band. The Music track band and a Shows series' season band SHALL paint bare, with no titled section header. The Audiobooks chapter band and the Feeds entry band SHALL have a titled section header. A Shows series' band SHALL show the series grouped by season, as the requirement "The Shows series Hero body groups the series by season" states. A destination SHALL map its facts onto the stacked column and SHALL NOT add a layout or paint its own copy of a part.

#### Scenario: A Feeds entry's Hero

- **WHEN** the Hero shows an entry of a feed
- **THEN** the list band holds that feed's entries, newest first, with the selected entry marked

#### Scenario: A TV series' actions act on the whole series

- **WHEN** a series is selected and the user presses the Hero's Play or Enqueue
- **THEN** every season of the series is played or appended, in season and episode order

#### Scenario: A TV series' actions act on the selected season

- **GIVEN** a series Hero whose second season is selected
- **WHEN** the user presses that season header's Play or Enqueue control
- **THEN** the second season is played or appended, and no other season's episodes are

#### Scenario: A TV series shows its seasons

- **WHEN** the Hero shows a series with three seasons
- **THEN** its list band shows the three seasons as sections, one of them open, and no season dropdown

### Requirement: Library lists and Workspace tables paint through shared parts

The Library's pills, the Hero's meta line, letter headings, scrollers, Workspace tables, and Hero action buttons SHALL each have one painter that every destination in scope uses. Every list of data in the GUI (each Library list, the Playlists tree, the Queue, and each Hero Workspace table, the Music artist page included) SHALL paint through the one list component, and no list SHALL paint a row of its own. A Library list row and a Playlists row SHALL have one of three levels, and every row of one level SHALL look the same in every list that paints the same List layout, with the look of that level in the Music list:

- A top-level row (the Music artist row's look) is every row of a flat list and the top-level row of every tree list (a Music artist, a Shows series, a Playlists playlist). It SHALL paint through the flat row, with its art thumb (`library-row-artwork`) when the item has art.
- A branch row (the Music album row's look) is a Music album or a Shows season. It SHALL paint as the list's branch row.
- A leaf row (the Music track row's look) is a Music track, a Shows episode, or a Playlists item. It SHALL paint as the list's leaf row.

A destination SHALL supply the row's data and the meaning of its acts, and SHALL NOT supply or restate the row's look, its structure, or its handlers. The Queue and each Workspace table SHALL keep their own look through their own values of the list's look tokens, and SHALL share the list's mechanics: scrolling, the visible-row window, selection, hover, the hover controls, the row menu, and the play marks. The list rows and the Workspace table rows SHALL carry one play state, and the played title tone and the resume percent SHALL come from one derivation shared by both; no destination SHALL convert the play state into a second state of its own. A plain Emby library's row SHALL carry the play state its item carries, derived by the one shared Emby derivation the TUI's rows use, in plain mode and in feed-group mode alike. A row whose item carries a play state SHALL show its played or unplayed mark and look, as the requirement "Rows mark their played state" states; a row whose item carries no play state SHALL show neither. A Workspace table SHALL paint a number cell, a title, a duration, and a progress run, and a sectioned body's rows SHALL show the row's own facts: a Music track's number, title, and duration, and a Shows episode's title, runtime, and description. Every Workspace table but a sectioned body's (the album Hero's tracklist, the artist page's list band, and a Shows series' season band) SHALL paint a header row. When the Hero pane is too narrow for every column, the Workspace table SHALL drop the progress run first and the duration next, and SHALL keep the number cell and the title. The row that plays at the playhead SHALL show as the playing row over its whole width, with its title emphasised and a playing mark in place of its number. In a Music Hero's Workspace table, the playing row SHALL show only the playing mark in place of its number, and in a Shows series' season band the playing episode's row SHALL show the playing mark with no playing fill and no emphasised title. The playing mark SHALL move while playback plays, and SHALL stand still while playback is paused. A highlight that is not the playing row SHALL still mark focus only. An Audiobooks chapter row SHALL show its number when it is not the playing row. The Music artist page's album headers and a Shows series' season headers SHALL be heading rows of their Workspace table, which no press selects; a press on one SHALL open or close its section, and a season header SHALL also carry the season's own controls.

#### Scenario: A list row looks the same in every destination

- **WHEN** a Home, Emby, Music artist, Shows series, Shows New, Shows Upcoming, Audiobooks, Podcasts, Feeds, or Playlists playlist row paints in the Compact list layout or in a tree list
- **THEN** it paints through the flat row with the same height, title, subtitle, trailing text, and selection fill as a Music artist row

#### Scenario: Continue watching shows the time left

- **WHEN** a Home Continue watching row paints
- **THEN** its trailing text is the time left in that item

#### Scenario: A nested row keeps its look

- **WHEN** a Shows season row, a Shows episode row, or a Playlists item row paints
- **THEN** a season paints as the branch row and an episode or a Playlists item paints as the leaf row, each without a thumb
- **AND** a season looks as a Music album row looks, and an episode or a Playlists item looks as a Music track row looks

#### Scenario: The Queue keeps its look on the shared list

- **WHEN** the Queue paints its rows
- **THEN** each row keeps its ordinal, its title, its duration, its progress ring, its now-playing fill, its marked fill, and its divider as before this change
- **AND** its scrolling, hover, hover Play control, and row menu follow the same rules as a Library list's

#### Scenario: A played row mutes its title

- **GIVEN** a list row's item carries a play state
- **WHEN** the item is played
- **THEN** the row shows the played mark and the played look

#### Scenario: An Emby library row carries the shared play state

- **GIVEN** a plain Emby library row whose item is played, partly played with a resumable position, or not played
- **WHEN** the row paints, in plain mode or in feed-group mode
- **THEN** a played item's row shows the played mark and the played look
- **AND** a partly played item's row shows the unplayed mark and the unplayed look
- **AND** a row of an item that is not played shows the unplayed mark
- **AND** a collection row (a folder, a boxset, or a series) carries the same state by the same derivation
- **AND** a music item's row is ordinary, whatever its stored played or resume facts

#### Scenario: A row with no play state shows no mark

- **GIVEN** a Music track row or a Playlists item row, whose item carries no play state
- **WHEN** the row paints
- **THEN** the row shows no played or unplayed mark and keeps its present look

#### Scenario: A Workspace row carries the shared play state

- **GIVEN** a Workspace destination carries a play state on its rows, as the Shows episodes Workspace and the Feeds entries Workspace do
- **WHEN** a Workspace row paints
- **THEN** the row carries the play state the list rows carry, and no second state or percent beside it
- **AND** a played row shows the played mark and look, a partly played row shows the unplayed mark and paints its progress run at its resume percent, and an ordinary row shows the unplayed mark and paints no progress run

#### Scenario: The playing Workspace row keeps its own mark

- **GIVEN** a Workspace row outside a Music Hero is the one playing at the playhead
- **WHEN** the row paints
- **THEN** the whole row shows as the playing row, its title is emphasised, and the playing mark shows in place of its number
- **AND** the row's carried play state does not change that look, and the row shows no played or unplayed mark

#### Scenario: A Music Hero's playing row shows only the mark

- **GIVEN** a track row of the album Hero or the artist page is the one playing at the playhead
- **WHEN** the row paints
- **THEN** the playing mark shows in place of its number, and the row shows no playing fill and no emphasised title

#### Scenario: A season band's playing row shows only the mark

- **GIVEN** an episode row of a Shows series Hero is the one playing at the playhead
- **WHEN** the row paints
- **THEN** it shows the playing mark, no playing fill, and no emphasised title

#### Scenario: The playing mark moves only while playback plays

- **GIVEN** a Hero list shows the row that plays at the playhead
- **WHEN** playback plays, and then the user pauses it
- **THEN** the playing mark moves while playback plays, and stands still while it is paused

#### Scenario: A playing episode or entry shows the playing mark

- **GIVEN** a Shows episode or Feeds entry in a Hero list is the one playing at the playhead
- **WHEN** its Workspace row paints
- **THEN** the row shows the playing mark

#### Scenario: A partly played row with no percent stays ordinary

- **GIVEN** a Workspace row is partly played and carries no resume percent
- **WHEN** the row paints
- **THEN** the row paints no progress run and shows the unplayed mark

#### Scenario: An artist page album label is a heading

- **WHEN** the Hero shows the Music artist page
- **THEN** each album header paints as a heading row of the artist page's Workspace table, and a press on it opens or closes its section and selects no row

#### Scenario: A season header is a heading

- **WHEN** the Hero shows a Shows series
- **THEN** each season header paints as a heading row of the season band, a press on it selects and opens that season, and it selects no list row

#### Scenario: A Music Hero paints no header row

- **WHEN** the Hero shows a picked album, an artist page, or a Shows series
- **THEN** its Workspace table paints no header row above the rows

#### Scenario: A narrow Hero pane keeps the track titles

- **GIVEN** the Hero shows an album and the Hero pane is at its minimum width
- **WHEN** the tracklist paints
- **THEN** each track row shows its number and its title, and the columns that do not fit are absent
