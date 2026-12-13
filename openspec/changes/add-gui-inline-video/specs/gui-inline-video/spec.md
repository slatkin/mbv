# Spec Delta

## Purpose

Lets the GUI window play a local video Playback run in its own stage, as a
compact full-quality picture, while the Owner keeps the queue and the playback
lifecycle.

## ADDED Requirements

### Requirement: A setting turns the window video route on

The Mpv section of the Settings screen SHALL carry a "Video in window" toggle. It SHALL be off by default and SHALL persist across launches. While it is off, every video run SHALL play in an `mpv` child process, as before this change.

#### Scenario: Default configuration

- **GIVEN** a configuration with no value for the setting
- **WHEN** the user opens the Mpv section of the Settings screen
- **THEN** the "Video in window" toggle shows off

#### Scenario: The user turns the setting on

- **WHEN** the user turns the "Video in window" toggle on
- **THEN** the choice persists across launches

#### Scenario: The setting is off

- **GIVEN** the setting is off
- **WHEN** a video item starts to play on local playback
- **THEN** it plays in an `mpv` child process in its own window

### Requirement: A GUI window offers the route while the setting is on

A GUI window attached to the local Owner SHALL offer the window video route while the setting is on and SHALL withdraw it when the setting turns off or the window closes. Packaged `mbvd` SHALL NOT accept the route.

#### Scenario: The setting turns on while the window is open

- **GIVEN** a GUI window attached to the local Owner
- **WHEN** the setting turns on
- **THEN** the window offers the route and the Owner holds it

#### Scenario: The setting turns off

- **GIVEN** the Owner holds the route of a window
- **WHEN** the setting turns off
- **THEN** the window withdraws the route and the next video run plays in an `mpv` child process

#### Scenario: The window is attached to packaged mbvd

- **WHEN** a GUI window is attached to packaged `mbvd`
- **THEN** it offers no route and every video plays on the daemon as before

### Requirement: Only a local video run takes the route

While the Owner holds a route and its playback output is local playback, the Owner SHALL start each Playback run whose active slot is a video item on the route. An audio item SHALL start in an `mpv` child process. The active Playback output SHALL stay local playback, and every Client SHALL see local playback.

#### Scenario: A video slot starts

- **GIVEN** the Owner holds a route and its output is local playback
- **WHEN** a run starts for a video item
- **THEN** the run plays in the route's window and no `mpv` child process starts

#### Scenario: An audio slot starts

- **GIVEN** the Owner holds a route
- **WHEN** a run starts for an audio item
- **THEN** the run plays in an `mpv` child process

#### Scenario: A Cast receiver is the output

- **GIVEN** the Owner holds a route and a Cast receiver is its output
- **WHEN** the active slot is a video item
- **THEN** the receiver plays it and the route stays unused

#### Scenario: The route arrives during a video run

- **GIVEN** a video run plays in an `mpv` child process
- **WHEN** a window offers the route
- **THEN** that run continues in its child, and the next video run takes the route

#### Scenario: A pre-warmed child is waiting

- **GIVEN** the audio pipe is configured, so a pre-warmed headless `mpv` child exists, and the Owner holds a route
- **WHEN** a run starts for a video item
- **THEN** the run plays on the route and the pre-warmed child is dropped, not consumed

### Requirement: A run on the route behaves as a run in a child

A run on the route SHALL keep every behavior of a local Playback run: commands from any Client, position, progress reports, resume, track choice, completion, and advance on a natural end. Each run SHALL get a new mpv core in the window, made with the options a child would get, and that core SHALL end with its run.

#### Scenario: A natural end on the route

- **GIVEN** a video run plays on the route
- **WHEN** the item plays to its natural end
- **THEN** the Owner records completion and starts the next slot, on the route when it is a video item

#### Scenario: A command from another Client

- **GIVEN** a video run plays on the route
- **WHEN** another Client pauses, seeks, or changes the audio or subtitle track
- **THEN** the video in the window follows the command

#### Scenario: The run ends

- **WHEN** a run on the route ends for any reason
- **THEN** its mpv core in the window ends, and the next run on the route gets a new core

### Requirement: The window going away ends the run as a stop

When the route's window goes away during a run (a quit, a crash, or a lost ctrl link), the Owner SHALL end the run as a stop: it SHALL keep the active slot and the last known position, SHALL NOT record completion or advance, and SHALL NOT report an error. The Owner SHALL release the route.

#### Scenario: The user quits the window during a video

