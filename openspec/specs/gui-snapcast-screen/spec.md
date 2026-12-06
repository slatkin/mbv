# gui-snapcast-screen Specification

## Purpose

The Snapcast screen: the GUI Client surface that lists the Snapserver's groups,
Snapclients, and streams and carries their controls. The screen opens and closes
on a right-click of the top bar's Snapcast icon and takes the Library panel's
slot, with the Queue still visible (`gui-settings-screen`).

## Related

- [Service setup](../../../CONTEXT.md#service-setup)
- [Service state](../../../CONTEXT.md#service-state)
- [Snapcast Service](../../../CONTEXT.md#snapcast-service)
- [Snapcast screen](../../../CONTEXT.md#snapcast-screen)
- [Snapcast group](../../../CONTEXT.md#snapcast-group)
- [Snapclient](../../../CONTEXT.md#snapclient)
- [Snapcast stream](../../../CONTEXT.md#snapcast-stream)
- [Play here](../../../CONTEXT.md#play-here)
- [mbv Snapclient](../../../CONTEXT.md#mbv-snapclient)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Multi-selection](../../../CONTEXT.md#multi-selection)
- [Mark](../../../CONTEXT.md#mark)
- [GUI Library panel](../../../CONTEXT.md#gui-library-panel)
- [Keyboard Router](../../../CONTEXT.md#keyboard-router)
- [gui-settings-screen](../gui-settings-screen/spec.md)
- [gui-toasts](../gui-toasts/spec.md)
- [snapcast-service](../snapcast-service/spec.md)
- [snapcast-snapclient](../snapcast-snapclient/spec.md)

## Requirements

### Requirement: The screen lists each group with its Snapclients

The screen lists the groups and their Snapclients in the order the held state
reports them: a group's head row over the Snapclient rows of its members. A
Snapclient that belongs to a group of one paints its row alone with that group's
stream choice on it: the screen invents no group head for it.

#### Scenario: A group of two Snapclients

- **GIVEN** the held state reports one group with two Snapclients
- **WHEN** the screen paints the list
- **THEN** the group's head row SHALL sit over the two Snapclient rows

#### Scenario: A lone Snapclient

- **GIVEN** the held state reports a group of one Snapclient
- **WHEN** the screen paints the list
- **THEN** the Snapclient's row SHALL carry the group's stream choice
- **THEN** no group head row SHALL paint for it

### Requirement: The screen marks this machine's Snapclient

The screen marks the Snapclient this machine runs under *Play here*: the row
carries its identity mark beside its name. While *Play here* is on and the
server lists that Snapclient as not connected, the screen says so with its
identity.

#### Scenario: The mbv Snapclient is listed

- **GIVEN** *Play here* is on and the server lists `mbv-<hostname>`
- **WHEN** the screen paints the list
- **THEN** that Snapclient's row SHALL carry the identity mark

#### Scenario: The mbv Snapclient is not connected

- **GIVEN** *Play here* is on and the server lists `mbv-<hostname>` as not
  connected
- **WHEN** the screen paints the list
- **THEN** the screen SHALL report that this machine's Snapclient is not
  connected, naming it

### Requirement: The screen lists each stream with its metadata

A stream row shows the stream's name and status and, from its metadata, the
title, the artist, the album, and the art. mbv reads no other property.

#### Scenario: A stream with metadata

- **GIVEN** a stream reports metadata with a title, an artist, and an album
- **WHEN** the screen paints the stream row
- **THEN** the row SHALL show the name, the status, and the metadata

### Requirement: A controllable stream shows its play controls

A stream whose properties allow control shows the play controls those
properties allow: play, pause, next, and previous. Each control sends its
playback command to that stream.

#### Scenario: A stream that allows pause and skip

- **GIVEN** a stream's properties allow pause, next, and previous
- **WHEN** the screen paints the stream row
- **THEN** the row SHALL show those three controls and no others

### Requirement: A stream allows no control

A stream whose properties allow no control shows no play control, and no press
on it sends a playback command.

#### Scenario: An uncontrollable stream

- **GIVEN** a stream's properties allow no control
- **WHEN** the screen paints the stream row
- **THEN** the row SHALL show no play control

### Requirement: A stream has no metadata

A stream that reports no metadata shows its name and status only. The screen
invents no title, artist, album, or art for it.

#### Scenario: A stream without metadata

- **GIVEN** a stream reports no metadata
- **WHEN** the screen paints the stream row
- **THEN** the row SHALL show the name and the status only

### Requirement: The screen shows the Service state when it is not Ready

While the Snapcast Service is not Ready the screen shows the Service state and
no list. A Not configured screen offers the setup action. A screen in any other
not-Ready state offers no action: an Unavailable screen shows the state and the
host it tries.

#### Scenario: Snapcast is Not configured

- **GIVEN** the Snapcast Service is Not configured
- **WHEN** the screen shows
- **THEN** the screen SHALL offer the setup action

#### Scenario: The Snapserver is Unavailable

- **GIVEN** the Snapcast Service is Unavailable
- **WHEN** the screen shows
- **THEN** the screen SHALL show the state and the host it tries
- **THEN** the screen SHALL offer no setup action

### Requirement: The Ready screen carries the Play here toggle

The Ready screen carries the *Play here* toggle, checked from the saved
preference. A screen that is not Ready carries none. The toggle flips the
*Play here* preference, as the top bar's Snapcast icon does on a left-click.

#### Scenario: The toggle flips play here

- **GIVEN** the Snapcast Service is Ready and *Play here* is on
- **WHEN** the user presses the toggle
- **THEN** the *Play here* preference SHALL flip

### Requirement: A group's mute and stream are changed in place

A group row carries its mute control and its stream choice. The mute control
flips the group's mute, and a muted group's control offers to unmute. The
stream choice lists the streams and shows each stream's status and the mark of
the stream the group plays; picking a stream sends the change to that group. The
choice closes without a change on the cancel key.

#### Scenario: Picking a stream

- **GIVEN** the stream choice is open over a group
- **WHEN** the user picks a stream
- **THEN** the group SHALL be sent that stream
- **THEN** the choice SHALL close

#### Scenario: The stream choice shows each stream's status

- **GIVEN** the held state reports streams with statuses
- **WHEN** the stream choice opens
- **THEN** each entry SHALL show that stream's status and the mark of the
  stream the group plays

### Requirement: A Snapclient's volume and mute are changed in place

A Snapclient row carries its volume slider and its mute control, and a group's
head carries the group volume slider over its members. A muted Snapclient's
control offers to unmute. The sliders run through the coalescing rules
(`snapcast-service`), so a drag sends its last value.

#### Scenario: A mute toggle

- **GIVEN** a Snapclient plays unmuted
- **WHEN** the user presses its mute control
- **THEN** the Snapclient SHALL be sent the mute change

### Requirement: Latency is set with a slider while audio plays

A connected Snapclient's row menu carries the latency slider over a bounded
range. A latency the Snapserver never reported shows as not reported, never as
an invented value. A typed value past the range's end shows the slider at its
end. The change runs through the coalescing rules (`snapcast-service`), so a
drag never interrupts the audio with a backlog.

#### Scenario: The latency slider

- **GIVEN** a connected Snapclient reports a latency
- **WHEN** the user drags its latency slider
- **THEN** the Snapclient SHALL receive the drag's last value

### Requirement: Snapclients move between groups

A drag drop of a Snapclient row onto a group — a group row, or a Snapclient row
under its group — moves it into that group. A marked dragged row takes every
marked Snapclient with it. The connected Snapclient's row menu carries one move
entry per other group and one for a group of its own, and a move from a marked
row's menu takes every marked Snapclient. A drop that changes nothing sends
nothing.

#### Scenario: A drag onto a group

- **GIVEN** a connected Snapclient sits in one group
- **WHEN** the user drags its row onto another group's row
- **THEN** the Snapclient SHALL be moved into that group

#### Scenario: A marked drag

- **GIVEN** two Snapclient rows are marked
- **WHEN** the user drags one marked row onto a group
- **THEN** both marked Snapclients SHALL move into that group

### Requirement: Groups and Snapclients are renamed in place

A double-click on a group row or a Snapclient row opens its rename draft with
the row's name; a row that keeps no name of its own opens none. The rename key
opens the same draft. The draft replaces the row's name while it is open. Enter
sends the name the draft holds and closes the draft; Esc cancels the rename and
sends nothing.

#### Scenario: The rename commit

- **GIVEN** a rename draft is open on a group row
- **WHEN** the user presses Enter
- **THEN** the name the draft holds SHALL be sent for that group
- **THEN** the draft SHALL close

#### Scenario: The rename cancel

- **GIVEN** a rename draft is open on a Snapclient row
- **WHEN** the user presses Esc
- **THEN** nothing SHALL be sent and the draft SHALL close

### Requirement: A connected Snapclient offers no Delete

The Snapclient's row menu carries no Delete action. mbv never removes a
Snapclient from the Snapserver.

#### Scenario: The Snapclient row menu

- **GIVEN** a connected Snapclient's row menu is open
- **WHEN** the menu paints its entries
- **THEN** no entry SHALL delete the Snapclient

### Requirement: Every screen action is reachable from the keyboard

The screen's keys are window-local and not rebindable. Up and Down move the
picked row; `m` flips the picked row's mute; `s` opens the picked group's stream
choice — or the stream choice of a lone Snapclient's group; `p` flips the
*Play here* preference; `F2` starts the rename; the mark key marks or unmarks a
picked Snapclient; Enter opens the picked row's menu; Esc closes the open
stream choice, row menu, or rename. Volume and latency take no key of their own:
the focus order reaches their sliders as native range controls. An open card
owns the keyboard until it closes. A key the screen does not answer passes to
the next router.

Every key sends the same command the painted control sends, and every row is
addressed by its stable key, never by a position.

#### Scenario: The mute key

- **GIVEN** a Snapclient row is picked
- **WHEN** the user presses `m`
- **THEN** the same mute change SHALL be sent as the row's mute control sends

#### Scenario: The stream choice keys

- **GIVEN** the stream choice is open over a group
- **WHEN** the user presses Down and then Enter
- **THEN** the choice's cursor SHALL move one stream and the Enter SHALL pick
  the stream it rests on

### Requirement: The keyboard runs the setup action

While Snapcast is Not configured the screen's only action is the setup route,
and Enter runs it. No other not-Ready state answers a key with an action.

#### Scenario: Enter on a Not configured screen

- **GIVEN** the Snapcast Service is Not configured
- **WHEN** the user presses Enter
- **THEN** the setup route SHALL open

### Requirement: A change made elsewhere shows a toast

A group moving to another stream and a Snapclient moving to another group flash
a toast that names the change with the names the held state reports; a name the
held state no longer lists falls back to the id the change reported. Every such
change was made in another session: the Snapserver answers mbv's own changes
with a response, so mbv's own actions never flash this toast.

#### Scenario: A group moves to another stream elsewhere

- **GIVEN** the held state names the group and its streams
- **WHEN** a stream-change notification arrives for that group
- **THEN** a toast SHALL name the group and the stream it now plays
