# Proposal

## Why

The Wide GUI Library puts the list in a narrow left column and gives the Hero the widest column, whatever the Hero holds. For a podcast episode the Hero holds a cover, a title, two buttons, and one sentence, so most of that column is empty. The list is where the user works, but it cannot use the width of the window. Laptops have little height and much width, so the fix is a change of column order and widths: a narrow Hero pane at the left, the list in the centre with all the remaining width, and the Queue unchanged at the right. The source brief is `mbv layout migration implementation prompt.md` (2026-12-07).

## What Changes

- **Column order.** In Wide, the *Hero pane* moves to the left window edge and becomes narrow, the list fills the centre, and the Queue column stays at the right edge with no change. The Hero pane is 260 px wide by default, 220 px minimum, and its maximum leaves the list 320 px. The divider at its right edge resizes it. A double-click on the divider resets it to 260 px. The Hero pane is absent while the section carries no Hero, and the list then takes the whole Library column.
- **Width persistence.** The saved Wide list width is no longer read or written. A new saved Hero pane width takes its place. A file from an earlier version loads with the Hero pane at its default.
- **Hero content is one stack.** The Hero paints, from top to bottom: the artwork, the title (the picked item's own name), one meta line (the larger unit's name first, then the short facts), the actions (every action today, the favourite heart included), the overview cut to about six lines with a control to show the rest, the labelled fact rows, the cast as a plain list of names, and the list band (tracklist, artist page, seasons and episodes, chapters, feed entries) as today. No part paints beside another.
- **Removed from the Hero:** **BREAKING** (look only) the header band with its fact pills, the blurred backdrop, the cast photos, initials, and roles, and the selected collections label on a Music Hero. The core stops fetching cast photos.
- **Hero artwork rule.** In the Compact and Large list layouts, a video item shows its poster and an audio item its cover. In the Thumbnails layout, a video item shows its backdrop (or its poster when it has no backdrop), and an audio item shows no image.
- **List layouts.** Each flat Library list gets a *List layout* switch in its header: Compact list (the default, today's rows), Large list (rows about twice as tall, a larger thumb, one description line), and Thumbnails (a grid of poster or cover tiles with the title beneath). Music and Shows tree lists, Search results, and Hero body lists get no switch. The choice is saved per destination, as the sort is.
- **Fact columns.** In the Compact and Large layouts, a flat list shows extra *Fact columns* (for example year, runtime, and genre for Movies; date, duration, and description for Podcasts) as its measured width allows. Lower priority numbers drop last.
- **Thumbnails keys.** No cursor comes in. Up and Down scroll one tile row, Page Up and Page Down one viewport, Home and End to the top and bottom. Left and Right do nothing. Enter and `a` act on the hovered tile. A layout switch keeps the picked item and scrolls it into view.
- **Row art sizes.** Row images are fetched at the size of the thumb that the layout paints (Compact, Large, or tile), and each size has its own cache key. The Large and tile thumbs take the item's shape: 2:3 for video, square for audio.
- **Unchanged:** the Queue panel and the player, Mini and Narrow (the Narrow "View detail" overlay included), the Wide threshold (Library column 880 px, height 600 px), the tree chips and leaf wells, the letter rail, the played marks and progress marks, the palette.

## Capabilities

### New Capabilities

- `gui-library-layouts`: the List layout switch of a flat GUI Library list, its three layouts, the Fact columns that show by measured width, the Thumbnails grid and its keys, and the per-destination persistence of the layout.

### Modified Capabilities

- `gui-client`: the Wide arrangement puts the Hero pane at the left of the list; the saved widths hold the Hero pane width in place of the list width; the Hero paints one stacked column with a new title rule and no header band, backdrop, or cast photos; the sort control's title line gets the List layout switch; the Library keys add the Thumbnails scroll steps.
- `library-row-artwork`: the thumb's shape and fetch size follow the List layout.

## Impact

- `crates/mbv-gui/src/window/components/library.rs`: the column order, the Hero pane, and its divider.
- `crates/mbv-gui/src/window/resize.rs`, `crates/mbv-gui/src/window/arrangement.rs`, `crates/mbv-config/src/gui_panel_widths.rs`: the Hero pane width, its clamp, and its persistence.
- `crates/mbv-gui/src/window/components/hero/` (frame, detail, art, pills, cast, section): the stacked Hero; the backdrop bake and `HeroPaneWidth` go.
- `crates/mbv-gui/src/bridge/frame/{list,hero}.rs`: new list header and row fields (List layout, Fact columns, description); the cast frame loses its photo, initials, and role.
- `crates/mbv-gui/src/gui_core/gui_library/` projections (Emby, entry list, Audiobooks, Home, Shows, Music), `list_sort.rs` beside a new List layout state, and `crates/mbv-config/src/gui_launch_state.rs` for the saved layouts.
- `crates/mbv-gui/src/window/components/list/` (library header, rows, heights, keys, viewport): the layout switch, the Large rows, the tile grid, and the Fact columns.
- `crates/mbv-client-core/src/app/infra/image_fetch/` and `crates/mbv-images/`: row image size classes and the Hero backdrop pick.
- `CONTEXT.md`: new terms *List layout* and *Fact column*; *Hero pane* gets its new place; *Fact pill (GUI)* becomes the *Hero meta line*; *Hero backdrop (GUI)* goes.
- No new dependency. No ctrl protocol, Owner, or Service API change. The in-progress change `gui-native-drag-and-drop` touches the Library rows too; Thumbnails tiles start no drag in this change.
