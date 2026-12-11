# Proposal

## Why

The Shows series Hero's body paints one season at a time behind a dropdown, so
the reader can never see a series as what it is — every season, over its
episodes — and the season's own art never shows at all. The Music artist page
already landed the grouped body that answers this: album sections over their
tracks, one surface, one fold. TV maps onto it member for member, album to
season and track to episode, so the last competing selection control in a Hero
body goes and the two grouped pages read as one design.

## What Changes

- The series Hero's body paints every season as a section of one list: a
  header per season over that season's episode rows, folded exactly as the
  artist page's album sections fold.
- Each season header carries its own Play, Shuffle, and Enqueue controls, so a
  season is played or appended without leaving the series.
- One season is selected at a time. Selecting a season opens its section and
  closes the others, and the selected section paints that season's detailed
  episode list — each episode's title, its runtime, and its description, cut to
  two lines — with the season's own image and overview heading the section,
  and the episode count on the header's title line. The played and partly
  played marks stay as they are today.
- The Hero's own Play, Shuffle, and Enqueue act on the whole series: every
  season's episodes, in season and episode order. **BREAKING** — today they act
  on the selected season.
- The season dropdown goes, with the static `Season` heading and the
  number-only labels it carried, and so does the body's Left and Right season
  stepping. The Client core keeps no selected season for the Hero.
- The core loads every season's episodes for the shown series a few at a time,
  through the Shows in-view loader's one bound, so the body can fold with no
  round trip, and the body reports whether every season has landed so the window
  opens no section too early.
- A pressed season row in the Shows All tree shows its series in the Hero, opens
  that season's section, and closes the rest; the tree's own rows and open nodes
  do not change.

## Capabilities

### New Capabilities

None: the behaviour belongs to the existing GUI Client capability.

### Modified Capabilities

- `gui-client`: the Show series Hero's list band becomes a sectioned body with
  one header per season, its actions act on the whole series, and each season
  carries its own actions and its own detailed episode list. The shared list
  requirement loses the statement that every Workspace table but a Music
  Hero's paints a column header row, and gains the Shows body's sections.

## Impact

- The Shows projection and its hero body: `shows_projection.rs`,
  `shows_projection/hero.rs`, `shows_projection/neutral/hero.rs`,
  `shows_projection/neutral/rows.rs`, and `shows_projection/resolve.rs`, plus
  the season selection in `gui_core/gui_library/tv.rs`.
- The frame the core mints: the Hero's `Tracklist` body carries both Music
  grouped bodies and the Shows series body, and the Shows workspace type holds
  one section per season instead of one selected season's episodes.
- The GUI's load ladder: `gui_core/gui_library/ensure.rs` starts one season's
  episode load per pass instead of the selected season's alone.
- The window's Workspace level: the section header, the fold, and the section
  seed already exist for the artist page; this change adds the detailed episode
  row, the per-season actions on the header, and the season's art block.
- The GUI's list keys: the Left and Right season step in
  `window/components/list/library/keys.rs` goes.
- `docs/architecture/gui-client.md` records the body's new shape, and the
  working tree's uncommitted season-dropdown work is superseded.
