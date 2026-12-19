# audiobookshelf-podcast-library-ui Specification

## Purpose

Provides an Audiobookshelf podcast browsing experience: a grouped accordion tree of one band per subscribed show under a Library summary panel whose Recent tab holds the newest downloaded episodes, with a Wide-only episode hero over the parent show's cover and ordinary episode rows in every other geometry.

## Related

- [ADR 0051: Wide Hero Pane Sits Right Of The List](../../../docs/adr/0051-wide-hero-pane-sits-right-of-the-list.md)
- [Podcast](../../../CONTEXT.md#podcast)
- [Audiobookshelf library](../../../CONTEXT.md#audiobookshelf-library)
- [Group heading](../../../CONTEXT.md#group-heading)
- [Wide hero](../../../CONTEXT.md#wide-hero)
- [Hero pane](../../../CONTEXT.md#hero-pane)
- [Hero header](../../../CONTEXT.md#hero-header)
- [Selector row](../../../CONTEXT.md#selector-row)
- [Library panel](../../../CONTEXT.md#library-panel)
- [Collection row](../../../CONTEXT.md#collection-row)
- [Tree list](../../../CONTEXT.md#tree-list)
- [Library summary panel](../../../CONTEXT.md#library-summary-panel)
- [gui-tree-navigation](../gui-tree-navigation/spec.md)
- [gui-library-summary-panel](../gui-library-summary-panel/spec.md)
- [library-panel](../library-panel/spec.md)
- [library-list-hero](../library-list-hero/spec.md)
- [pill-selector-presentation](../pill-selector-presentation/spec.md)
- [destination-latest-modes](../destination-latest-modes/spec.md)
- [shared-list-components](../shared-list-components/spec.md)
- [30 Shared UI is never bent to fit a consumer](../../../docs/invariants/30-shared-ui-is-never-bent-to-fit-a-consumer.md)
- [37 A row cache key holds the Service's change value](../../../docs/invariants/37-row-cache-key-holds-the-services-change-value.md)

## Requirements

### Requirement: Personalized shelves appear only as podcast Latest

The Audiobookshelf podcast tab SHALL NOT render or navigate personalized shelf data except the `Newest Episodes` shelf, which SHALL be used only by that library's `Latest` pill. Other shelf data SHALL
NOT affect show order, selection, scrolling, hit testing, or pagination.

#### Scenario: Catalog includes personalized shelves

- **WHEN** Audiobookshelf returns personalized shelf data
- **THEN** the podcast tab's state and show pills, episode list and hero SHALL remain unaffected
- **AND** only the `Latest` pill consumes the `Newest Episodes` shelf

### Requirement: The episode hero uses the parent show's cover artwork

The podcast tab's hero SHALL present the selected episode's information: the episode title, the parent
podcast show's name, the duration, and the publish date as hero content lines, with the episode description
as the overview. The hero SHALL NOT present a credits block, an author row, a Workspace, a filter selector
row, or an episode list. The hero SHALL place the parent show's Audiobookshelf cover in the same right-aligned
Square image slot, with the same dimensions, scaling, text wrapping, loading treatment, and images-disabled
behavior as the TV Series image position. The cover SHALL be fetched from the configured Audiobookshelf
Service using the parent show's provider-native library item identity. Missing metadata SHALL collapse
without moving the image or changing the shared hero's structural rules.

#### Scenario: Selected episode has a cover

- **WHEN** images are enabled and the selected episode's parent show has an Audiobookshelf cover
- **THEN** that cover SHALL be fetched and rendered in the TV Series image position within selected detail
- **THEN** the cover SHALL NOT be rendered as a thumbnail on any episode row

#### Scenario: Selected episode cover is loading

- **WHEN** images are enabled and the parent-show cover request is pending
- **THEN** the hero SHALL reserve and paint the same image placeholder area used while a TV Series image is loading

#### Scenario: The parent show has no usable cover

- **WHEN** images are enabled but the parent show has no usable cover
- **THEN** the hero SHALL follow the same missing-Primary-image behavior as the TV Shows hero without breaking its text layout

#### Scenario: Images are disabled

- **WHEN** images are disabled
- **THEN** the episode hero SHALL omit cover fetching and rendering
- **THEN** its text SHALL use the same image-disabled width and row budgeting as the TV Shows hero

#### Scenario: Episode selection changes

- **WHEN** the user moves selection between episode rows
- **THEN** the hero updates to the newly selected episode's facts and its parent show's name and cover

### Requirement: Podcast libraries render a grouped accordion tree browser

An Audiobookshelf podcast library SHALL render through the GUI Library panel as a grouped accordion tree list. Its top-level category bands SHALL be one band per subscribed show holding downloaded episodes, ordered alphabetically by show title, with no Incoming band, no Favourites band, and no spacer. Open bands SHALL list episodes newest-first by publish date with no age-group or letter headings. Selecting an episode SHALL show its Hero; activating it SHALL play it. The library's downloaded episodes inside the active 7, 14, or 30 day window SHALL appear in the Recent tab of its Library summary panel above the tree.

#### Scenario: Podcast library paints its grouped tree

- **WHEN** an Audiobookshelf podcast library paints with subscribed shows available
- **THEN** the list shows one band per non-empty subscribed show
- **AND** no Incoming band, no spacer, no pill row, collection dropdown, sort control, List layout switch, or letter rail renders

#### Scenario: The Recent tab holds the newest downloaded episodes

- **WHEN** an Audiobookshelf podcast library paints its Library summary panel
- **THEN** the Recent tab lists the downloaded episodes inside the active rolling window, newest first by publish date, with its 7 / 14 / 30 day window switch

#### Scenario: Selecting an episode updates the Hero

- **WHEN** the user selects a downloaded episode row in the Recent tab or under a show band
- **THEN** the Hero updates to that episode's title, parent show name, duration, publish date, description, and parent show cover

#### Scenario: Activating an episode plays it

- **WHEN** the user double-clicks or presses Play on a downloaded episode row
- **THEN** the episode is submitted for playback through the Audiobookshelf playback boundary
