# Proposal

## Why

In the miniview (the Mini arrangement: a narrow window, or the pinned Queue view) the destination tabs collapse to a dropdown. The user must open it to see or reach a library. The libraries also have no icons, so neither the miniview nor the full tab bar shows at a glance what a library holds.

Source: the owner's specification "mbv miniview navigation rail", 22 December 2026.

## What Changes

- **A navigation rail replaces the dropdown.** A vertical icon rail stands at the left of the miniview. It lists the same sections as the dropdown did: Queue, each destination tab, and Playlists. The toolbar shows the name of the shown section as text.
- **Pins.** A right-click on a section pins or unpins it. Pinned sections stay at the top, in the order the user pinned them. Pins survive a restart.
- **Overflow inside the rail.** When the sections do not all fit, the last slot is an overflow button. A press swaps the unpinned sections for the next set. Nothing opens outside the rail.
- **One icon per library type.** One shared mapping gives each destination an icon from its type, never from its name. The rail and the full tab bar both use it.
- **Icons in the full tab bar.** Each tab shows its icon before its name. The Playlists control takes the Playlists icon of the same set.
- **The user can change a library's icon.** A new card in Settings > Library lists the libraries. The choices are the type icons, 12 general icons, and 30 marks of video and audio services and apps (YouTube, Twitch, Spotify, Emby, Audacity, and others).

### Owner decisions (22 December 2026)

1. **A library opens where it opens today:** in the Mini browse, in the Queue panel's place. This narrows fixed requirement 2 of the source: the rail opens no overflow panel, menu, or list over the queue, but a library pick keeps the Mini browse. Thus Queue has a place in the rail (it is the way back), and the toolbar title names Queue or the open library.
2. **Libraries that share a type:** the user can override the icon, in Settings > Library, from the type set plus extras. The extras include service marks from Simple Icons, with Audiobookshelf, Emby, and Audacity. No Subsonic mark is offered.
3. **The window's pin icon stays.**

### Not in this change

- No drag to reorder pins. No change to the player or the queue contents.
- No rail in the Full view, the Narrow and Wide arrangements, the Settings screen, or the collapsed 72 px rail.

## Capabilities

### New Capabilities

- `gui-navigation-rail`: the miniview's section rail: its sections, pins, overflow, selection, names, and saved state.
- `gui-library-icons`: the icon of each library type and app section, where it shows, and the user's override.

### Modified Capabilities

- `gui-client`: the top bar shows no dropdown in Mini; it shows the section title, and the rail lists the sections.
- `gui-pin-window`: the Queue view's browse rules name the rail in place of the dropdown.
- `gui-settings-screen`: the Library section gets the library icons card.

## Impact

- `crates/mbv-config`: rail pins in the GUI launch file; icon overrides in `config.toml`.
- `crates/mbv-client-core`: one method that sets and saves an icon override.
- `crates/mbv-gui`: the tab projection, the Library frame and commands, the top bar, the tab control, a new rail component, the panel and Library mounts, the icon set, the Settings Library section, and the stylesheet.
- Docs: `CONTEXT.md`, `docs/architecture/gui-client.md`.
- No new dependency. No ctrl protocol or Owner change.
