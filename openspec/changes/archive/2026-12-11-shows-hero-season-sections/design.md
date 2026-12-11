# Design

## Context

The artist page landed its grouped body as `artist-page-album-sections`. TV maps
onto it member for member, so this design reuses that machinery and names only
what TV adds. The current state that shapes the approach:

- **Core frame.** `gui_core/gui_library/shows_projection/hero.rs::gui_shows_workspace`
  reads the series detail and the stored season selection
  (`shows_selected_season`) and mints `GuiShowsWorkspace { seasons: Vec<GuiShowsSeasonPill>,
  selected_season, episodes }` — one season's episodes. `neutral/hero.rs::hero_body`
  mints `GuiHeroBodyFrame::Workspace` with `body_header`'s one seasons
  `GuiChoiceFrame`, and `shows_meta` adds the selected season's episode count to
  the meta line.
- **Actions.** `shows_projection/resolve.rs::action_target` returns
  `workspace.selected_season`, so the Hero's Play, Shuffle, and Enqueue act on
  the selected season. `resolve.rs` resolves the body's `Choose` act to
  `ShowsSelectSeason`.
- **Loads.** `gui_core/gui_library/ensure.rs::ensure_dependents` calls
  `App::fetch_series_season_episodes` for the selected season only. The tree's
  own open seasons load through `shows_open_loads.rs`.
- **Selection state.** `gui_core/gui_library/tv.rs` holds `season_id` per
  library, `gui_tv_select_season` writes it and starts the fetch, and a series
  pick resets it. `window/components/list/library/keys.rs` steps the body's one
  radio choice with Left and Right.
- **Window.** The Workspace level already has both looks (`Table`,
  `Tracklist`), the fold (`workspace/sections.rs::fold_sections`), the section
  header painter (`workspace/album_header.rs`), the accordion state
  (`ListState.sections`), the seed (`seed_sections`, `default_section`,
  `sections_decidable`), and the shared swatch colour
  (`window/swatch.rs::swatch_var`). The list base carries a row's
  `extra_height` (`RowHeights::of` adds it), and the shared host already builds
  hover controls for an expandable `Heading` row and hands them to the level's
  painter (`list/host.rs`, `paint.actions`).
- **Working tree.** Uncommitted work from the previous request adds a static
  `GuiChoiceFrame.heading`, `GuiShowsSeasonPill.number`, and number-only season
  labels. This change removes all three; nothing else of that work changes.

## Goals / Non-Goals

**Goals:**

- A Shows series Hero body that shows every season, over its episodes, with one
  selected season, exactly as the artist page shows albums over tracks.
- Series-wide Hero actions, and per-season actions on each season header.
- A detailed episode list for the selected season.
- Every season's episodes loaded without a press.

**Non-Goals:**

- No change to the Shows All tree's rows, open nodes, swatch rule, or in-view
  loads.
- No change to the New, Upcoming, Favourites, or episode Heroes.
- No saved selection across a restart.
- No TUI change, and no new dependency.

## Decisions

### D1. The series body is the existing `Tracklist` body

`GuiHeroBodyFrame::Tracklist { list, tracks_landed }` becomes
`Tracklist { list, sections_landed }`: the same variant carries a Music Hero's
grouped bodies and the Shows series body, because the window treats them the
same (an accordion over sections). The field is renamed because the fact is
"every section's rows have landed", not "tracks". The rename touches
`bridge/frame/hero.rs`, `music/neutral.rs::tracks_landed`,
`window/components/hero.rs`, `window/list_states.rs::sections_decidable`, and
the fixtures that build either variant.

`shows_projection/neutral/hero.rs::hero_body` mints `Tracklist` for a series
Hero and `None` for an episode Hero, and `window/components/hero/frame.rs` maps
it to the new `WorkspaceLook::Seasons`.

*Alternative: a new `GuiHeroBodyFrame::Seasons` variant.* Rejected: the window
would branch on the same three arms twice for no differing rule.

### D2. The core's Shows workspace holds one section per season

`gui_shows_workspace` reads the whole series detail:

```rust
pub struct GuiShowsWorkspace {
    pub seasons: Vec<GuiShowsSeasonSection>,
}

pub struct GuiShowsSeasonSection {
    pub season_id: String,
    pub name: String,
    pub episode_count: Option<usize>,
    pub overview: Option<String>,
    pub art: Option<GuiRowThumbFrame>,
    pub episodes: Vec<GuiShowsEpisodeRow>,
    /// Whether this season's episode list has landed, even when it holds none.
    pub landed: bool,
}
```

`GuiShowsSeasonPill`, `selected_season`, and `shows_selected_season` go. The
season's `art` comes from `artwork::rows::emby_row_source(season)` through the
same thumb builder the tree's season rows use. The season's `name` is the
Service's own name (`Season 1`, `Specials`), which is what the header paints
now that no static `Season` label leads the band.

