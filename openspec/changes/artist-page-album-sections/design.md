# Design

## Context

See proposal.md (Why). The current state that shapes the approach:

- **Core frame.** `gui_core/gui_library/music/neutral.rs::hero_body` builds the artist page body as one flat Workspace `GuiListFrame`: one `Heading` row per album (`album_heading_row`, key `album-label:{album_id}`, title `"{name} · {year}"`), then the album's `Leaf` track rows. The album Hero's body has track rows only. Both bodies carry the same `workspace_header()`.
- **Window paint.** `HeroView` paints the body through `WorkspaceView` (`window/components/list/workspace/`). `workspace/header.rs` paints the `# TITLE TIME` row whenever the frame has no notice. `workspace/row.rs` paints each data row as a rounded card on the zebra stripe (`[data-workspace-list]` sets `--list-row-fill-striped`). The shared host (`list/host.rs`) paints every `Heading` row through the base heading painter, and a heading takes no press (`list/row.rs`).
- **Swatch colour.** `window/components/tree_rail.rs` holds the palette and the wrap rule: `SWATCH_TOKENS` (`tree-swatch-1..5`), `swatch_index(sibling)`, and `swatch_var(sibling)`. The tree's `tree/branch.rs` calls them with `TreeExtra::Item.sibling`. `tree/paint.rs` counts that number over the **painted** branch rows under the current root, so a `/` filter re-counts it (test `a_branch_sibling_counts_the_painted_branches_under_its_root`).
- **Album order.** `projection.rs::music_hero` builds the artist page's albums as `artist.albums.clone()`, the same vector the tree's album rows come from. With no filter, an album's position on the artist page and its tree position are equal.
- **List state.** `window/list_states.rs` holds one `ListState` per `GuiListId` for the session and never prunes an id. The artist page body's id is `music-hero:{artist_row_id}`.
- **Spec.** The `gui-client` swatch requirement says the swatch "carries no meaning" and that a filter "MAY change it". The open change `tree-accordion-library-roots` modifies that requirement and also "A picked Music artist shows an artist page".

## Goals / Non-Goals

**Goals:**

- One function decides an album's colour for the tree swatch and for the artist page album header.
- The artist page body folds its sections in the window, with no core round trip.
- The artist page paints no tree part. The album Hero and every other Workspace body paint as today.

**Non-Goals:**

- No change to any play, enqueue, or shuffle rule, or to the core's play sequence.
- No change to the Hero's artwork, title, meta line, actions, or background.
- No saved section state across a restart.

## Decisions

### D1. The colour source is one window module, `window/swatch.rs`

Move `SWATCH_TOKENS`, `swatch_index`, and `swatch_var` (with their two tests) from `tree_rail.rs` to a new `crate::window::swatch` module. `tree_rail.rs` keeps the rail only. `tree/branch.rs` and the new `workspace/album_header.rs` both import from `crate::window::swatch`. The CSS token names (`--canvas-tree-swatch-N`) do not change.

The input of `swatch_var` is the album's 0-based position among the artist's albums:

- The tree passes `TreeExtra::Item.sibling`, as today.
- The artist page passes the header's position among the body frame's expandable `Heading` rows. The core builds those rows from `artist.albums`, the tree's own vector, so the positions are equal while no filter narrows the tree.

*Alternative: the core mints a colour position on each row frame.* Rejected: it needs a new field on `GuiListRowFrame`, which every row constructor in the core sets. Both frames already carry the album order.

*Alternative: a hash of the album id.* Rejected: two adjacent albums can hash to one colour, which breaks the swatch requirement "no two adjacent album rows show the same swatch colour".

Pending decision Q4 settles the filter case.

### D2. The core marks album labels as expandable headings

`album_heading_row` keeps role `Heading` and its key, and changes three fields:

- `expandable: true`: the row opens to show its tracks.
- `cells.title`: the album's name only.
- `cells.subtitle`: the year, `None` while the Service names none.

`album_label` goes (its only caller is `album_heading_row`). Track rows and the album Hero's body do not change.

A Workspace body with at least one expandable `Heading` row is a **sectioned body**. That one fact turns on D3 to D6. The Audiobooks chapter headings stay non-expandable, so the Audiobooks body does not change.

*Alternative: a new `GuiListShape::Sections`.* Rejected: `GuiListShape` picks the Library list level at 23 match sites, and a Hero body never paints through a Library list level. Each site would need an arm that cannot occur.

### D3. Section state is window state on the body's `ListState`

Add one field to `ListState`:

```rust
/// The open album sections of a sectioned Workspace body, in the order they
/// opened. `None` until the user presses a header: the defaults decide.
pub sections: Option<Vec<GuiRowKey>>,
```

- **Defaults** (`sections == None`): a body with one expandable heading paints it open, and a body with more paints all closed.
- **Toggle** (`ListStates::toggle_section(id, key, defaults)`): take the open set the body paints now (the defaults while `None`), flip `key`, and store the result as `Some(..)`.
- **Lifetime**: the state lives as long as the window's list map, which keeps the state of each id for the session. The artist page is not saved across a restart (spec), so no section state is saved.

The press is window-only. It sends no `GuiListAct`, so the core and the Owner never see it.

*Alternative: reuse `ListState.open`.* Rejected: `open` has the tree's filter rules (`filter_closed`), and it cannot tell "never touched" from "all closed". The single-album default needs that difference.

Pending decisions Q1, Q2, and Q5 change only this toggle and default rule.

### D4. The Workspace level folds closed sections before it lays out rows

`workspace/view.rs` builds `ListRow`s from the frame. For a sectioned body, a new pure function `fold_sections(rows, open)` drops each `Leaf` row that follows a closed heading, up to the next heading. The fold runs before `ListRows::new`, so the heights, the virtual window, the scroll extent, and the drag source see only the painted rows. Each heading row carries its position (D1) and its open fact in `WorkspaceCells`, so the painter reads data only.

