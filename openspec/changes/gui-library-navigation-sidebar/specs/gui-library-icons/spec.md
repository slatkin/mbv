# Spec Delta

## ADDED Requirements

### Requirement: The Navigation rail and the Library sidebar show the same icon

The Navigation rail and the Library sidebar SHALL show the same icon for each library destination. In the Library sidebar each destination SHALL show its icon before its name, and the name SHALL stay visible. Pins and rail overflow SHALL NOT apply to the Library sidebar.

#### Scenario: Wide Library sidebar

- **GIVEN** the window is Wide with no Hero open and presents Movies and Music
- **WHEN** the window paints
- **THEN** each entry in the Library sidebar shows its icon before its name, matching the Navigation rail icons

## MODIFIED Requirements

### Requirement: The user can override a library's icon

The user SHALL be able to choose another icon for one library, from the type icons, a fixed set of general icons, and a fixed set of marks of video and audio services and apps, or return it to the automatic icon. A service mark SHALL show in the same colour as the other icons, never in its brand colour. The choice SHALL apply at once in the Navigation rail and the Library sidebar, SHALL be saved by stable Service library identity, and SHALL survive a restart and Reset UI State. A saved choice that the GUI does not know SHALL act as automatic and SHALL stay saved.

#### Scenario: Two libraries of one type

- **GIVEN** two Movies libraries that do not aggregate
- **WHEN** the user gives one of them the trophy icon
- **THEN** that library shows the trophy icon in the Navigation rail and the Library sidebar, and the other shows the movies icon

#### Scenario: Back to automatic

- **GIVEN** a library has an overridden icon
- **WHEN** the user chooses Automatic
- **THEN** the library shows the icon of its type

#### Scenario: A service mark

- **GIVEN** a home videos library that holds YouTube videos
- **WHEN** the user gives it the YouTube mark
- **THEN** the Navigation rail and the Library sidebar show the YouTube mark in the colour of the other icons

## REMOVED Requirements

### Requirement: The rail and the tab bar show the same icon

**Reason**: The horizontal destination tab strip is retired from the top bar and replaced by the right-edge Library sidebar and Navigation rail.
**Migration**: Icon consistency is now governed by "The Navigation rail and the Library sidebar show the same icon".