`GuiShowsEpisodeRow` gains `overview: Option<String>` for the detailed row. Its
`number` stays (the tree's episode rows read it), and its `duration` string
stays the trailing value.

*Alternative: carry a raw `EmbyItem` per season.* Rejected: the frame carries
what the window paints, and a raw item would widen the channel for facts no row
reads.

### D3. The body's rows are one heading per season and the season's episodes

`neutral/hero.rs::hero_body` builds, per season in the detail's order:

1. One expandable `Heading` row, key `shows-season:{season_id}`, with
   `cells.title` = the season's name, `cells.subtitle` = the episode count while
   the Service or a landed list names one, `description` = the season's
   overview, `art` = the season's thumb, and `hover_actions` = Play, Enqueue,
   and Shuffle.
2. The season's episode `Leaf` rows, keyed by the bare episode id, with
   `cells.title` = the episode's name, `cells.trailing` = its runtime,
   `description` = its overview, and `play` = its state.

The body keeps no `choices`, `sort`, `layout`, `filter`, or `refresh`, as
today. A season whose list has not landed paints its heading and no rows.

### D4. The window adds a third look and reuses the accordion

`WorkspaceLook::Seasons` marks its root `data-workspace-seasons` and reads the
`Tracklist` look's tokens (no card, no stripe, no playing fill). The fold
(`fold_sections`), the seed (`seed_sections`, `default_section`,
`sections_decidable`), and `ListState.sections` are used unchanged: the
selected season is the open section, one at a time.

The season header's position among the body's headings feeds `swatch_var`
exactly as the artist page's album headers do, so a season's header colour
matches that season's Branch swatch in the Shows All tree.

*Alternative: a separate selection fact beside the open section.* Rejected by
decision D of the proposal: the selected season and the open section are one
fact, or a header would paint two states that can disagree.

### D5. The section header painter serves both bodies, and the season block rides it

`workspace/album_header.rs` becomes `workspace/section_header.rs`; its
`AlbumSection` cell becomes `Section`. It paints:

- The title line: the section's name, then the subtitle while one exists (a
  release year for an album, an episode count for a season), then the state
  mark. Both bodies keep the same face, weight, gap, and pressed-open rule.
- For a season only: while the section is open, a block under the title line
  holding the season's image and its overview. The block is inside
  the row's box and outside the header's press button, so a press on it changes
  nothing.
- The row's actions (`paint.actions`, built by the shared host from the frame's
  `hover_actions`) at the row's trailing end. An album header carries no
  actions, so the shared part paints nothing there.

The open block's height is added through the row's `extra_height` on an open
season header: the level sets the block's height on that one row, so the closed
headers keep their 28 px pitch and the virtual window, the scroll extent, and
the drag source account for the open row's real height. The overview wraps to
the block's text column, and the shared wrapped cut ends it in `…` after the
five lines the column holds, with a `max-height` at that cut and hidden overflow
clipping the frames before the box reports its width, so a long overview never
grows the row.

*Alternative: a second row per season for the block.* Rejected: the fold drops
`Leaf` rows only, so a block row would need its own role, its own height, and a
second key for one piece of paint; `extra_height` already carries it.

### D6. The detailed episode row is its own painter

`workspace/row.rs` keeps the `Table` and `Tracklist` looks. The `Seasons` look
paints its leaves through a new `workspace/episode_row.rs`:

- One title line: the episode's name, its trailing runtime, and the playing
  mark while it plays.
- The episode's description under it, wrapped and cut to two lines and ending
  in `…` at the box's own width: a fixed line height, and a `max-height` at two
  lines with hidden overflow clipping the frames before the box reports its
  width; no description paints one line, and the row's height is the same
  either way.
- The played mark and the resume percent come from the shared `RowPlay` parts,
  as every other row's do.
- The hover Play and Enqueue controls, the double-click play, and the row's
  drag source are the base list's, unchanged.

The level's `RowHeights` gains the detailed row's height for the `Leaf` role on
this look only, so the artist page's plain rows keep their 38 px.

### D7. The Hero acts on the series, and each season header acts on its season

`resolve.rs::action_target` returns the Hero's picked series id (the projection's
`selected`) instead of `workspace.selected_season`; the shared folder paths
already expand a series into every episode, which the tree's series hover
controls use today.

