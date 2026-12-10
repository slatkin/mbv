# Design

## Context

See proposal.md (Why). The current state that shapes the approach:

- **Core frame.** `gui_core/gui_library/music/neutral.rs::hero_body` builds both Music Hero bodies as a `GuiHeroBodyFrame::Workspace(GuiListFrame)`. The artist page body has one `Heading` row per album (`album_heading_row`, key `album-label:{album_id}`, title `"{name} · {year}"`), then the album's `Leaf` track rows. The album Hero body has track rows only.
- **Window paint.** `HeroView` paints the body through `WorkspaceView` (`window/components/list/workspace/`). `workspace/header.rs` paints the `# TITLE TIME` row whenever the frame has no notice. `workspace/row.rs` paints each data row as a rounded card on the zebra stripe (`[data-workspace-list]` sets `--list-row-fill-striped`), and the playing row gets a fill, a title emphasis, and the `PlayingBars` mark. `PlayingBars` (`window/icons.rs`) is static, and only `workspace/row.rs` uses it. The shared host (`list/host.rs`) paints every `Heading` row through the base heading painter, and a heading takes no press (`list/row.rs`).
- **Swatch colour.** `window/components/tree_rail.rs` holds the palette and the wrap rule: `SWATCH_TOKENS` (`tree-swatch-1..5`), `swatch_index(sibling)`, and `swatch_var(sibling)`. `tree/paint.rs::item_extra` counts `sibling` over the **painted** branch rows under the current root, so a `/` filter re-counts it.
- **Album order.** `projection.rs::music_hero` builds the artist page's albums as `artist.albums.clone()`, the same vector the tree's album rows come from.
- **List state.** `window/list_states.rs` holds one `ListState` per `GuiListId` for the session and never prunes an id. The artist page body's id is `music-hero:{artist_row_id}`.
- **Animation.** Blitz runs CSS animations (`animate-spin` is in use). `docs/architecture/gui-client.md` records that an animation repaints the whole window while it shows. The window has no frame loop: a vsync loop held the main thread near half a core and was removed. `window/clock.rs`'s `TimerClock` drives the timed repaints.
- **Spec overlap.** The open change `tree-accordion-library-roots` modifies "A picked Music artist shows an artist page" and "Sibling branch rows are told apart by a swatch". This change's deltas for both start from that change's text.

## Goals / Non-Goals

**Goals:**

- One function, with one input rule, decides an album's colour for the tree swatch and the artist page album header.
- The artist page folds its sections in the window, with no core round trip.
- The Music Hero bodies paint no tree part. The Shows, Audiobooks, and Feeds bodies keep their table look, apart from the animated playing mark.

**Non-Goals:**

- No change to the Hero's artwork, title, meta line, actions, or background.
- No keyboard path to a header (decision Q3).
- No saved section state across a restart.

## Decisions

### D1. The colour source is one window module, and its input is the full position

Move `SWATCH_TOKENS`, `swatch_index`, and `swatch_var` (with their tests) from `tree_rail.rs` to a new `crate::window::swatch` module. `tree_rail.rs` keeps the rail only. `tree/branch.rs` and the new `workspace/album_header.rs` both import from `crate::window::swatch`. The CSS token names (`--canvas-tree-swatch-N`) do not change.

The input of `swatch_var` is the row's 0-based position among **all** the branch rows under its parent in the frame, before any filter (decision Q4):

- The tree: `tree/rows.rs` computes each branch row's frame position once per frame revision, in the build that `use_tree_rows` already caches, and `item_extra` reads it in place of its painted count. A filter no longer changes a swatch. This also holds for the Shows season swatches.
- The artist page: the header's position among the body frame's expandable `Heading` rows. The core builds those rows from `artist.albums`, the tree's own vector, so the two positions are always equal.

Trade-off: under a filter, two shown sibling rows that are not adjacent in the frame can show one colour. The spec allows this ("while no filter narrows the list").

*Alternative: the core mints a colour position on each row frame.* Rejected: it needs a new field on `GuiListRowFrame`, which every row constructor in the core sets. Both frames already carry the album order.

*Alternative: a hash of the album id.* Rejected: two adjacent albums can hash to one colour.

### D2. A new Hero body variant marks the Music tracklists

Add `GuiHeroBodyFrame::Tracklist(GuiListFrame)` beside `Workspace`. The Music `hero_frame` emits `Tracklist` for the album Hero and the artist page. Every other destination keeps `Workspace`. The match sites (`core_thread/intents.rs`, `window/library/keys.rs`, `window/components/list/library/keys.rs`, `hero/frame.rs`) get an explicit `Tracklist` arm. A body list act resolves the same way for both variants.

