# Spec Delta

## ADDED Requirements

### Requirement: Plain folder view rows and Hero expose context menus
In **Folders** view, every folder branch row, track row, and Hero tracklist row SHALL open a context
menu on right-click and keyboard shortcut, offering Play All, Shuffle, and Enqueue for folders and
Play and Enqueue for tracks, followed by eligible item management entries. Selecting a folder with
non-duplicate menu entries SHALL expose them through the Hero More-actions menu.

#### Scenario: Right-clicking a folder branch in Folders view
- **WHEN** a Filesystem destination is in **Folders** view and the user right-clicks a folder branch row
- **THEN** a context menu opens offering Play All, Shuffle, and Enqueue, followed by any eligible item management entries

#### Scenario: Right-clicking a track in Folders view tree or Hero tracklist
- **WHEN** a Filesystem destination is in **Folders** view and the user opens the context menu on a track row in the tree or in the Hero tracklist
- **THEN** a context menu opens offering Play and Enqueue, followed by any eligible item management entries

#### Scenario: Hero More-actions menu for a selected sub-folder in Folders view
- **GIVEN** an eligible sub-folder is selected in **Folders** view
- **WHEN** the user opens the Hero More-actions menu
- **THEN** the menu offers the folder's non-duplicate entries without repeating Play, Shuffle, or Enqueue