A season header's press on Play, Enqueue, or Shuffle arrives as
`GuiListAct::RowAction(header_key, action)`; `body_row_action` resolves the
header key to its season id inside the carried workspace, then runs the
existing collection paths (the tree's season rows take the same three).

*Alternative: give the Hero's buttons a mode that follows the selected season.*
Rejected by decision A of the proposal: the Hero's buttons are series-wide.

### D8. Every season's episodes load through the bounded in-view loader

The shown series' seasons load through the Shows in-view loader
(`gui_core/gui_library/shows_open_loads.rs`, `SHOWS_OPEN_LOAD_LIMIT`), the one
the tree's open rows already use. Its pump starts the seasons of the series the
Hero shows beside the seasons of the open rows, in one budget of four loads at a
time: a series fills in a few seasons at a time, the rest wait their turn, and
each season's landing starts the next waiting one through
`ClientLibraryEffect::SeriesContentChanged`. The seasons need no in-view report,
because the core's own selection and cached detail name them, so a Hero that
paints while the Shows tree reports nothing — a Favourites view, a tree with
every row closed — loads them too. `sections_landed` is true when the cached
detail holds an episode list for each of the series' seasons, so a season that
landed with no episode counts as arrived.

The pump runs on the triggers the loader already had — each report, each series
or season landing, the Shows open, and a series pick — and never on a frame
pass, so a sustained outage retries nothing. A failed season counts as not
arrived rather than as landed: the one season fetch sends
`SeriesEvent::SeasonEpisodesLoadFailed` and caches no empty list, so no path can
store a failure as a season the view paints, and the next trigger asks again.

*Alternative: keep a per-pass ladder, one season per pass, as `ensure_root` opens
one member library per pass.* Rejected: the pass runs on every frame and never
waits for a landing, so a long series starts a request per frame — a burst, not a
queue — and a failed season is only retried by whichever path cached it.

### D9. A pressed tree season row shows its series and opens that season

The tree's season press selects and displays, as any row press does: the Hero
shows the season's series, with that season's section open. The press's command
carries the series id and the season id, so a season of a series the Hero does
not show works too. The pressed season row stays the tree's highlighted row.

With no core season selection, the frame carries a seed.
`GuiHeroBodyFrame::Tracklist` gains `section_seed: Option<GuiSectionSeed>`,
where `GuiSectionSeed { key: GuiRowKey, press: u64 }` is the season's header key
and a press number. The core stores the series, the season, and the number per
Shows library, increases the number on each tree season press, and puts the seed
on the body of that series only. A build never changes or clears it: the Library
section sends a frame only when it differs from the last one, so a one-frame
pulse cannot be relied on.

`ListState` gains `section_seed_seen: Option<u64>`. The window applies a seed
whose key a heading row of the body's frame still carries — a season the detail
no longer names seeds nothing (PR #1129 review) — and whose press number differs
from `seen`, and records the number, so a later frame with the same seed changes
nothing, and a second press on the same season opens it again. The seed write
goes through `ListStates::mirror`, as the default seed does, and runs before the
default seed without waiting for `sections_landed`.

*Alternative: keep the core's stored season selection for this one path.*
Rejected: two sources for the open section can disagree, and the accordion is
window state by the artist page's rule.

### D10. Removals

- `GuiChoiceFrame.heading`, `LibraryDropdownProps.heading`, the
  `data-library-choice-heading` span, and the dashed `align_end` override in
  `workspace/header.rs`: the band carries no dropdown.
- `GuiShowsSeasonPill`, `SEASONS_CHOICE_ID`, `SEASON_HEADING`,
  `seasons_choice`, `body_header`, and the body's `Choose` resolution.
- `GuiClientState.tv_shows`'s `season_id` and
  `GuiCore::gui_tv_select_season`, with the reset on a series pick. The tree's
  season press resolves to the seed instead.
- The Left and Right season step in `window/components/list/library/keys.rs`.
- `shows_meta`'s selected-season episode count entry: the open season's header
  carries the count.

### D11. Dependencies

No crate is added or upgraded. The work uses the pinned `dioxus-native`
`=0.8.0-alpha.4`, `blitz-*` `=0.3.0-beta.6`, and `parley` `=0.13.0` already in
the tree; no new feature flag.

## Risks / Trade-offs

- [A long series costs one episode request per season.] → The ladder starts one
  per pass, never a burst, and a cached season is skipped. A 20-season series
  fills over 20 passes, and each section paints as it lands.
- [The open season's block has a fixed height, so a long overview is cut.] →
  `TruncateLines` keeps the row's height honest, and the block's height is one
  constant the level owns.
- [The season header row grows while open, which the virtual window must
  account for.] → `extra_height` is read by `RowHeights::of`, which the window,
  the scroll extent, and the drag source all share.
- [The stored seed rides every later frame of its series.] → The window records
  the applied press number, so one press opens one section once.
- [`ensure_dependents` now waits on a fact the core computes per pass.] → The
  ladder's existing `SeriesContentChanged` effect already re-runs it; no timer
  and no polling is added.

## Migration Plan

No saved data changes. `ListState.sections` keeps its shape and its session
lifetime, the new `section_seed_seen` defaults to `None`, and the season
selection the core held was session state, so a restart lands on the defaults.
Rollback is a revert.

## Decisions taken

| # | Question | Decision |
| --- | --- | --- |
| A | Where a season's own actions live | Hover Play, Shuffle, and Enqueue on the season header row (D7) |
| B | The detailed episode list | The selected season's open section paints it, in one surface (D4, D6) |
| C | The detailed row's facts | The episode's title, its runtime, and its description, cut to two lines (D6) |
| D | Selection scope | One selected season per series, kept for the session; selected and open are one fact (D4) |
| E | The season's art | The season's own image heads the selected season's block (D5) |
| F | Played marks on detailed rows | Kept: the played mark and the resume percent come from the shared parts (D6) |
| G | A tree season row press | It shows the series and opens that season's section (D9) |
| H | The Hero's own buttons | Series-wide (D7) |
