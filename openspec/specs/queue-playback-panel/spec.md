# queue-playback-panel Specification

## Purpose

Defines what the Queue playback panel says about the playing item, its Stop control, its progress
bounds, the name of the shown queue's Player owner, and the artwork key of its card. The panel's
arrangement and pointer behaviour are in `gui-client`.

## Related

- [Queue playback panel](../../../CONTEXT.md#queue-playback-panel)
- [Playback target](../../../CONTEXT.md#playback-target)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Session](../../../CONTEXT.md#session)
- [Panel](../../../CONTEXT.md#panel)
- [gui-client](../gui-client/spec.md)
- [emby-remote-play](../emby-remote-play/spec.md)

## Requirements

### Requirement: The GUI transport row has a Stop control

The GUI Client's expanded playback panel SHALL paint a Stop control in the transport row,
immediately after the play/pause control. The control SHALL have the size of the seek controls and
the colour role of a destructive action (red). A press SHALL stop playback on the shown queue's
output, ending its session on a remote server, and SHALL NOT merely pause.

#### Scenario: Stop ends playback

- **GIVEN** the shown queue is playing or paused
- **WHEN** the user presses the Stop control
- **THEN** playback on the shown queue's output stops and its session ends
- **AND** the panel then paints no playback block, as it does for every stopped player

#### Scenario: Stop differs from pause

- **GIVEN** the shown queue plays on a remote output
- **WHEN** the user presses play/pause
- **THEN** the session stays alive on the remote server
- **AND** a press on Stop is the way to end it

#### Scenario: Stop sits beside play/pause at seek-control size

- **WHEN** the expanded panel paints its transport row
- **THEN** the Stop control is the next control after play/pause
- **AND** its size equals the size of the seek controls, not the play/pause control's size

#### Scenario: Stop with nothing playing does not act

- **GIVEN** no playback is active on the shown queue
- **WHEN** the user presses the Stop control
- **THEN** no playback intent is emitted
- **AND** the control paints as unavailable

### Requirement: The playback panel title row names the media type

The now-playing title of the Queue playback panel SHALL name what is playing, not just the item's own
title. "The title row" in the scenarios below means that title. The title SHALL be composed of up to two parts: the item's **title part**, and the
**context part** naming the container the item came from, when the item has one.

| Media | Title part | Context part |
|---|---|---|
| Emby movie | item name | — |
| Emby episode | episode name | series name |
| Emby audio track | track name | artist |
| Emby home video | item name | — |
| Audiobookshelf podcast episode | episode title | show (podcast) title |
| Audiobookshelf book | book title | — |
| Feed entry | entry title | feed subscription name |

The row SHALL paint the context part first, then the title part: an episode renders as the series
name followed by the episode name, an audio track as the artist followed by the track name, a feed
entry as the subscription name followed by the entry title.

The context part SHALL be omitted — leaving a single-part title — when the media type has no
container, and when the container name is absent from the item or cannot be resolved. In
particular an Audiobookshelf podcast episode queued outside its show, and a feed entry whose
subscription no longer resolves, SHALL render the title part alone.

While the panel is showing a connected remote Session or cast target whose now-playing item the
viewed queue does not hold, the row SHALL continue to render that target's own title.

#### Scenario: Emby episode shows series and episode

- **WHEN** the panel renders while an Emby episode is playing
- **THEN** the title row SHALL show the series name first and the episode name after it
- **AND** neither part SHALL be dropped

#### Scenario: Emby movie shows the name alone

- **WHEN** the panel renders while an Emby movie is playing
- **THEN** the title row SHALL show the movie name and no context part

#### Scenario: Emby audio track shows artist and track

- **WHEN** the panel renders while an Emby audio track is playing
- **THEN** the title row SHALL show the artist and the track name

#### Scenario: Emby home video shows the name alone

- **WHEN** the panel renders while an Emby home video is playing
- **THEN** the title row SHALL show the item name and no context part

#### Scenario: Audiobookshelf podcast episode shows the podcast

- **WHEN** the panel renders while an Audiobookshelf podcast episode is playing and its show
  title is known
- **THEN** the title row SHALL show the episode title and the podcast title

#### Scenario: Audiobookshelf podcast episode without a known show

- **WHEN** the panel renders while an Audiobookshelf podcast episode is playing and no show title
  is carried
- **THEN** the title row SHALL show the episode title alone

#### Scenario: Audiobookshelf book shows the book title alone

- **WHEN** the panel renders while an Audiobookshelf book is playing
- **THEN** the title row SHALL show the book title and no context part

#### Scenario: Feed entry shows the subscription

- **WHEN** the panel renders while a feed entry is playing and its subscription resolves
- **THEN** the title row SHALL show the entry title and the subscription's display name

#### Scenario: Feed entry whose subscription no longer resolves

- **WHEN** the panel renders while a feed entry is playing and no subscription matches the entry
- **THEN** the title row SHALL show the entry title alone

### Requirement: Seekbar progress stays bounded and current

A non-positive runtime SHALL show an empty bar. With a positive runtime, a non-positive position SHALL show an empty bar and a position at or beyond runtime SHALL show a full bar. The bar SHALL recompute from the current projected position and current width on each paint, without extrapolating playback. A repaint with an unchanged paused position, runtime, and width SHALL leave the bar unchanged.

#### Scenario: Invalid or out-of-range progress stays bounded

- **WHEN** the Queue seekbar paints a non-positive runtime, or a non-positive position with
a positive runtime
- **THEN** its bar SHALL show empty
- **WHEN** its position is at or beyond a positive runtime
- **THEN** its bar SHALL show full

#### Scenario: Backward seeking and resizing use the current playback snapshot

- **WHEN** the active Queue seekbar repaints after a backward seek or a width change
- **THEN** its fill SHALL reflect the current projected position and current bar width

#### Scenario: Paused playback does not change the bar

- **WHEN** the Queue seekbar repaints with the same paused position, runtime, and width
- **THEN** its fill SHALL remain unchanged

### Requirement: The queue panel names the Player owner whose queue it shows

Whenever the queue column is visible, the queue panel SHALL name the Player owner whose queue it shows: the local Owner when no peer is connected, or the connected peer by its device name. The name SHALL change in the same frame in which the shown queue changes. The name SHALL NOT be an interaction target.

#### Scenario: No peer connected

- **WHEN** the queue column is visible and the Client is not connected to a peer
- **THEN** the queue panel SHALL name the local Owner

#### Scenario: Connected to a peer

- **WHEN** the Client connects to a peer or a Hand off to it succeeds
- **THEN** the queue panel SHALL name that peer in the frame that first shows its queue

#### Scenario: Emby Session or Cast output

- **WHEN** an Emby Session or a cast receiver is the playback output and no peer is connected
- **THEN** the queue panel SHALL name the local Owner

### Requirement: The queue card key and fetch chain are item-type specific

The Queue card's artwork key and fetch chain SHALL depend on the item type. A Movie SHALL use the
landscape key `{id}:QB` and fetch `Backdrop` then `Primary`, without `Logo`. An Episode SHALL
keep the portrait key `{id}:P` and fetch `Primary`, `Thumb`, `Backdrop`, `Logo`, so its card shows
the episode's own still and never the series' art. A Subsonic track SHALL use the album cover the
track names, read under the Subsonic cover key `subsonic:{library_id}:{cover_id}:{size}` at the
Hero size, so the card and the album's Hero art share one cache entry; a track whose album names
no cover SHALL paint the placeholder. A watched Session's now-playing item held
without an item record SHALL choose key and chain by its item type with the same split. MPRIS art
SHALL fall back to the landscape key when the portrait key is not cached.

#### Scenario: Movie card uses the landscape key

- **WHEN** a Movie is the card's item
- **THEN** its artwork is cached and read under `{id}:QB`
- **AND** its fetch chain does not request `Logo`

#### Scenario: Episode card keeps its own still

- **WHEN** an Episode is the card's item
- **THEN** its artwork is cached under `{id}:P` and fetched `Primary` first

#### Scenario: Subsonic track card shares its album's Hero cover

- **WHEN** a Subsonic track whose album names cover art is the card's item
- **THEN** its artwork is read under `subsonic:{library_id}:{cover_id}:600`
- **AND** that entry is the one the album's Hero art fetched

#### Scenario: MPRIS finds a Movie's art

- **WHEN** a Movie plays and only `{id}:QB` is cached
- **THEN** MPRIS publishes that image as the track art
