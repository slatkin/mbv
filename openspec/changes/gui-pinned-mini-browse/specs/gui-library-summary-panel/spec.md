# Spec Delta

## MODIFIED Requirements

### Requirement: Eligible Library destinations mount one fixed tabbed summary panel at the top

Every Emby Shows, Emby Movies (Grouped and Flat), Emby homevideos feed-view, plain Emby, and Audiobookshelf Podcasts destination SHALL mount one always-open tabbed summary panel between the list header and the main scrolling list or tree. The panel SHALL stay fixed above the main list and SHALL NOT scroll away with it. Home, Music, Audiobooks, Feeds, Search results, and Playlists SHALL paint no summary panel. The Mini browse of a pinned Queue view (`gui-pin-window`) SHALL paint no summary panel for any destination, and the list SHALL take the panel's height; the panel's tab, mode, and window state SHALL stay saved for the next paint.

#### Scenario: Eligible destinations show the summary panel above the main list

- **WHEN** the user opens an Emby Shows, Emby Movies, Emby homevideos feed-view, plain Emby, or Audiobookshelf Podcasts destination
- **THEN** the tabbed summary panel paints fixed at the top directly under the list header
- **AND** scrolling the main list or tree below leaves the summary panel in place

#### Scenario: Movies keeps the summary panel in both Grouped and Flat modes

- **GIVEN** an Emby Movies destination
- **WHEN** the user switches between Grouped mode and Flat mode
- **THEN** the tabbed summary panel remains mounted at the top in both modes

#### Scenario: Excluded destinations paint no summary panel

- **WHEN** the user opens Home, a Music destination, Audiobooks, or Feeds
- **THEN** no summary panel paints above the list

#### Scenario: The Mini browse paints no summary panel

- **GIVEN** the window is pinned and shows the Queue view
- **WHEN** the user opens Shows in the Mini browse
- **THEN** the Shows list paints directly under the list header with no summary panel

#### Scenario: The Full view keeps the summary panel

- **GIVEN** the Shows summary panel is on its Upcoming tab in the pinned Full view
- **WHEN** the user returns to the Queue view, browses Shows in the Mini browse, and later opens the Full view again
- **THEN** the Shows summary panel paints again on its Upcoming tab
