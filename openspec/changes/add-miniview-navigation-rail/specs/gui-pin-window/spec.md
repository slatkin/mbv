# Spec Delta

## ADDED Requirements

### Requirement: A section press browses in place in the Queue view

In the Queue view, a press on a section of the navigation rail other than Queue, or on the header's Home icon, SHALL make it active and show it in the Mini browse. While the Mini browse shows a destination, a press on that destination again or on the rail's Queue section SHALL show the Queue. No header or rail press in the Queue view SHALL open the Full view.

#### Scenario: A rail section browses in place

- **GIVEN** the pinned window shows the Queue view with the Queue showing
- **WHEN** the user presses Music in the navigation rail
- **THEN** Music becomes active and its list shows in the Mini browse
- **AND** the window does not open the Full view

#### Scenario: The Queue section shows the Queue

- **GIVEN** the Mini browse shows Music
- **WHEN** the user presses Queue in the navigation rail
- **THEN** the Queue shows in the Queue view

#### Scenario: A second press shows the Queue

- **GIVEN** the Mini browse shows Shows
- **WHEN** the user presses Shows in the navigation rail again
- **THEN** the Queue shows in the Queue view

#### Scenario: Another destination keeps the Mini browse

- **GIVEN** the Mini browse shows Shows
- **WHEN** the user presses Music in the navigation rail
- **THEN** Music becomes active and its list shows in the Mini browse

#### Scenario: The Playlists section browses in place

- **GIVEN** the pinned window shows the Queue view with the Queue showing
- **WHEN** the user presses Playlists in the navigation rail
- **THEN** the Playlists screen shows in the Queue panel's place and the window keeps its width
- **AND** a second press on Playlists shows the Queue

## MODIFIED Requirements

### Requirement: The Mini browse shows a list in the Queue's place

In the Queue view, the Mini browse SHALL show the active destination's list in the Queue panel's place, at the Queue view's width, beside the navigation rail. It SHALL paint no Library summary panel and no Hero. A row pick SHALL select the row and open nothing. Play, Enqueue, and the row menu SHALL act from the row. A pin SHALL start with the Queue showing.

#### Scenario: A list shows in the Queue's place

- **GIVEN** the pinned window shows the Queue view at 400 px with the Queue showing
- **WHEN** the user presses Shows in the navigation rail
- **THEN** the Shows list shows in the Queue panel's place and the window stays 400 px wide
- **AND** no summary panel paints above the list

#### Scenario: A row pick opens no Hero

- **GIVEN** the Mini browse shows Movies
- **WHEN** the user picks a movie row
- **THEN** the row is selected and no Hero opens

#### Scenario: Enqueue keeps the list

- **GIVEN** the Mini browse shows Music
- **WHEN** the user enqueues an album from its row
- **THEN** the album appends to the queue and the Music list stays

## REMOVED Requirements

### Requirement: The header browses in place in the Queue view

**Reason**: The navigation rail replaces the destination dropdown.

**Migration**: "A section press browses in place in the Queue view" replaces it in this spec.
