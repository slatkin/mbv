# Proposal

## Why

The Music artist page shows every album as a plain text label followed by all of its tracks, under a `# TITLE TIME` column header. For an artist with many albums this is one long, flat list that the user must scroll to find an album. Also, nothing ties an album in the Hero to the same album in the Music list. This change gives each album on the artist page a typographic header in the album's Branch swatch colour, and lets the user fold each album away.

## What Changes

- **The artist page paints no column header row.** The `#`, `TITLE`, and `TIME` row goes from the artist page's list band. The album Hero does not change.
- **Each album label becomes an album header.** The header shows the album's name in the Hero title's typeface, in the colour of that album's Branch swatch in the Music list. After the name come the release year and a mark that shows whether the section is open. A rule under the header shows the album colour while open, and a neutral colour while closed.
- **Each album is a section that opens and closes.** A press on an album header opens or closes its section. A closed section shows its header and no track rows. For an artist with more than one album, all sections start closed. For an artist with one album, the section starts open.
- **Track rows on the artist page are plain rows**: number, title, and duration, with no card, no stripe, and no row fill.
- **One colour source for the Music list and the artist page.** The album-to-colour rule is one shared function, which the Music list's Branch swatch and the artist page's album header both call. Neither copies the palette or the wrap rule.
- The rest of the artist page does not change: the artwork, the title, the meta line, the actions, the Hero background, and every play rule.
- The artist page reuses no Music list row part: no Branch swatch square, no Leaf well, no row fill, and no tree row look.

**BREAKING** (spec level): a press on an artist page album label changed nothing. Now it opens or closes the album's section.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `gui-client`: "A picked Music artist shows an artist page" (album sections, album headers, the open and closed defaults, track rows with no column header) and "Library lists and Workspace tables paint through shared parts" (an artist page Workspace table paints no column header row, and its album labels are album headers that a press opens and closes; an album Hero shows no album header).

## Impact

- `crates/mbv-gui/src/gui_core/gui_library/music/neutral.rs`: the artist page's album label rows become expandable heading rows, with the album name as the title and the year as the subtitle.
- `crates/mbv-gui/src/window/components/tree_rail.rs`: the Branch swatch palette and wrap rule (`SWATCH_TOKENS`, `swatch_index`, `swatch_var`) move to a new module that is not a tree part, `crates/mbv-gui/src/window/swatch.rs`. The tree's `branch.rs` imports them from there.
- `crates/mbv-gui/src/window/components/list/workspace/`: a sectioned body (a body whose heading rows are expandable) paints no column header, folds closed sections, paints the album header through a new `workspace/album_header.rs`, and paints plain track rows.
- `crates/mbv-gui/src/window/list_states.rs`: the section open state of a Workspace body, held per body list id.
- `crates/mbv-gui/assets/app.css`: the sectioned body's look tokens.
- `CONTEXT.md`: *Artist page* and *Branch swatch (GUI)* change; a new term, *Album header*.
- `docs/architecture/gui-client.md`: the Workspace level's sectioned body.
- **Coordination:** the open change `tree-accordion-library-roots` also modifies "A picked Music artist shows an artist page". This change's delta starts from that change's text. Archive `tree-accordion-library-roots` first. If this change archives first, update that change's delta to keep the album sections.
- No new dependency.
