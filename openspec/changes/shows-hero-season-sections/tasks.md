# Tasks

## 1. The Hero body's frame

- [x] 1.1 In `bridge/frame/hero.rs`, rename `GuiHeroBodyFrame::Tracklist`'s
  `tracks_landed` field to `sections_landed`, document it as every section
  having landed, and add `section_seed: Option<GuiSectionSeed>` (D9). Update every
  construction and match site that names the old field (`gui_core/gui_library/music/neutral.rs`,
  `window/components/hero.rs`, `window/list_states.rs`, and the fixtures that
  build the variant). Verify with `make checks PKG=mbv-gui`.
- [x] 1.2 In `gui_core/gui_library/shows_projection.rs`, replace
  `GuiShowsSeasonPill` with `GuiShowsSeasonSection` holding `season_id`, `name`,
  `episode_count`, `overview`, `art`, `episodes`, and `landed`, and make
  `GuiShowsWorkspace` hold `seasons: Vec<GuiShowsSeasonSection>` alone. Add
  `overview: Option<String>` to `GuiShowsEpisodeRow`. Verify with
  `make checks PKG=mbv-gui`; the projection call sites compile after task 2.
- [x] 1.3 In `gui_core/gui_library/shows_projection/hero.rs`, build one section
  per season from the cached detail: the Service's season name, the episode
  count from the landed list else the listed count, the season's overview, its
  thumb from `artwork::rows::emby_row_source`, its episodes, and `landed` from
  `App::series_season_landed`. Delete `shows_selected_season` and the stored
  season selection's reads. Verify with `make checks PKG=mbv-gui`.

## 2. The body's rows

- [x] 2.1 In `shows_projection/neutral/hero.rs`, mint
  `GuiHeroBodyFrame::Tracklist` for a series Hero: per season one expandable
  `Heading` row keyed `shows-season:{season_id}` carrying the season's name, its
  episode-count subtitle, its overview as `description`, its thumb as `art`, and
  Play, Enqueue, and Shuffle in `hover_actions`, then the season's episode
  `Leaf` rows keyed by the bare episode id with the name, the runtime as
  `trailing`, the overview as `description`, and the play state. Verify with
  `make checks PKG=mbv-gui` and read the frame in a `gui_library_tv` fixture
  run.
- [ ] 2.2 Delete `body_header`, `seasons_choice`, `SEASON_HEADING`,
  `SEASONS_CHOICE_ID`, and `shows_meta`'s selected-season episode entry, and
  drop `GuiChoiceFrame.heading` with every construction site and the
  `LibraryDropdown` heading. Verify with `make checks PKG=mbv-gui`.

## 3. The acts

- [x] 3.1 In `shows_projection/resolve.rs`, make `action_target` return the
  picked series id, resolve `GuiListAct::RowAction` on a season header key to
  that season's id, and delete the seasons `Choose` arm. Verify with
  `make checks PKG=mbv-gui` and the existing `shows_resolve` fixture run.
- [ ] 3.2 In `gui_core/gui_library/tv.rs`, delete `season_id`,
  `gui_tv_select_season`, and the reset on a series pick. Resolve a tree season
  press to a command that carries the series id and the season id: it selects
  that series, keeps the season row highlighted, and stores the section seed with
  the next press number (D9). Verify with `make checks PKG=mbv-gui`.

## 4. Every season's episodes

- [x] 4.1 In `gui_core/gui_library/ensure.rs`, make `ensure_dependents` start
  `App::fetch_series_season_episodes` for the first season whose list has not
  landed and is not in flight, one season per pass, and report
  `GuiStepOutcome::LoadStarted`. Set `sections_landed` from
  `App::series_season_landed` across every season. Verify with
  `make checks PKG=mbv-gui` and a `gui_library_tv` fixture that lands two of
  three seasons.

## 5. The tree's season seed

- [ ] 5.1 In `window/list_states.rs`, add `section_seed_seen: Option<u64>` and
  `apply_section_seed(id, seed)`: apply a seed whose press number differs from
  the seen one through `mirror`, and record the number.
- [ ] 5.2 In `window/components/hero.rs`, apply the body's `section_seed` in the
  same effect that seeds the default section, ahead of the default and without
  waiting for `sections_landed`. In the core, put the stored seed on the body of
  its own series only, and never change it in a build. Verify both with
  `make checks PKG=mbv-gui` and `make test PKG=mbv-gui`.

## 6. The window's season body

- [ ] 6.1 In `window/components/list/workspace/`, add `WorkspaceLook::Seasons`
  with the root mark `data-workspace-seasons` and the `Tracklist` look's tokens,
  mount it from `hero/frame.rs` for `GuiHeroBodyFrame::Tracklist`, and give its
  `Leaf` role the detailed row's height in `heights.rs`. Verify with
  `make checks PKG=mbv-gui` and `make gui-css`.
- [ ] 6.2 Rename `workspace/album_header.rs` to `workspace/section_header.rs`
  and its `AlbumSection` cell to `Section`; paint the season's open block — its
  image, overview, and facts — outside the header's press button, add the block's
  height through the row's `extra_height` while open, paint `paint.actions` at
  the row's trailing end, and keep the album header's year line unchanged.
  Verify with `make checks PKG=mbv-gui` and the existing artist-page paint
  fixtures.
- [ ] 6.3 Add `workspace/episode_row.rs` for the `Seasons` look's leaves: the
  episode's name, its trailing runtime, its description cut to two lines, the
  playing mark, the shared `RowPlay` marks, the hover controls, and the
  double-click play. Verify with `make checks PKG=mbv-gui` and
  `make test PKG=mbv-gui`.

## 7. The keys

- [ ] 7.1 Delete the Left and Right season step from
  `window/components/list/library/keys.rs`, keeping every other body key rule
  unchanged. Verify with `make checks PKG=mbv-gui` and
  `make test PKG=mbv-gui`.

## 8. Docs and gates

- [ ] 8.1 Update `docs/architecture/gui-client.md`: the series Hero's band, the
  season header's block and actions, the detailed episode row, the series-wide
  Hero actions, the season seed, and the removed season dropdown. Verify with
  `make docs-links`.
- [ ] 8.2 Run `make format`, `make checks PKG=mbv-gui`, `make test PKG=mbv-gui`,
  `make gui-css`, `make docs-links`, and `make check-code-file-lines`; fix every
  failure.

## Workflow follow-up

- Sync the `gui-client` delta into `openspec/specs/gui-client/spec.md` and
  update the `## Related` section of the pages it links, at archive time only.
- Live-check the season body in the real window: a series' headers, the open
  season's block, a season's own Play, and the tree's season press.
