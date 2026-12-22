# Design

## Context

See proposal.md for the motivation and the owner decisions. This section holds the findings from the code, read on 22 December 2026 at `1850f30a4`. Paths are under `crates/mbv-gui/src/` unless they start with `crates/`.

"Miniview" is the source's word. In mbv it is two states that share one top bar: `GuiArrangement::Mini` (`window/arrangement.rs`, a Library column below 480 px) and the pinned Queue view (`PinState::queue_view`, `window/pin/state.rs`).

### Answers to "To verify in the codebase"

| Item | Answer |
|---|---|
| Right-click | Works. `IconButton` has `onsecondary` (`window/components/control/icon_button.rs`, `secondary_press`), and the top bar's Snapcast icon uses it (`library_top_bar.rs`, `snapcast_toggle_icon`). No other pin gesture is necessary. |
| Tooltips | Blitz paints no `title` tooltip. mbv has its own: `data-tooltip` (`window/tooltip.rs`), which `IconButton` sets from its `tooltip` prop. |
| Height and resize | `onresize` with `get_border_box_size`, deduped at 0.5 px (`window/layout.rs`, `width_resize`, `length_moved`; `queue_panel.rs`, `capacity_resize` measures a height). |
| What the dropdown lists | Queue, the destination tabs in catalog order, Playlists (`library_top_bar.rs`, `destination_rows`). Catalog order is Emby, Audiobookshelf, Subsonic, Feeds (`gui_core/gui_library/launch/destinations.rs`, `presented_destinations`). |
| What a pick does | Queue: `HeaderPress::Queue`. A tab: `open_destination`. Playlists: `open_playlists`. The root then runs `destination_pressed` (`window/app/views.rs`): the library shows in the Queue's place, and a second press on the shown destination shows the Queue. |
| Where settings are stored | Settings: `config.toml` (`crates/mbv-config`). GUI presentation state: `gui_launch_state.json` (`crates/mbv-config/src/gui_launch_state.rs`), saved after each input that changes it (`core_thread/launch_restore.rs`, `save_launch_location_if_changed`). |
| Stable library ID | `TabIdentity::ServiceLibrary { kind, library_id }`, from `destination_identity`. Sorts, layouts, and view modes use it now. An aggregate has the identity of its first member. |
| Minimum height | A normal window is at least 400 x 200 px (`window/launch/attributes.rs`); a pinned window has no minimum. The artwork takes the full column width and its own aspect (`queue_playback_panel/art_stage.rs`), so a square cover at 800 px leaves about 100 px for the queue on a 1080 px output (an estimate from the style values, not a measurement). Fewer than three 46 px slots is thus a normal case. See D4. |
| CollectionType values | mbv keeps the server's text unchanged (`crates/mbv-emby/src/client_library.rs`, `get_views_classified`; `crates/mbv-emby/src/types_parsing.rs`). `boxsets` libraries are hidden there, and `playlists` libraries in `crates/mbv-client-core/src/app/dispatch/library/load.rs`, so those two types never show as a library today. |
| Owner's YouTube | `homevideos`. It is in `feed_view_libraries`, which acts only on that type (`crates/mbv-client-core/src/app/dispatch/library/cursor.rs:467`), and the saved launch file holds a feed-view entry for one Emby library. |
| Owner's Podcasts | **Not confirmed.** The saved launch file names two Audiobookshelf libraries but not their kinds, so Podcasts is probably an Audiobookshelf podcast library and has no CollectionType. The server was not queried. |
| Owner's Feeds | An app section, not a library (`GuiDestinationKind::Feeds`). |
| How icons are drawn | Inline SVG components: Lucide 1.70.0 (`window/icons.rs`) and brand marks (`window/service_mark.rs`, `window/brand_icons.rs`). Blitz serialises each `svg` and usvg paints it. `var()` in a `fill` or `stroke` does not work; `currentColor` does. The source's own paths were not test-rendered, because D1 does not use them. |
| Overlap with the tree-node change | No active change, worktree, or recent PR title makes libraries top-level tree nodes. The match is `tree-accordion-library-roots`, archived 10 December 2026: in an aggregate Music destination, the member libraries are the top rows of the tree. An aggregate is one tab and thus one rail section, so the two do not conflict. |