### D5. The album header is the Workspace level's own painter

A new `workspace/album_header.rs` paints an expandable heading. The shared host gives an expandable `Heading` row to the level's `paint_row` hook. A non-expandable heading keeps the base heading painter. The header is a `button` whose press calls `toggle_section`. It is not a drag source, it paints no hover controls, and it opens no row menu.

Look, from the mockup (paint only, so no spec text):

- One line: the title, then the year, then the state mark.
- Title: the Hero title's face (mono, weight 500, tracking 0.14em) at 12 px, in `swatch_var(position)`. The face, weight, and tracking move from `hero/frame.rs::HERO_HEADING_STYLE` to one shared constant in `window/theme.rs`, which both read, so they cannot drift apart.
- Year: mono 12 px in `--canvas-muted`. It does not shrink.
- State mark: `ChevronRight` while closed, `ChevronDown` while open (from `window/icons`), 12 px, in `--canvas-muted`.
- Rule: a 1 px bottom border, `swatch_var(position)` while open and `--canvas-border` while closed.
- Row height: 28 px, the mockup's pitch between closed headers.
- No fill, no swatch square, no rail, no well.

### D6. A sectioned body paints no column header and plain rows

- `workspace/header.rs`: skip the `data-workspace-columns` row for a sectioned body. The dropdown band and the notice line do not change.
- The `WorkspaceView` root carries `data-workspace-sections` on a sectioned body. `app.css` sets these tokens under that attribute: `--list-row-fill-striped: transparent`, `--workspace-card-radius: 0`, and `--workspace-card-gap: 0px`.
- `workspace/row.rs` reads the card radius and gap from those tokens, with defaults equal to today's values (6 px and 2 px) under `[data-workspace-list]`. The album Hero and the other bodies keep their look.
- A track row keeps its number, title, and duration cells, its hover controls, its double-click play, and its play marks.

Pending decision Q7 settles the playing-row fill and the hover fill.

### D7. The artist page uses no tree part

The artist page imports only `crate::window::swatch` from the tree's former code. The tree painters (`tree/branch.rs`, `tree/leaf.rs`, `tree_rail::TreeRail`) are private to their modules or not imported, so the compiler blocks a reuse. The album header is a section header in a flat Workspace body, not a tree parent row, so the tree rule "a press picks, a double-click opens" does not apply to it.

## Risks / Trade-offs

- [With the current tree count, a `/` filter in the Music list changes an album's swatch but not its artist page colour.] → Pending decision Q4.
- [Two open changes modify "A picked Music artist shows an artist page".] → This delta starts from `tree-accordion-library-roots`'s text. Archive that change first. If this change archives first, update that change's delta to keep the album sections.
- [A closed section hides the playing track's row.] → Pending decision Q5.
- [`HERO_HEADING_STYLE` moves to a shared constant.] → The Hero title's painted style does not change. The existing hero paint tests guard it.

## Migration Plan

No data migration. `ListState.sections` is new session state with a `None` default. Rollback is a revert.

## Pending user decisions

These change the specs, D3, D5, D6, or the tasks. The proposal and the specs above hold the decided scope only. Each answer is folded in before implementation starts.

| # | Question | Recommendation | Changes |
| --- | --- | --- | --- |
| Q1 | Accordion (an opening section closes the others) or independent toggles? | **Accordion.** The mockup uses it, and `tree-accordion-library-roots` makes every tree list an accordion, so one rule holds in both columns. | D3 toggle rule; one ADDED scenario |
| Q2 | Does the open state stay when the user leaves the artist and comes back? | **Keep it for the session, per artist.** The list map already keeps each id's state and never prunes it, so this needs no code. A restart shows the defaults. | D3 lifetime; one ADDED scenario |
| Q3 | Can the keyboard toggle a header? | **Not in this change.** GUI keys follow the pointer target, and the Hero body has no focus model. The section state is window state, and the core's key router cannot reach it. A later change could add "Enter on the hovered header toggles it", to match "Enter plays the hovered track". | None if accepted |
| Q4 | Colour by list position or by an album id hash? Must it stay the same when the order changes? | **By position in the artist's full album list, and a filter does not change it.** Music has no sort control, so only the filter can change the order. The tree then counts the position over the frame's rows, not the painted rows. This changes the Shows season swatch under a filter too, and modifies "Sibling branch rows are told apart by a swatch", which `tree-accordion-library-roots` also modifies. | D1; one tree task; a third MODIFIED requirement |
| Q5 | Open the album of the playing track automatically? | **Yes, once, when the artist page first shows.** If the playing track is on one of the artist's albums, the defaults open that album's section (with Q1 accordion, only that one). Later track changes do not open or close sections. | D3 defaults; one ADDED scenario |
| Q6 | Long album titles: ellipsis or wrap? | **Ellipsis on one line**, as in the mockup. The year and the state mark never shrink. | D5 only (paint, no spec text) |
| Q7 | The plain rows: does the playing row keep its whole-row fill, and does a hovered row get a fill? | **No fill on either.** The playing row keeps its playing mark and its emphasised title. A hovered row shows its hover controls only. | D6 tokens; the "playing Workspace row" sentence in the Workspace requirement |
| Q8 | A track played from the artist page plays through the rest of the artist's tracks. Does it include the tracks of closed sections? | **Yes, unchanged.** A closed section is a fold in the window, and the core's play sequence does not change. | The "tracks that the page shows" sentence |
| Q9 | Does the album Hero also lose its `# TITLE TIME` row and get plain rows? | **No.** The brief scopes the changes to the artist page, and the album Hero stays as it is. | The spec scenario "The album Hero keeps its header row" |