`hero/frame.rs` paints a `Tracklist` body through `WorkspaceView` with a new prop, `look: WorkspaceLook`, where `WorkspaceLook` is `Table` (today's look) or `Tracklist`. D4 to D7 key on `WorkspaceLook::Tracklist`.

*Alternative: infer the look from expandable headings.* Rejected: the album Hero body has no headings but takes the same look (decision Q9).

*Alternative: a new `GuiListShape` variant.* Rejected: `GuiListShape` picks the Library list level at 23 match sites, and a Hero body never paints through a Library list level.

### D3. The core marks album labels as expandable headings

`album_heading_row` keeps role `Heading` and its key, and changes three fields: `expandable: true`, `cells.title` is the album's name only, and `cells.subtitle` is the year (`None` while the Service names none). `album_label` goes (its only caller is `album_heading_row`). Track rows do not change.

### D4. Section state is window state on the body's `ListState`

Add one field to `ListState`:

```rust
/// The open album section of a Tracklist body, set when the body first
/// paints in the session. `None` until then.
pub sections: Option<Option<GuiRowKey>>,
```

The accordion (decision Q1) keeps at most one section open, so the open set is an `Option<GuiRowKey>`.

- **Seed** (decisions Q5 and the brief): when a Tracklist body with expandable headings first paints and `sections` is `None`, `HeroView`'s item effect stores the default: the heading of the album that holds the playing track, if the body has it; else the only heading of a one-album body; else none. The first paint computes the same default, so no frame shows a different state.
- **Toggle** (`ListStates::set_section(id, open)`): a press on the open section's header stores `Some(None)`. A press on another header stores `Some(Some(key))`, which closes the section that was open.
- **Lifetime** (decision Q2): the list map keeps each id's state for the session and never prunes it, so returning to an artist shows its sections as the user left them. A track change does not touch the stored state. A restart starts with an empty map.

The playing album comes from the body frame: the album heading above the row whose `playing` is true.

The press is window-only. It sends no `GuiListAct`, so the core and the Owner never see it.

*Alternative: reuse `ListState.open`.* Rejected: `open` has the tree's filter rules (`filter_closed`) and cannot tell "not seeded" from "all closed".

*As built:* the default is stored only once it is decidable
(`sections_decidable` in `window/list_states.rs`): a playing row is present,
or there is only one album, or the core reports every track list landed.
The core sets that last fact on `GuiHeroBodyFrame::Tracklist` from its track
cache (`tracks_landed`, `music_album_landed` in the Client core). An album
whose list landed with no track counts as landed, which the frame's `tracks`
(`None` for both "not landed" and "landed empty") cannot say. A failed first
load counts as not arrived: the core caches its empty list but records the
failure (`album_tracks_failed`), so the default waits until a later load
succeeds. Until then the
view folds with the same default, computed from the frame while `sections` is
still `None`. A header press stores the new fact from the open state the
header painted (`album_header.rs`).

### D5. The Workspace level folds closed sections before it lays out rows

For a Tracklist body, a new pure function `fold_sections(rows, open)` in `workspace/sections.rs` drops each `Leaf` row that follows a closed heading, up to the next heading. The fold runs before `ListRows::new`, so the heights, the virtual window, the scroll extent, and the drag source see only the painted rows. Each heading row carries its position (D1) and its open fact in `WorkspaceCells`, so the painter reads data only.

### D6. The album header is the Workspace level's own painter

A new `workspace/album_header.rs` paints an expandable heading. The shared host gives an expandable `Heading` row to the level's `paint_row` hook. A non-expandable heading keeps the base heading painter. The header is a `button` whose press calls `set_section`. It is not a drag source, it paints no hover controls, and it opens no row menu.

Look, from the mockup (paint only, so no spec text):

- One line: the title, then the year, then the state mark.
- Title: the app's body face (`--font-sans`, IBM Plex Sans) at weight 500, at 13 px — one step above the track rows' 12 px titles (user request 2026-12-10) — in `swatch_var(position)`. The weight keeps the heading face's value (`window/theme.rs`); the face is the window's main font, and no letter spacing — a track row's title carries none either. A long title truncates with `…` on one line through the `Truncate` part (decision Q6).
- Year: sans 13 px in `--canvas-muted`, the name's face. It does not shrink.
- State mark: `ChevronRight` while closed, `ChevronDown` while open (from `window/icons`), 12 px, in `--canvas-muted`. It does not shrink.
- Rule: a 1 px bottom border, `swatch_var(position)` while open and `--canvas-border` while closed.
- Row height: 28 px, the mockup's pitch between closed headers.
- No fill, no swatch square, no rail, no well.

### D7. A Tracklist body paints no column header and plain rows

- `workspace/header.rs`: skip the `data-workspace-columns` row for `WorkspaceLook::Tracklist`. The dropdown band and the notice line do not change.
- The `WorkspaceView` root carries `data-workspace-tracklist` for that look. `app.css` sets these under that attribute: `--list-row-fill-striped: transparent`, `--list-row-fill-active: transparent`, `--workspace-card-radius: 0`, and `--workspace-card-gap: 0px`.
- `workspace/row.rs` reads the card radius and gap from those tokens, with defaults equal to today's values (6 px and 2 px) under `[data-workspace-list]`.
- The playing row (decision Q7): the Tracklist look paints the playing mark in the number cell and nothing else. The title keeps the rest tone and weight. `title_tone` and `title_weight` take the look, so the Table look keeps its emphasis.
- A track row keeps its number, title, and duration cells, its hover controls, its double-click play, and its played marks.

*As built:* the Tracklist look also paints no hover fill and no rest fill on a
row: `[data-workspace-tracklist]` sets `--list-row-fill: transparent` beside
the active and striped fills, and the hover veil paints no background over the
row or under its controls. The hover controls still show.

### D8. The Music Hero bodies use no tree part

The Music Hero bodies import only `crate::window::swatch` from the tree's former code. The tree painters (`tree/branch.rs`, `tree/leaf.rs`, `tree_rail::TreeRail`) are private to their modules or not imported, so the compiler blocks a reuse. The album header is a section header in a flat Workspace body, not a tree parent row, so the tree rule "a press picks, a double-click opens" does not apply to it.

### D9. The playing mark steps on the `TimerClock`

Decision Q10: the bars move in steps that the window's `TimerClock` drives, not through CSS keyframes, so the window never repaints per frame.

- A new `window/playhead/mark.rs` holds a `MarkPhase` (a `Signal<Option<u8>>`, a step index from 0 to 3, `None` at rest) and a mount count.
- `PlayingBars` reads the phase from context. Each step index picks one set of three bar heights. At `None` it paints today's static shape.
- While the playhead's anchor is active and not paused, and at least one `PlayingBars` is mounted, `MarkPhase` arms `clock.after(250 ms)`. Each firing moves the step and arms the next. The playhead's stamp re-evaluates the rule, so a pause, a stop, or the last unmount cancels the timer and sets `None`.
- This is the same pattern as the playhead's one-second tick (`schedule_tick`, `cancel_tick`). Tests use `RecordingClock`, and no test sleeps.
- `PlayingBars` is only used by `workspace/row.rs`, so every Hero list's playing mark moves: the Music Hero bodies, and the Shows, Audiobooks, and Feeds bodies.

## Risks / Trade-offs

- [Two open changes modify "A picked Music artist shows an artist page" and "Sibling branch rows are told apart by a swatch".] → This change's deltas start from `tree-accordion-library-roots`'s text. Archive that change first. If this change archives first, update that change's deltas to keep this change's text.
- [The tree's swatch input changes for the Shows seasons too.] → The spec requirement covers every branch row, and the existing sibling test changes to the new contract.
- [The moving playing mark repaints the window about four times a second while it shows and playback plays.] → The steps run on the `TimerClock` at 250 ms, never per frame, and stop while paused or while no mark is mounted (D9).
- [`HERO_HEADING_STYLE` moves to a shared constant.] → The Hero title's painted style does not change. The existing hero paint tests guard it.

## Migration Plan

No data migration. `ListState.sections` is new session state with a `None` default. Rollback is a revert.

## Decisions taken

| # | Question | Decision |
| --- | --- | --- |
| Q1 | Accordion or independent toggles | Accordion (D4) |
| Q2 | Open state when the user returns to an artist | Kept for the session, per artist (D4) |
| Q3 | Keyboard toggle | None |
| Q4 | Colour assignment | Position among all the parent's branch rows; a filter does not change it (D1) |
| Q5 | Playing album | Opens once, when the page first shows (D4) |
| Q6 | Long album titles | Truncate with an ellipsis (D6) |
| Q7 | Playing row on plain rows | Only the playing mark, which is animated (D7) |
| Q9 | Album Hero | It also paints no column header and takes the plain rows (D2, D7) |
| Q10 | How the playing mark moves | Steps on the `TimerClock`, about four a second; it stands still while paused (D9) |
| Q8 | Autoload on the artist page's track play | No change: the play does not read autoload, as today. A section's open state does not change the play |
