# Proposal

## Why

The Music artist page shows every album as a plain text label followed by all of its tracks, under a `# TITLE TIME` column header. For an artist with many albums this is one long, flat list that the user must scroll to find an album. Also, nothing ties an album in the Hero to the same album in the Music list. This change gives each album on the artist page a typographic header in the album's Branch swatch colour, and lets the user fold each album away. Both Music Hero tracklists get a plain look.

## What Changes

- **The Music Hero tracklists paint no column header row.** The `#`, `TITLE`, and `TIME` row goes from the artist page and from the album Hero.
- **Each artist page album label becomes an album header.** The header shows the album's name in the Hero title's typeface, in the colour of that album's Branch swatch in the Music list. After the name come the release year and a mark that shows whether the section is open. A rule under the header shows the album colour while open, and a neutral colour while closed.
- **Each album is a section, as an accordion.** A press on an album header opens or closes its section. A section that opens closes the open one. A closed section shows its header and no track rows.
- **Section defaults and session state.** When the artist page first shows an artist in a session, the album of the playing track opens, if the artist has it. Else, one album opens, and several albums start closed. The page keeps the user's open section for the session. A restart applies the defaults again.
- **Track rows on the artist page and the album Hero are plain rows**: number, title, and duration, with no card, no stripe, and no row fill. The playing row shows only the playing mark.
- **The playing mark moves while playback plays**, in every Hero list, and stands still while playback is paused. It moves in timed steps, not per frame.
- **One colour source for the Music list and the artist page.** The album-to-colour rule is one shared function, with one input: the album's position among all the artist's albums. The Music list's Branch swatch and the artist page's album header both call it. A filter no longer changes a Branch swatch colour.
- The rest of the Hero does not change: the artwork, the title, the meta line, the actions, and the Hero background.
- The Music Hero reuses no Music list row part: no Branch swatch square, no Leaf well, no row fill, and no tree row look.

**BREAKING** (spec level): a press on an artist page album label changed nothing. Now it opens or closes the album's section. The album Hero loses its column header row. A filter no longer changes a Branch swatch colour.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `gui-client`: "A picked Music artist shows an artist page" (album sections and album headers); "Library lists and Workspace tables paint through shared parts" (a Music Hero's Workspace table paints no header row, its playing row shows only the playing mark, the playing mark moves only while playback plays, and an album header press opens or closes its section); "Sibling branch rows are told apart by a swatch" (the colour follows the full position, a filter does not change it, and an album's colour also names it on the artist page). New requirements: the album sections, the header press, the section defaults and session state, and the Music Hero track rows.

## Impact

- `crates/mbv-gui/src/bridge/frame/hero.rs`: a new `GuiHeroBodyFrame::Tracklist` variant, and its arms in `core_thread/intents.rs`, `window/library/keys.rs`, `window/components/list/library/keys.rs`, and `window/components/hero/frame.rs`.
- `crates/mbv-gui/src/gui_core/gui_library/music/neutral.rs`: the Music Hero bodies are `Tracklist`; the artist page's album label rows become expandable heading rows, with the album name as the title and the year as the subtitle.
- `crates/mbv-gui/src/window/components/tree_rail.rs`: the Branch swatch palette and wrap rule move to a new module that is not a tree part, `crates/mbv-gui/src/window/swatch.rs`. `tree/branch.rs` imports them from there. `tree/rows.rs` and `tree/paint.rs` count a branch's position over the frame's rows.
- `crates/mbv-gui/src/window/components/list/workspace/`: a `WorkspaceLook::Tracklist` look that paints no column header, folds closed sections, paints the album header through a new `workspace/album_header.rs`, and paints plain rows with the mark-only playing row.
- `crates/mbv-gui/src/window/icons.rs` and a new `crates/mbv-gui/src/window/playhead/mark.rs`: the playing mark's steps on the window's `TimerClock`.
- `crates/mbv-gui/src/window/list_states.rs`: the section open state of a Tracklist body, per body list id.
- `crates/mbv-gui/assets/app.css`: the Tracklist look's tokens.
- `CONTEXT.md`: *Artist page* and *Branch swatch (GUI)* change; a new term, *Album header*.
- `docs/architecture/gui-client.md`: the Tracklist look, the fold, and the window-owned section state.
- **Coordination:** the open change `tree-accordion-library-roots` also modifies "A picked Music artist shows an artist page" and "Sibling branch rows are told apart by a swatch". This change's deltas start from that change's text. Archive `tree-accordion-library-roots` first. If this change archives first, update that change's deltas to keep this change's text.
- No new dependency.
