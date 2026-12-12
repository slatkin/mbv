# gui-single-window Specification

## Purpose

Keeps one GUI window per user, with or without Stay-alive, and makes a new
launch bring that window forward instead of opening a second one.

## Requirements

### Requirement: At most one GUI window is attached to the Owner

The local Owner SHALL keep at most one GUI window attached, with Stay-alive on or off. When a GUI window is attached and a second GUI window greets the Owner, the Owner SHALL refuse the second one, SHALL bring the attached window forward, and the second window SHALL close with no error.

#### Scenario: Two launches race

- **GIVEN** a GUI window attached to the Owner
- **WHEN** a second GUI window greets the Owner
- **THEN** the Owner refuses it, the attached window comes forward, and the second window closes with no error shown

#### Scenario: Stay-alive is off

- **GIVEN** Stay-alive is off and a GUI window is attached
- **WHEN** the user launches `mbv` again
- **THEN** no second window opens

### Requirement: A new launch brings the window forward

Before it opens a window, a launch of `mbv` SHALL ask the running local Owner whether a GUI window is attached. When one is, the Owner SHALL bring it forward and the launch SHALL exit with success and open no window. When none is attached, or no Owner runs, the launch SHALL open its window as before.

#### Scenario: A window is open

- **GIVEN** a GUI window attached to the Owner
- **WHEN** the user launches `mbv` from a launcher
- **THEN** the open window comes forward and no second window opens or flashes

#### Scenario: No window is open

- **GIVEN** the Owner runs with Stay-alive and no GUI window is attached
- **WHEN** the user launches `mbv`
- **THEN** a GUI window opens and attaches

#### Scenario: No Owner runs

- **WHEN** the user launches `mbv` and no Owner process runs
- **THEN** the launch starts the Owner and opens a GUI window, as before

### Requirement: An unpinned window comes forward in place

An unpinned window SHALL come forward in place, on its current surface, with the activation token of the launch that asked for it. With no token, the window SHALL ask the compositor for attention instead. The window SHALL keep its state, its size, and any playback.

#### Scenario: The launch carries a token

- **GIVEN** an unpinned GUI window
- **WHEN** a new launch with an activation token asks for the window
- **THEN** the window is activated with that token and is not re-created

#### Scenario: The launch carries no token

- **GIVEN** an unpinned GUI window
- **WHEN** a new launch with no activation token asks for the window
- **THEN** the window asks the compositor for attention

#### Scenario: A video plays in the stage

- **GIVEN** a video plays on the window video route
- **WHEN** a new launch brings the window forward
- **THEN** the video keeps playing with no restart

### Requirement: A pinned window shows its panel

When the window to bring forward is pinned, a hidden panel SHALL show, and a shown panel SHALL stay as it is. The window SHALL stay pinned.

#### Scenario: The panel is hidden

- **GIVEN** a pinned GUI window with its panel hidden
- **WHEN** a new launch asks for the window
- **THEN** the panel shows and the window stays pinned

#### Scenario: The panel is shown

- **GIVEN** a pinned GUI window with its panel shown
- **WHEN** a new launch asks for the window
- **THEN** the panel stays shown and pinned

### Requirement: A pinned launch pins the open window

A launch of `mbv --pin` while a GUI window is attached SHALL pin that window, when it is not pinned, and SHALL bring it forward. It SHALL open no second window.

#### Scenario: The open window is unpinned

- **GIVEN** an unpinned GUI window
- **WHEN** the user launches `mbv --pin`
- **THEN** the open window pins and shows, and no second window opens