### Other active changes

- `add-filesystem-service` adds a Music destination kind and a Settings page. Whichever lands second gives a Filesystem library the music icon; the exhaustive match in D1 makes that a compile error, not a silent gap.
- `gui-settings-window` moves the Settings root and edits `window/app.rs`. The new Settings card sits in the section content, which that change does not alter.
- `unify-tree-group-state-and-podcast-keys` merged as PR #1162 but is not in the local `main`. Update `main` before the work starts; it touches the launch layer.

## Goals / Non-Goals

**Goals:** one icon mapping with one owner; a rail that never paints outside its box, except its tooltip; pins through the present launch-state path.

**Non-Goals:** a change to how the Mini browse, the Full view, or the tab strip's own overflow work.

## Decisions

### D1: One icon type, minted in the core, painted by CONTROL

`GuiLibraryIcon` (new `gui_core/gui_library/library_icon.rs`) is one enum with three groups: section and type icons, general icons, and service marks. It has:

- a map from an Emby collection type, compared without case, with Folder for anything else;
- a map from a `GuiDestinationKind`, an exhaustive match, which reads the collection type of an Emby library;
- a stable text key per icon for the config file and Settings, and its inverse.

`GuiLibraryTabFrame` carries the resolved icon, so no window file names a destination. `ControlGlyph::Library(GuiLibraryIcon)` paints it, as `ControlGlyph::ListLayout` paints its enum.

The source says to use the app's icon family when one exists. That family is Lucide, with round line ends:

| Icon | Lucide | Icon | Lucide |
|---|---|---|---|
| Movies | `film` | Collections | `layers` |
| TV | `tv` | Playlists | `list-music` |
| Music | `music` | Live TV | `radio-tower` |
| Music videos | `file-music` | Folder | `folder` |
| Home videos | `video` | Queue | `list-video` |
| Audiobooks | `headphones` | Feeds | `rss` |
| Books | `book-open` | Podcasts | `podcast` |
| Games | `gamepad-2` | Overflow | `ellipsis` |

`list-video` is the nearest match to the source's Queue icon (a list with a play mark), but the top bar uses it for Playlists today. One icon must not mean two sections, so the top bar's Playlists control takes `list-music`. Feeds takes `rss`, which the Settings sidebar uses for Feeds already.

General icons: `star`, `heart`, `globe`, `trophy`, `baby`, `mic`, `graduation-cap`, `flame`, `newspaper`, `plane`, `ghost`, `palette`.

Service marks, in the ink of the control and never in a brand colour (fixed requirement 6):

- Paths the app has in `service_mark.rs`: YouTube, SoundCloud, Spotify, Patreon, Emby, Audiobookshelf.
- New paths from Simple Icons 16.41.0 (CC0, the latest release on 22 December 2026): Twitch, Kick, Vimeo, Dailymotion, TikTok, Netflix, HBO Max, Paramount+, Apple TV, Crunchyroll, Plex, Jellyfin, Apple Music, Apple Podcasts, YouTube Music, Bandcamp, Tidal, Deezer, Mixcloud, Last.fm, Pocket Casts, Overcast, Audible, Audacity.

Prime Video, Amazon Music, BBC iPlayer, and Qobuz are not in that release. The paths are copied into the source as the present marks are; no package is added.

Alternative: the source's own SVG paths. Rejected: they would add a second line style beside 56 Lucide icons.

### D2: The tab gets a leading icon

`Tab`'s `glyph` replaces the label. A new optional lead glyph paints before the label at 16 px with an 8 px gap, in the tab's ink. `tab_width` (`window/components/bar/tabs.rs`) adds those 24 px, so the strip's overflow stays correct.

### D3: The rail component and its mounts

A new `window/components/navigation_rail.rs` paints `IconButton`s with a new rail look. It takes its data from the same header facts as the top bar, and its presses run the present `open_destination`, `open_playlists`, and Queue-row paths, moved out of the dropdown. The dropdown's code, open state, key route, and styles go. The title is a text slot with the names that the dropdown's trigger has now.

The rail mounts in three places, always left of the content:

| State | Place |
|---|---|
| Queue, or the folded queue | beside the queue box, under the toolbar and above the footer (`panel.rs`) |
| Compact strip | beside the strip and the toolbar, at full height |
| Mini Library view and Mini browse | beside the Library column, under the toolbar (`app/render.rs`) |

The rail takes 52 px of the column at all times in the miniview, so no rail action changes the queue's size. The toolbar sits lower while the Queue shows than while a library shows (this is so today), so the rail's height and N differ between the two.

Colours are theme tokens: background `--canvas-library-column` (`#272e33`), symbol `--canvas-text`, selected fill `--canvas-accent` with the `--canvas-dim` symbol, divider `--ef-bg4`. The app's usual hover fill is a transparent veil, so the rail names a solid hover fill (fixed requirement 7). The rail carries the Library pointer zone, as the top bar does.

### D4: The overflow calculation is a pure function

`navigation_rail/overflow.rs` holds two pure functions and no layout read.

- **Slots from height.** The slot height is a third of the available height, held between 28 and 46 px. N is the whole slots that fit, and never less than 2. The divider's 1 px comes off first. The rail's row has a minimum height of 56 px, so two slots always have room.
- **Window from T, N, K.** T <= N: all pins, all others, one set. Otherwise P = min(K, N - 2), each set holds N - 1 - P, and the set count is the rest divided by that number, rounded up.

The source's formula needs N >= 3 to show a pin. With N = 2 it gives no fixed pin and one rotating section, so every section stays reachable. The set index is held in `LibraryUiState`, in the place of the dropdown's open state, because the rail unmounts when the Queue and a library swap. Each paint holds it within the set count. A pin change and Reset UI State set it to 0.

### D5: Pins in the GUI launch file

`GuiLaunchState` gets `rail_pins`, an ordered list of Queue, Playlists, or a `TabIdentity`, with a serde default, so `version` stays 1. The core holds the store and a `ToggleRailPin` command; the Library section carries the resolved pins. A pin that resolves to no presented destination is left out of the frame and stays in the store, as saved sorts do. The restore can run more than once, so it installs only while the session has not changed the pins; an emptied list counts as a change.

The section is absent while no destination is active. The rail then shows Queue and Playlists, as the dropdown does.

Alternative: `config.toml`. Rejected: per-destination presentation choices are in the launch file already, and Reset UI State must clear them.

### D6: Icon overrides in `config.toml`

A `[library_icons]` table maps `"<service>:<library id>"` to an icon key, for example `"emby:1234" = "trophy"`. The value is kept as text, so an unknown key stays saved and acts as automatic. It is a Settings value, so it follows the Settings save path, and Reset UI State does not touch it. The Settings card opens a library's choices in place, as the Library routes card does; the open row is window state.

### D7: No key chord for pins

`crates/mbv-gui/AGENTS.md` asks for a key chord for each pointer action. The source asks for right-click only and says to add nothing. The section presses keep their keys (Tab, Shift+Tab, 1 to 7). The List layout switch and the sort control also have no declared keybind action, so this is not a new kind of gap.

## Risks / Trade-offs

- [The tooltip of a rail button can hang over the queue's edge] -> The rail is 52 px wide, so a full name cannot fit in it. The tooltip takes no input and the source asks for it.
- [The queue and Mini browse rows lose 52 px; at the 400 px minimum 348 px stay] -> Rows cut text with an ellipsis today. The owner checks this in the live window.
- [A tall cover leaves two or three short slots] -> D4 keeps every section reachable, but pins can rotate.
- [Right-click also reaches the root] -> `secondary_press` stops the press at the button.
- [Wrong N on the first frame, before the first resize event] -> With no measure the rail paints all sections clipped to its box, as `tab_window` does.
- [A small brand mark is hard to read at 16 px] -> It is only ever the user's own choice.
- [Aggregation turned on or off changes a library's identity] -> A pin or an override on a member that is not the lead hides until aggregation changes back. Saved sorts behave the same.
- [Files near the 800-line cap: `save.rs` 794, `launch.rs` 778, `app.rs` 768] -> New code goes in new submodules.

## Migration Plan

Old files load: both new fields have defaults. An older build ignores them, and drops them when it saves the launch file.
