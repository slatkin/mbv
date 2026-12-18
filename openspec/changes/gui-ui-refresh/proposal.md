## Why

The GUI's library screens use many type sizes, a mono face for titles, and colours that have no fixed job. Thus the screens are hard to scan. The agreed design spec ("mbv UI refresh — type, colour and carousel spec", Claude Doc `HzWZF5cViFUcniVEji3X2a`) and its canvas (`32NYDqD48W1Ybr7f5wpnt5`, boards `Main`, `CardStates`, `TypeColour`) give one type scale, colour tokens with fixed roles, an art-only Recent carousel card with its titles on the still, and a season list in which each season is its own block.

## What Changes

- **One type scale, app-wide.** Five sizes (11, 12, 14, 16, 20 px), two families (IBM Plex Sans, IBM Plex Mono), three weights (400, 500, 600). Mono is only for numbers and 11 px labels. Titles are never mono. Letter-spaced capitals only at the label size. The rule applies to every screen, Settings, Snapcast, Playlists, menus, dialogs, and toasts included.
- **The mono face changes from JetBrains Mono to IBM Plex Mono.** The binary bundles IBM Plex Mono 400 and 500 and stops bundling the four JetBrains Mono faces.
- **One tokens module.** The type scale and the colour roles are in one Rust module and one `:root` token block in `assets/app.css`. Per-component values point at those tokens.
- **Colour roles are added, and nothing is removed.** The Everforest Dark Hard roles of the spec (bg_dim, bg0, bg1, bg2, bg_blue, fg, grey2, green, yellow, aqua) paint where the spec names them. The colour-by-data-type system (time, date, count, label, secondary, role hues) and the Queue's progress colours stay as they are (user decision 2026-12-17). No text uses grey1 or a colour below 4.5:1 on its background.
- **Library accents.** Each library tab gets an accent by its library kind. The accent paints the tab's Service icon (it replaces the colour dot of the canvas), the active tab's underline, the active shelf tab's underline and count pill tint, the open letter group's chevron and label, and the carousel card's hover ring and Play button.
- **Top-bar tabs show their Service icon** (Emby, Audiobookshelf, Subsonic, RSS or Feed platform) before the label, in the library accent. The Library list header keeps its Service mark and shows no library name.
- **Recent carousel card.** The card is the art alone at one fixed height. The title and the subtitle paint on the art in an opaque bottom band (the "solid band" scrim). The card shows four states: unplayed, hover or selected, in progress, and watched. The hover Play and Enqueue controls stay.
- **Summary panel.** The previous and next controls move from the sides of the strip into the panel's toolbar row, so the cards use the full width. The panel's fixed body gets shorter, to one card's height. Thus List mode shows three rows, not five.
- **Detail pane season split.** Each season of a series Hero is its own block, with a gap between blocks. Each season header shows the season's total runtime beside its episode count when the season's episodes have arrived. The season overview, the header's hover Play, Shuffle and Enqueue, and the accordion stay.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `gui-library-summary-panel`: the carousel card shows its titles over its art; the previous and next controls sit in the panel's toolbar row; List mode shows three rows in the shorter fixed body.
- `gui-client`: the Shows series Hero shows each season as a separate block, and each season header shows the season's total runtime.

The type scale, the colour roles, the accents, the tab icons, and the card states are paint. By ADR 0031 they are not spec text, and they need no spec delta.

## Impact

- `crates/mbv-gui/assets/app.css`, `assets/app.generated.css` (`make gui-css`), `assets/fonts/`, and `src/window/net.rs` (the bundled faces).
- `crates/mbv-gui/src/window/theme.rs` and a new tokens module. The type constants of about 59 window files move onto the tokens.
- `src/window/components/library_top_bar.rs` and BAR BASE's tab slot (the tab icon and the accent).
- `src/window/components/list/summary_panel/` (card, toolbar, body height) and `list/library/tree/` (the letter-group header).
- `src/window/components/list/workspace/section_header.rs`, `episode_row.rs`, `heights.rs` (the season blocks).
- Bridge frames: `GuiLibraryTabFrame` gets the tab's Service mark and accent, and the library section gets the active destination's accent. The core computes both from the destination kind. The core computes each season's runtime total.
- `docs/architecture/gui-client.md` ("Text and icons", the stylesheet notes, the summary panel, the series Hero season band), `CONTEXT.md` (new term *Library accent*).
- No new crate dependency. One new font asset: `@fontsource/ibm-plex-mono` 5.3.2 (OFL-1.1).