- **GIVEN** a video run plays on the route at a position
- **WHEN** the window quits
- **THEN** the playback stops with the slot active and the position kept, and no error shows on any Client

#### Scenario: Play after the window comes back

- **GIVEN** a run on the route ended because its window went away
- **WHEN** a window offers the route again and the user presses play
- **THEN** the slot plays on the route from the kept position

### Requirement: The video shows in the stage

While a run on the route plays or pauses, the stage of the expanded Queue playback panel SHALL show the video in place of the artwork, at the video's aspect ratio. The compact strip and the collapsed rail SHALL show the still image.

#### Scenario: The expanded panel during a video run

- **GIVEN** a video run on the route
- **WHEN** the expanded Queue playback panel shows
- **THEN** its stage shows the live video at the video's aspect ratio

#### Scenario: The compact strip during a video run

- **GIVEN** a video run on the route
- **WHEN** the panel shows the compact strip or the collapsed rail
- **THEN** it shows the still image and the sound continues

### Requirement: The video is real playback, not a projection

mpv SHALL present the video of a run on the route to the compositor on a surface of its own, paced by mpv to the display, as in mpv's own window. The window SHALL NOT draw a video frame into its own picture and SHALL NOT redraw because of a video frame. The video SHALL keep the place and the size of the stage box when the box moves or changes size.

#### Scenario: A video plays in the stage

- **GIVEN** a video run on the route and the stage shows it
- **WHEN** the video plays and nothing else in the window changes
- **THEN** the window does not redraw, and the video plays at its own frame rate

#### Scenario: The stage changes size

- **GIVEN** a video run on the route, paused or playing
- **WHEN** the user resizes the panel and the stage box changes size
- **THEN** the video fills the stage box at each size, and does not stay at the old place or size

### Requirement: The video plays on while the stage is not shown

When the stage is not shown during a run on the route, the run SHALL continue with its sound. When the stage shows again, it SHALL show the video at the live position, with no restart and no seek.

#### Scenario: The Library takes the narrow window

- **GIVEN** a video run on the route and a window too narrow for two columns
- **WHEN** the user opens a Library and the Queue column leaves the window
- **THEN** the video keeps playing with its sound

#### Scenario: The Queue column comes back

- **GIVEN** a video run kept playing while the stage was not shown
- **WHEN** the stage shows again
- **THEN** it shows the video at the live position and the run does not restart

#### Scenario: The window is pinned or unpinned

- **GIVEN** a video run on the route
- **WHEN** the user pins or unpins the window
- **THEN** the run continues and the stage shows the video when the panel shows it

### Requirement: The stage overlay is an on-hover display for video

While the stage shows video, the whole stage overlay (the controls, the scrim, the track chips, and the badge) SHALL hide while the item plays and the pointer is not over the stage, and SHALL show while the pointer is over the stage or the playback is paused. The auto-hide choice SHALL NOT change this.

#### Scenario: The pointer is away during playback

- **GIVEN** the stage shows video and auto-hide is off
- **WHEN** the item plays and the pointer is not over the stage
- **THEN** the controls, the scrim, the track chips, and the badge are hidden

#### Scenario: The pointer comes over the stage

- **GIVEN** the stage shows video
- **WHEN** the pointer moves over the stage
- **THEN** the whole overlay shows

#### Scenario: The video is paused

- **GIVEN** the stage shows video
- **WHEN** the playback is paused
- **THEN** the whole overlay shows

### Requirement: The mpv prompts work in the stage

During a run on the route, the skip-intro and next-up prompts SHALL show in the stage's video and SHALL take a pointer press as they do in the `mpv` window. mpv's own on-screen controller SHALL NOT show. A key press SHALL go to the window's Keyboard Router and never to mpv.

#### Scenario: The skip-intro prompt

- **GIVEN** a video run on the route with a known intro
- **WHEN** the intro plays and the user presses the prompt in the stage
- **THEN** the playback skips the intro

#### Scenario: The next-up prompt

- **GIVEN** a video run on the route near its end with a next slot
- **WHEN** the user presses the next-up prompt in the stage
- **THEN** the next slot starts

#### Scenario: No mpv controller

- **WHEN** the pointer moves over the stage during a video run on the route
- **THEN** the stage shows the GUI's own overlay and no mpv controller

#### Scenario: A key press during a video run

- **WHEN** the user presses a key while the pointer is over the stage
- **THEN** the Keyboard Router handles the key and mpv gets no key
