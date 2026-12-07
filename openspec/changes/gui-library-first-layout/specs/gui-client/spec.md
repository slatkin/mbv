# Spec Delta

## MODIFIED Requirements

### Requirement: The window arrangement follows the Library column width

The GUI Client SHALL arrange the panels from the measured Library column width (the window width minus the Queue panel's current width), with thresholds from the canvas sizes: Mini below 480 px, Narrow from 480 px, and Wide from 880 px with at least 600 px of height. The Queue panel SHALL keep its own four states inside each arrangement. In Mini only the Queue panel SHALL show, and no key or press SHALL change that. In Wide the Hero pane SHALL be at the left edge of the Library panel and the list SHALL be to its right, between the Hero pane and the Queue panel, and the list SHALL take every width the Hero pane leaves.

#### Scenario: The window is Mini

- **WHEN** the Library column width is below 480 px
- **THEN** only the Queue panel shows

#### Scenario: A key in Mini does not show the Library

- **GIVEN** the window is Mini
- **WHEN** the user presses any key or presses anywhere in the window
- **THEN** only the Queue panel shows

#### Scenario: The window is Narrow

- **WHEN** the Library column width is Narrow
- **THEN** both panels show, the Library panel shows its list without a Hero pane, and picking an item opens the Hero as an overlay over the list

#### Scenario: The window is Wide

- **WHEN** the Library column width is Wide and the height guard holds
- **THEN** both panels show and the Hero pane sits beside the list

#### Scenario: The Wide list is at the left window edge

- **GIVEN** the Library column width is Wide, the height guard holds, and the section carries no Hero
- **WHEN** the window paints
- **THEN** the list starts at the left window edge and fills the Library column

#### Scenario: The Wide Hero pane is at the left window edge

- **GIVEN** the Library column width is Wide, the height guard holds, and the section carries a Hero
- **WHEN** the window paints
- **THEN** the Hero pane starts at the left window edge
- **AND** the list is to the right of the Hero pane and to the left of the Queue panel, and fills the width between them

#### Scenario: The window is resized across a threshold

- **GIVEN** a collection pill is selected and the Hero shows an item
- **WHEN** the Library column width crosses a threshold
- **THEN** the arrangement changes and the selected pill and the Hero's item do not change

### Requirement: The panel widths persist across launches

The Queue panel's column width and the Wide Hero pane's width that the user dragged SHALL persist across launches of the GUI Client, and a double-click SHALL reset a divider to its default and save the default. A saved width that is missing or unreadable SHALL fall back to the default. A drag of the Queue divider toward the left window edge SHALL make the Queue column wider. A drag of the Hero divider toward the right window edge SHALL make the Hero pane wider. A list width saved by an earlier GUI Client SHALL load as no width. A width saved before the columns changed sides SHALL load as the same column's width.

#### Scenario: A dragged divider survives a restart

- **GIVEN** the user dragged the Hero divider so the Hero pane is 300 px wide
- **WHEN** the GUI Client starts again
- **THEN** the Hero pane opens at 300 px

#### Scenario: A drag to the left widens the Queue column

- **GIVEN** both panels show, the Queue panel is not collapsed, and a Queue column 50 px wider is inside the allowed width range
- **WHEN** the user drags the Queue divider 50 px to the left
- **THEN** the Queue column is 50 px wider and the Library column is 50 px narrower

#### Scenario: A drag to the right widens the list

- **GIVEN** the Library column width is Wide, the height guard holds, the Hero pane shows, and the Queue column is 50 px wider than its minimum
- **WHEN** the user drags the Queue divider 50 px to the right
- **THEN** the Queue column is 50 px narrower, the list is 50 px wider, and the Hero pane keeps its width

#### Scenario: A drag to the right widens the Hero pane

- **GIVEN** the Library column width is Wide, the height guard holds, and a Hero pane 50 px wider is inside the allowed width range
- **WHEN** the user drags the Hero divider 50 px to the right
- **THEN** the Hero pane is 50 px wider and the list is 50 px narrower

#### Scenario: An earlier list width does not load

- **GIVEN** an earlier GUI Client saved a list width of 420 px and no Hero pane width
- **WHEN** the GUI Client starts
- **THEN** the Hero pane opens at 260 px and the list fills the rest of the Library column

#### Scenario: A saved Queue width keeps its column

- **GIVEN** an earlier GUI Client saved a Queue column width of 460 px
- **WHEN** the GUI Client starts
- **THEN** the Queue column at the right window edge opens at 460 px

### Requirement: The Hero shows the picked item with its actions

The Hero SHALL show the picked album with its square artwork, its title, its meta line, and its tracklist, or, while an artist is picked, the artist page that the requirement "A picked Music artist shows an artist page" states. The album Hero's meta line SHALL show the artist, then the album's year, track count, and total time. It SHALL NOT show the selected collections, the artist's album count, or the artist's track count and total time: those facts belong to the Library Status bar and the artist page. It SHALL offer Play, Shuffle, Enqueue with the key hint `a`, and More actions. Shuffle SHALL play the picked album's own items shuffled, as the album's menu Shuffle entry does, and SHALL leave the artist's other albums out of the queue. Play SHALL replace the queue and start the item without any confirmation prompt (user decision 2026-11-27: no confirmation stands before a queue replacement). More actions SHALL open the item's menu. A tracklist row SHALL show the hover controls that the requirement "GUI Library rows show hover controls" defines, and a double-click on a tracklist row SHALL play that track, as it does in every Workspace list (Shows episodes, Audiobooks chapters, Feeds entries). The tracklist row of the track playing at the playhead SHALL show as the playing row, as the requirement "Library lists and Workspace tables paint through shared parts" states.

#### Scenario: The Hero paints a picked album

- **WHEN** the user picks the album Licensed to Ill
- **THEN** the Hero shows, from top to bottom, the square artwork, the title Licensed to Ill, a meta line with the artist, the year, the track count, and the time, the actions, and the tracklist
- **AND** the Hero shows no selected collections, no album count, no artist track count, and no artist total time

#### Scenario: Shuffle plays the picked album alone

- **GIVEN** the Hero shows a picked album of an artist with two albums
- **WHEN** the user presses the Hero's Shuffle control
- **THEN** the queue is replaced with the picked album's playable items in shuffled order, and the artist's other album contributes nothing

#### Scenario: Play next from the Hero

- **WHEN** the Hero shows a picked album
- **THEN** it offers no Play next control, and the `n` key admits nothing

#### Scenario: A tracklist row's hover controls

- **WHEN** the pointer is over a tracklist row and the user presses its Enqueue control
- **THEN** that track is appended at the end of the queue

#### Scenario: A tracklist row is played

- **GIVEN** the pointer is over a tracklist row
- **WHEN** the user presses the row's Play control, or double-clicks the row
- **THEN** the track plays: the queue is replaced, as a double-clicked list track is

#### Scenario: More actions opens the item menu

- **WHEN** the user presses the Hero's More actions control
- **THEN** the item's menu opens in the row-menu look, and each entry runs its action for that item

### Requirement: A picked Music artist shows an artist page

A press on a Music artist row SHALL pick the artist, and the Hero SHALL show the artist page for it. The press SHALL NOT open or close the row. The artist page SHALL paint in the Hero's stacked column: the artist's artwork, the artist name as its title, and a meta line with the artist's album count, the span of the artist's release years, and the artist's track count and total time once every album of the artist has loaded its tracks. Its actions SHALL be Play, Shuffle, and Enqueue. Its list band SHALL show the artist's tracks grouped by album, in the order of the albums in the list and then in disc and track order, with one label for each album that shows the album's name and release year. The artist page SHALL offer no More actions control.

Play, Shuffle, and Enqueue SHALL act on the whole artist: every album of the artist that the list holds, in the list's album order. The artist page's Shuffle SHALL therefore play the whole artist, unlike the album Hero's Shuffle, which plays its one album. A double-click on a track row of the page, its hover Play control, or Enter while the pointer rests on it SHALL replace the queue and start playback from that track through the rest of the tracks that the page shows, in the page's order, and it SHALL NOT stop at the end of the track's album. A track row's hover Enqueue control SHALL append only that track. A press on a track row, and a press on an album label, SHALL change nothing.

The artist page SHALL load the tracks of every album of the artist when the artist is picked, and SHALL show each album's group as its tracks arrive. An album whose tracks have not loaded SHALL show its label and no rows, and SHALL NOT be part of a played sequence. The artist's row SHALL stay marked in the list while the Hero shows its page. A press on an album row or a track row of the list SHALL end the artist page and show that album. The artist page SHALL NOT be saved in the launch location.

#### Scenario: An artist row is pressed

- **GIVEN** the Hero shows an album
- **WHEN** the user presses a Music artist row
- **THEN** the Hero shows the artist page for that artist, and the artist row is marked
- **AND** the artist row does not open or close

#### Scenario: The page fills in as the tracks load

- **GIVEN** the user presses an artist whose albums have not loaded their tracks
- **WHEN** the tracks of the albums arrive
- **THEN** each album's group shows its tracks as they arrive, and the track count and total time show in the meta line once every album has loaded

#### Scenario: A track is played from the artist page

- **GIVEN** the artist page shows three loaded albums
- **WHEN** the user double-clicks the first track of the second album
- **THEN** the queue is replaced and playback starts at that track
- **AND** the queue holds that track, the rest of the second album, and every track of the third album, in order

#### Scenario: Enter plays the hovered artist page track

- **WHEN** the pointer rests on a track row of the artist page and the user presses Enter
- **THEN** the track plays as a double-click on the row plays it

#### Scenario: Play acts on the whole artist

- **WHEN** the artist page shows an artist with two albums and the user presses Play
- **THEN** the queue is replaced with every track of the first album followed by every track of the second album, and playback starts at the first track

#### Scenario: Enqueue acts on the whole artist

- **WHEN** the artist page shows an artist with two albums and the user presses Enqueue
- **THEN** every track of the first album followed by every track of the second album is appended to the queue, and the queue's current item does not change

#### Scenario: Shuffle acts on the whole artist

- **GIVEN** the artist page shows an artist with two albums
- **WHEN** the user presses the artist page's Shuffle control
- **THEN** the queue is replaced with every track of the first album and of the second album, in shuffled order

#### Scenario: An album row ends the artist page

- **GIVEN** the Hero shows an artist page
- **WHEN** the user presses an album row of the list
- **THEN** the Hero shows that album

#### Scenario: A track row of the list ends the artist page

- **GIVEN** the Hero shows an artist page
- **WHEN** the user presses a track row of the list
- **THEN** the Hero shows the album of that track

#### Scenario: A selection that drops the artist

- **GIVEN** the Hero shows the artist page of an artist who is in the Hip-Hop group only
- **WHEN** the user checks only Soul
- **THEN** the Hero shows an album, as it does for any Music selection

#### Scenario: A selection that keeps the artist

- **GIVEN** the Hero shows the artist page of an artist who is in the Hip-Hop and Soul groups
- **WHEN** the user checks only Hip-Hop and then also checks Soul
- **THEN** the Hero still shows the artist page

#### Scenario: The artist page is not kept across a restart

- **GIVEN** the GUI Client quit while the Hero showed an artist page
- **WHEN** the GUI Client starts again and the user opens Music
- **THEN** the Hero shows the kept album of the group, and no artist page

#### Scenario: The overlay shows the artist page

- **GIVEN** the arrangement is Narrow
- **WHEN** the user presses a Music artist row and then chooses View Detail from the row's menu
- **THEN** the Hero overlay opens and shows the artist page

### Requirement: The sort control is the rightmost item of the title line

The sort control SHALL sit on the list header's title line as its rightmost item. Where the title line holds a view dropdown trigger, the sort control SHALL sit directly to the right of that trigger; where it holds only a collection dropdown trigger, the sort control SHALL sit directly to the right of that trigger. Where both dropdowns paint, the collection dropdown trigger SHALL sit directly to the left of the view dropdown trigger. Where the title line holds a List layout switch, the switch SHALL sit directly to the right of the refresh control, to the left of every dropdown trigger and the sort control. The sort control SHALL NOT add a row between the top bar and the list.

#### Scenario: Podcasts title line

- **WHEN** the Podcasts destination paints
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the collection dropdown trigger, then the sort control at the right end

#### Scenario: A plain library title line

- **WHEN** a Movies library paints
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the view dropdown trigger, then the sort control at the right end

#### Scenario: A feed-group library title line

- **WHEN** an Emby library in feed-group mode paints its All view
- **THEN** the title line shows the Service mark at the left, then the refresh button, then the List layout switch, then the collection dropdown trigger, then the view dropdown trigger, then the sort control at the right end

### Requirement: Library lists and Workspace tables paint through shared parts

The Library's pills, the Hero's meta line, letter headings, scrollers, Workspace tables, and Hero action buttons SHALL each have one painter that every destination in scope uses. Every list of data in the GUI (each Library list, the Playlists tree, the Queue, and each Hero Workspace table, the Music artist page included) SHALL paint through the one list component, and no list SHALL paint a row of its own. A Library list row and a Playlists row SHALL have one of three levels, and every row of one level SHALL look the same in every list that paints the same List layout, with the look of that level in the Music list:

- A top-level row (the Music artist row's look) is every row of a flat list and the top-level row of every tree list (a Music artist, a Shows series, a Playlists playlist). It SHALL paint through the flat row, with its art thumb (`library-row-artwork`) when the item has art.
- A branch row (the Music album row's look) is a Music album or a Shows season. It SHALL paint as the list's branch row.
- A leaf row (the Music track row's look) is a Music track, a Shows episode, or a Playlists item. It SHALL paint as the list's leaf row.

A destination SHALL supply the row's data and the meaning of its acts, and SHALL NOT supply or restate the row's look, its structure, or its handlers. The Queue and each Workspace table SHALL keep their own look through their own values of the list's look tokens, and SHALL share the list's mechanics: scrolling, the visible-row window, selection, hover, the hover controls, the row menu, and the play marks. The list rows and the Workspace table rows SHALL carry one play state, and the played title tone and the resume percent SHALL come from one derivation shared by both; no destination SHALL convert the play state into a second state of its own. A plain Emby library's row SHALL carry the play state its item carries, derived by the one shared Emby derivation the TUI's rows use, in plain mode and in feed-group mode alike. A row whose item carries a play state SHALL show its played or unplayed mark and look, as the requirement "Rows mark their played state" states; a row whose item carries no play state SHALL show neither. A Workspace table SHALL paint a header row, a number cell, a title, a duration, and a progress run. When the Hero pane is too narrow for every column, the Workspace table SHALL drop the progress run first and the duration next, and SHALL keep the number cell and the title. The row that plays at the playhead SHALL show as the playing row over its whole width, with its title emphasised and a playing mark in place of its number. A highlight that is not the playing row SHALL still mark focus only. An Audiobooks chapter row SHALL show its number when it is not the playing row. The Music artist page's album labels SHALL be heading rows of its Workspace table, which no press selects.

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

- **GIVEN** a Workspace row is the one playing at the playhead
- **WHEN** the row paints
- **THEN** the whole row shows as the playing row, its title is emphasised, and the playing mark shows in place of its number
- **AND** the row's carried play state does not change that look, and the row shows no played or unplayed mark

#### Scenario: A playing episode or entry shows the playing mark

- **GIVEN** a Shows episode or Feeds entry in a Hero list is the one playing at the playhead
- **WHEN** its Workspace row paints
- **THEN** the row shows the playing mark in place of its number

#### Scenario: A partly played row with no percent stays ordinary

- **GIVEN** a Workspace row is partly played and carries no resume percent
- **WHEN** the row paints
- **THEN** the row paints no progress run and shows the unplayed mark

#### Scenario: An artist page album label is a heading

- **WHEN** the Hero shows the Music artist page
- **THEN** each album label paints as a heading row of the artist page's Workspace table, and a press on it changes nothing

#### Scenario: A narrow Hero pane keeps the track titles

- **GIVEN** the Hero shows an album and the Hero pane is at its minimum width
- **WHEN** the tracklist paints
- **THEN** each track row shows its number and its title, and the columns that do not fit are absent

## ADDED Requirements

### Requirement: The Hero paints one stacked column

The Hero SHALL paint its parts stacked in this order, with no part beside another: the artwork, the title, the meta line, the actions with the favourite heart, the overview, the labelled fact rows, the cast, and the list band. An absent part SHALL leave no space. The artwork and the title SHALL be pinned above the rest: they never scroll, and the meta line through the list band scroll under them as one scrolling body, which SHALL keep at least 120 px of scroll room at every supported pane height. The Wide Hero pane and the Narrow Hero overlay SHALL paint the same stack. The Hero SHALL paint no header band and no backdrop.

#### Scenario: A movie's Hero

- **GIVEN** a movie with a year, two genres, a runtime, an IMDb link, a director, a release date, a studio, an overview, and a cast
- **WHEN** the Hero shows the movie
- **THEN** the Hero shows, from top to bottom, the poster, the movie's title, a meta line with the year, the genres, the runtime, and the IMDb link, the actions, the overview, rows for the director, the release date, and the studio, and the cast names
- **AND** no part of the Hero sits beside another part, and no backdrop shows

#### Scenario: A Podcasts episode's Hero

- **WHEN** the Hero shows an episode of a podcast
- **THEN** the title is the episode's name and the meta line starts with the podcast's name, then the publish date and the duration
- **AND** no Episodes list band shows in the Hero

### Requirement: The Hero title is the picked item's own name

The Hero's title SHALL be the picked item's own name. When the item belongs to a larger unit (the series of an episode, the podcast of an episode, the feed of an entry, the artist of an album), the meta line SHALL start with that unit's name, followed by the item's short facts. A Home Hero's link to the item's library place SHALL be the larger unit's name when the item has one, else the title.

#### Scenario: A flat episode names its series in the meta line

- **WHEN** a Home or flat Shows Hero shows an episode whose payload names a series
- **THEN** the title is the episode's name and the meta line starts with the series name

#### Scenario: A Home Hero's series name opens its library place

- **WHEN** the user presses the series name in the meta line of a Home Hero that shows an episode
- **THEN** the TV library becomes the active destination with that show selected

#### Scenario: A Home movie's title opens its library place

- **WHEN** the user presses the title of a Home Hero that shows a movie
- **THEN** the movie's library becomes the active destination with that movie selected

#### Scenario: A Home feed entry has a plain title

- **WHEN** a Home Hero shows a feed entry
- **THEN** the meta line starts with the feed's name, and neither the feed's name nor the title is a link

### Requirement: The Hero artwork follows the List layout

In the Compact and Large list layouts and in a list with no List layout, the Hero SHALL show a video item's poster and an audio item's cover. In the Thumbnails layout, the Hero SHALL show a video item's backdrop, or its poster when it has no backdrop, and SHALL show no artwork for an audio item. The artwork SHALL fill the Hero pane's inner width (the pane width less the column's padding) and SHALL be capped at 320 px tall, cropping taller art inside the rounded box.

#### Scenario: A movie in Thumbnails

- **GIVEN** a Movies list in the Thumbnails layout and a movie with a backdrop
- **WHEN** the user picks the movie
- **THEN** the Hero shows the movie's backdrop and not its poster

#### Scenario: A podcast episode in Thumbnails

- **GIVEN** a Podcasts list in the Thumbnails layout
- **WHEN** the user picks an episode
- **THEN** the Hero shows no artwork and starts with the title

#### Scenario: A movie with no backdrop in Thumbnails

- **GIVEN** a Movies list in the Thumbnails layout and a movie with no backdrop
- **WHEN** the user picks the movie
- **THEN** the Hero shows the movie's poster

### Requirement: The Hero overview opens in full on request

The Hero SHALL show at most about six lines of the overview. When the overview is longer, a control under it SHALL show the rest, and a second press SHALL cut it again. A shorter overview SHALL show no control. A new pick SHALL show the new overview cut.

#### Scenario: A long overview

- **GIVEN** a movie whose overview is ten lines long at the Hero pane's width
- **WHEN** the Hero shows the movie and the user presses the control under the overview
- **THEN** the Hero first shows about six lines and the control, and after the press shows all ten lines

#### Scenario: A new pick cuts the overview

- **GIVEN** the Hero shows a full overview after a press on the control
- **WHEN** the user picks another item with a long overview
- **THEN** the Hero shows the new overview cut, with the control

### Requirement: The Hero cast is a list of names

The cast section SHALL show each person who is not a director by name only, as a names-only carded list: one bordered, rounded card with a padded row per name, the rows alternating fills, one column, with no photo, no initials, and no role. A director SHALL show in a director fact row and not in the cast. The Client core SHALL fetch no cast photo.

#### Scenario: A movie's cast

- **WHEN** the Hero shows a movie with a director and three actors
- **THEN** the cast section lists the three actors' names and no photo, initials, or role
- **AND** the director shows in the director row only

### Requirement: Each Hero fact shows in one place

Each Hero fact SHALL show in one place only. The short facts (a year, a genre, a runtime or duration, a count, an external link) SHALL be in the meta line, and the facts that need a label (a director, a full release date, a studio or network, an author, a publish date) SHALL be label and value rows. A full release date row MAY show while the meta line shows the year. A link in the meta line SHALL open that link when pressed.

#### Scenario: An IMDb link is pressed

- **WHEN** the user presses the IMDb link in a movie Hero's meta line
- **THEN** the link opens

### Requirement: The Hero list bands follow the destination

Music, a Shows series, Audiobooks, and Feeds SHALL show their Hero list band under the cast. Home, Podcasts, plain Emby libraries, and a flat Shows episode Hero SHALL NOT show a list band. The Music track band and a Shows series' episode band SHALL paint bare, with no titled section header. The Audiobooks chapter band and the Feeds entry band SHALL have a titled section header. A destination SHALL map its facts onto the stacked column and SHALL NOT add a layout or paint its own copy of a part.

#### Scenario: A Feeds entry's Hero

- **WHEN** the Hero shows an entry of a feed
- **THEN** the list band holds that feed's entries, newest first, with the selected entry marked

#### Scenario: A TV series' actions act on the selected season

- **WHEN** a series is selected and the user presses Play or Enqueue
- **THEN** the selected season is played or appended

### Requirement: No Hero shows playback progress

No Hero SHALL show playback progress: no progress bar, no resume position, and no remaining time. The queue handles playback, and Play SHALL still resume from the stored position.

#### Scenario: A partly played item shows no progress

- **GIVEN** a movie or an audiobook was played to half its length
- **WHEN** the Hero shows it
- **THEN** the Hero shows no progress bar, no resume position, and no remaining time
- **AND** a press on Play starts the item from its stored position

### Requirement: The Hero pane width stays in its range

The Wide Hero pane SHALL be 260 px wide by default. A drag SHALL hold its width between 220 px and 368 px, and never wider than the Library column width less 320 px, so the list keeps its 320 px in a narrow Library column. A double-click on the Hero divider SHALL reset the width to 260 px. A saved width SHALL be held in the same range again when the Library column narrows.

#### Scenario: A double-click resets the Hero pane

- **GIVEN** the user dragged the Hero pane to 340 px
- **WHEN** the user double-clicks the Hero divider
- **THEN** the Hero pane is 260 px wide and 260 px is saved

#### Scenario: The Hero pane keeps the list its minimum

- **GIVEN** the Library column is 660 px wide
- **WHEN** the user drags the Hero divider far to the right
- **THEN** the Hero pane stops at 340 px and the list keeps 320 px

#### Scenario: The Hero pane stops at its cap

- **GIVEN** the Library column is 900 px wide
- **WHEN** the user drags the Hero divider far to the right
- **THEN** the Hero pane stops at 368 px

#### Scenario: The Hero pane stops at its minimum

- **WHEN** the user drags the Hero divider far to the left
- **THEN** the Hero pane stops at 220 px

### Requirement: The Hero pane is absent without a Hero

In Wide, while the Library section carries no Hero, the Hero pane and its divider SHALL be absent and the list SHALL take the whole Library column. The Hero pane SHALL scroll its content on its own, apart from the list.

#### Scenario: The Shows Upcoming view

- **GIVEN** the arrangement is Wide
- **WHEN** the Shows destination paints its Upcoming view, whose rows have no Hero
- **THEN** no Hero pane and no Hero divider show, and the list starts at the left window edge

#### Scenario: The Hero scrolls alone

- **GIVEN** the Hero shows an album with a long tracklist
- **WHEN** the user scrolls over the Hero pane
- **THEN** the Hero pane scrolls and the list does not

## REMOVED Requirements

### Requirement: Every Hero is one frame with the largest unit as its title

**Reason**: The Hero moves to a narrow pane at the left window edge and paints one stacked column. The header band, the fact pills, the detail block beside the art, the blurred backdrop, and the largest-unit title rule go.

**Migration**: The requirements "The Hero paints one stacked column", "The Hero title is the picked item's own name", "The Hero artwork follows the List layout", "The Hero overview opens in full on request", "The Hero cast is a list of names", "Each Hero fact shows in one place", "The Hero list bands follow the destination", and "No Hero shows playback progress" hold the behaviour that stays.
