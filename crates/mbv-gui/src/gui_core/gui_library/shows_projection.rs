//! The GUI Library's Shows projection: one tree for each Shows destination.
//! Its top-level rows are one row for each series letter, and the summary panel
//! above it carries the Recent, Upcoming, and Favourites categories (change
//! `library-summary-panel` design D4). The selected series or episode gives the
//! Hero. A series' Hero is the Primary poster, the series facts, and one
//! Workspace section per season over that season's episodes. The row and sort
//! rules are the TUI's: series by `SortName`, seasons by `SortName`, episodes by
//! `IndexNumber`.
//!
//! `items` holds the series roots the destination presents and the item a play
//! or select command names: the catalog reads the projection, the Hero's
//! default, and the load gates share.

pub(super) mod hero;
pub(crate) mod items;
pub(crate) mod keys;
pub(super) mod neutral;
pub(super) mod resolve;

pub use self::keys::{GuiShowsLetterGroup, GuiShowsSection};

use mbv_emby_model::{EmbyItem, TICKS_PER_SECOND};
use mbv_queue::QueueItem;
use mbv_ui_model::browse::SeriesDetail;
use mbv_ui_model::media_list::MediaSemanticState;
use mbv_ui_model::ui_util::{
    description_line, fmt_duration_short, premiere_number_label, row_date,
};

use self::items::{
    GuiShowsSubject, shows_list_loading, shows_recent_items, shows_root_series, shows_subject,
};
use super::GuiLibraryArtwork;
use super::artwork::{GuiRowArt, GuiRowMediaKind, emby_row_source, row_art, upcoming_row_source};
use super::collection::{GuiCollectionTarget, GuiCollections};
use super::hero_facts::GuiHeroFacts;
use super::home::GuiArtShape;
use super::list_layout::GuiListLayout;
use super::list_sort::gui_title_sort_key;
use super::projection::sort_letter;
use super::summary;
use super::tabs::GuiDestinationKind;
use crate::bridge::frame::hero::GuiSectionSeed;
use crate::gui_core::GuiCore;
use mbv_ui_model::sort_filter::effective_sort_str;

/// One episode or premiere row of the summary panel's Recent, Upcoming, or
/// Favourites tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiShowsRow {
    /// The stable Service id: an episode's item id or a premiere's stable key.
    pub id: String,
    /// The primary label: the show's name.
    pub title: String,
    /// The secondary label: the episode's own title.
    pub subtitle: Option<String>,
    /// The row's date as `day month` text; a favourite row carries none.
    pub date: Option<String>,
    /// The row's date added as `day month` text, the card's line under its art
    /// (`row_date` over the episode's `DateCreated`): every episode row carries
    /// its own, a favourite row included, and a premiere carries none, because
    /// a premiere has no date added.
    pub date_added: Option<String>,
    /// The played or resume state the panel's row paints and its Hide played
    /// toggle reads. A premiere holds none, so its state is never shown.
    pub state: MediaSemanticState,
    /// The row's art (gui-delineated-rows design D4).
    pub art: GuiRowArt,
    /// The media kind the row shows when it has no image (design D4).
    pub media: GuiRowMediaKind,
}

/// One series node of the tree (design D14): the series row, its
/// sort letter, and the seasons the cached detail holds. The tree is the
/// Music tree's shape (artists → albums → tracks), with the TUI's node kinds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiShowsSeries {
    /// The series' stable Service id: the select command names it, and it
    /// keys the detail cache.
    pub id: String,
    /// The series' display name, the row's label.
    pub title: String,
    /// The letter section that holds this row.
    pub sort_letter: char,
    /// Whether the node opens: a series whose detail has not landed counts as
    /// expandable (the TUI's optimistic flag, corrected when the detail
    /// lands), and a landed detail is expandable exactly when it holds a
    /// season.
    pub expandable: bool,
    /// The series' seasons in the detail's order; empty while the detail has
    /// not landed.
    pub seasons: Vec<GuiShowsSeasonNode>,
    /// How many seasons the series row says it holds: the landed detail's, else
    /// the count the series listing gave; `None` while neither is known.
    pub season_count: Option<usize>,
    /// The played or resume state the summary panel's Favourites row paints and
    /// its Hide played toggle reads. The letter tree paints no series state.
    pub state: MediaSemanticState,
    /// The row's art (gui-delineated-rows design D4).
    pub art: GuiRowArt,
    /// The media kind the row shows when it has no image (design D4).
    pub media: GuiRowMediaKind,
}

/// One season node under a series (design D14): the season row and its
/// episodes, or `None` while that season's episode load has not landed — the
/// Music album node's rule for an uncached tracklist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiShowsSeasonNode {
    /// The season's stable Service id.
    pub id: String,
    /// The season's display name.
    pub name: String,
    /// The season's episodes in their fetch order; `None` until the load
    /// lands.
    pub episodes: Option<Vec<GuiShowsEpisodeRow>>,
    /// How many episodes the season row says it holds: the landed list's
    /// length, else the count the season listing gave; `None` while neither is
    /// known.
    pub episode_count: Option<usize>,
}

/// One season section of a series' Hero (change `shows-hero-season-sections`
/// design D2): the Service's season, the facts its section header paints, and
/// the season's episodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiShowsSeasonSection {
    /// The season's stable Service id: the section header's key carries it.
    pub season_id: String,
    /// The Service's own season name (`Season 1`, `Specials`), which the
    /// section header paints.
    pub name: String,
    /// How many episodes the season holds: the landed list's length, else the
    /// count the season listing gave; `None` while neither is known.
    pub episode_count: Option<usize>,
    /// The season's cleaned overview text, when its payload carries one.
    pub overview: Option<String>,
    /// The season's episodes in their fetch order (the season fetch's
    /// `IndexNumber` ascending); `None` until that fetch lands.
    pub episodes: Option<Vec<GuiShowsEpisodeRow>>,
}

/// One episode row of a season (design D12, change `shows-hero-season-sections`
/// design D2): the number the tree paints, the name, the runtime, the overview
/// the Hero's detailed row paints, and the played/progress state the TUI's
/// episode rows paint (`crates/mbv-components/src/tv_content/episode_rows.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiShowsEpisodeRow {
    /// The episode's stable Service id: a play, play-next, or add command
    /// carries it.
    pub episode_id: String,
    /// The number the tree's row paints: the Service's index number, or the
    /// episode's position when it holds none.
    pub number: i64,
    /// The episode's display name.
    pub name: String,
    /// The episode's runtime, `M:SS` or `H:MM:SS`; empty when the Service
    /// holds none.
    pub duration: String,
    /// The episode's cleaned overview text, when its payload carries one: the
    /// Hero's detailed row paints it as the row's description.
    pub overview: Option<String>,
    /// The played/progress state, the shared media-list semantic state's
    /// arms.
    pub state: MediaSemanticState,
}

/// A series Hero's Workspace (change `shows-hero-season-sections` design D2):
/// one section per season of the cached detail, in the detail's order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiShowsWorkspace {
    /// The season sections in the detail's order.
    pub seasons: Vec<GuiShowsSeasonSection>,
    /// The section a tree season press asked the window to open (design D9):
    /// the pressed season's header key and the press number that minted it, on
    /// the pressed series' body alone. A build never changes or clears it, so
    /// every later frame of the series carries the same seed, and the window's
    /// own press number tells one press from the next.
    pub section_seed: Option<GuiSectionSeed>,
}

/// The Hero's facts for the selected series (design D12, D8;
/// gui-hero-design-polish design D1): the item's facts as the D1 builders
/// split them, the series' `Primary` poster, and the series Hero's
/// Workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiShowsHero {
    /// The hero's title.
    pub title: String,
    /// The name of the largest unit the item belongs to (the invariant 30 header
    /// title rule): the show, the feed, or the series. `None` when the item is
    /// its own largest unit. A series is its own largest unit; a New list's
    /// flat episode fills the series name from the split title.
    pub parent: Option<String>,
    /// The item's facts (gui-hero-design-polish design D1): the header
    /// band's pills and the detail block's labelled rows, each in paint
    /// order.
    pub facts: GuiHeroFacts,
    /// The cleaned overview text, when the item's payload carries one.
    pub overview: Option<String>,
    /// The artwork box the Hero reserves: the series' declared portrait arm,
    /// re-armed by the fetched image's own aspect.
    pub art_shape: GuiArtShape,
    /// The Hero's artwork, fetched through the image cache at the `Primary`
    /// chain. `None` when the item declares no image source; the window content
    /// paints its own placeholder there.
    pub art: Option<GuiLibraryArtwork>,
    /// The series Hero's Workspace; `None` while the selected series' detail
    /// has not landed.
    pub workspace: Option<GuiShowsWorkspace>,
    /// The heart control's facts (emby-favourites design D10): the item's id
    /// and favourite state, present exactly when the item supports
    /// favourites. `None` for an item whose type never favourites, which
    /// paints no heart in place of a disabled one.
    pub heart: Option<super::emby_projection::GuiHeroHeart>,
}

/// The Shows projection the GUI Library panel paints: the tree's sections, the
/// pick, and its Hero.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiShowsProjection {
    /// Whether the series list has not landed yet.
    pub loading: bool,
    /// The Recent section's episodes, newest first.
    pub recent: Vec<GuiShowsRow>,
    /// The Upcoming section's premieres, soonest first. Display-only.
    pub upcoming: Vec<GuiShowsRow>,
    /// The Favourites section's series, in title order.
    pub favourite_series: Vec<GuiShowsSeries>,
    /// The Favourites section's episodes, in show and episode order.
    pub favourite_episodes: Vec<GuiShowsRow>,
    /// The series the letter sections hold.
    pub series: Vec<GuiShowsSeries>,
    /// The section the list opens one time: the one the user left open.
    /// `None` while no section shows open, which the tree does by default and
    /// which the user leaves by closing every section.
    pub open_section: Option<GuiShowsSection>,
    /// The row the list fills: the subject's own row, and no row while the
    /// destination holds no subject — the stored pick is what fills it, so a
    /// pick the list hides fills nothing (`Pick::resolve`).
    pub picked_row: Option<String>,
    /// The Hero's item: a series id or an episode id. `None` while the
    /// destination holds neither.
    pub selected: Option<String>,
    /// The episode highlighted inside the Series Hero's season workspace when
    /// a "Find in Library" landed on a specific episode.
    pub picked_episode: Option<String>,
    /// The selected item's Hero facts; `None` while nothing is selected.
    pub hero: Option<GuiShowsHero>,
    /// The Emby episode playing at the playhead (design D6), by its stable
    /// Service id: the Workspace row whose id equals it is the playing row.
    /// `None` while no episode plays or the item at the playhead is not one.
    pub playing_episode_id: Option<String>,
    /// The member-library selector (change `aggregate-libraries` design D4),
    /// which an aggregate destination carries and a single library does not.
    pub collections: Option<GuiCollections>,
}

impl GuiCore {
    /// The active destination's Shows library index (design D12): the
    /// destination whose Shows content the GUI Library panel paints. `None`
    /// for every other destination, which presents no Shows section.
    #[must_use]
    pub fn gui_shows_destination(&self) -> Option<usize> {
        match super::tabs::active_destination(&self.app) {
            Some(GuiDestinationKind::Shows { lib_idx }) => Some(lib_idx),
            _ => None,
        }
    }

    /// The Shows projection the GUI Library panel paints. A `lib_idx` that
    /// names no Shows library projects the empty projection.
    #[must_use]
    pub fn gui_shows_projection(&mut self, lib_idx: usize) -> GuiShowsProjection {
        if !super::tv::tv_library(&self.app, lib_idx) {
            return GuiShowsProjection::default();
        }
        let subject = shows_subject(&self.app, &self.gui, lib_idx);
        let picked_episode = match &subject {
            Some(GuiShowsSubject::Series { .. }) => self
                .gui
                .tv_shows
                .get(&lib_idx)
                .and_then(|sel| sel.episode_id.clone()),
            _ => None,
        };
        let (picked_row, selected, hero) = match subject {
            Some(GuiShowsSubject::Series { id, row }) => {
                let hero = self.shows_hero(lib_idx, &id);
                (Some(row), Some(id), hero)
            }
            Some(GuiShowsSubject::Episode { id, row }) => {
                let hero = items::shows_item(&self.app, &self.gui, lib_idx, &id)
                    .map(|item| super::shows::shows_flat_hero(&mut self.app, &item));
                (Some(row), Some(id), hero)
            }
            None => (None, None, None),
        };
        // The summary panel's rows read their art at the layout its stored mode
        // names (change `library-summary-panel` design D5), so a card's read and
        // the panel's in-view fetch address one image cache key. The letter
        // tree below the panel stays Compact.
        let layout = super::launch::destinations::destination_identity(
            &self.app,
            GuiDestinationKind::Shows { lib_idx },
        )
        .and_then(|identity| summary::row_layout(summary::state(&self.gui, &identity)));
        let (favourite_series, favourite_episodes) = self.gui_shows_favourites(lib_idx, layout);
        let projection = GuiShowsProjection {
            loading: shows_list_loading(&self.app, &self.gui, lib_idx),
            recent: self.gui_shows_recent(lib_idx, layout),
            upcoming: self.gui_shows_upcoming_rows(lib_idx, layout),
            favourite_series,
            favourite_episodes,
            series: self.gui_shows_series_tree(lib_idx),
            // The tree opens no section of its own, so a destination the user
            // never opened a section on shows every one closed.
            open_section: self
                .gui
                .shows_open_sections
                .get(&lib_idx)
                .copied()
                .flatten(),
            picked_row,
            selected,
            picked_episode,
            hero,
            playing_episode_id: crate::gui_core::gui_library::marks::playing_episode_id(&self.app),
            collections: self.shows_member_selector(lib_idx),
        };
        self.warm_shows_hero_neighbours(lib_idx, &projection);
        projection
    }

    /// The member selector an aggregate destination's list carries (change
    /// `aggregate-libraries` design D4). `None` for a single library.
    fn shows_member_selector(&self, lib_idx: usize) -> Option<GuiCollections> {
        super::emby_aggregate::is_member_aggregate(&self.app, lib_idx).then(|| {
            super::collection_command::collections(
                &self.app,
                &self.gui,
                GuiCollectionTarget::EmbyLibraries(lib_idx),
            )
        })
    }

    /// The Recent section's rows: the merged latest episodes from the last
    /// seven days, newest first.
    fn gui_shows_recent(&self, lib_idx: usize, layout: Option<GuiListLayout>) -> Vec<GuiShowsRow> {
        shows_recent_items(&self.app, &self.gui, lib_idx)
            .into_iter()
            .map(|episode| {
                let secs = mbv_ui_model::home_latest::emby_date_added_secs(episode);
                self.shows_episode_item_row(episode, row_date(secs), layout)
            })
            .collect()
    }

    /// One episode row of the summary panel: the split show and episode title.
    fn shows_episode_item_row(
        &self,
        episode: &EmbyItem,
        date: Option<String>,
        layout: Option<GuiListLayout>,
    ) -> GuiShowsRow {
        let parts = QueueItem::Emby(Box::new(episode.clone())).playback_title_parts(None);
        let (title, subtitle) = match &parts.context {
            Some(context) => (context.text.clone(), Some(parts.title.text.clone())),
            None => (parts.title.text.clone(), None),
        };
        GuiShowsRow {
            id: episode.id.clone(),
            title,
            subtitle,
            date,
            date_added: row_date(mbv_ui_model::home_latest::emby_date_added_secs(episode)),
            state: MediaSemanticState::from_emby(episode),
            art: row_art(&self.app, layout, emby_row_source(episode).as_ref()),
            media: GuiRowMediaKind::Video,
        }
    }

    /// The Favourites tab: the library's favourite series in title order, then
    /// its favourite episodes in show and episode order. A favourite that is
    /// neither shows nowhere, as Emby's own TV Favorites tab does.
    fn gui_shows_favourites(
        &self,
        lib_idx: usize,
        layout: Option<GuiListLayout>,
    ) -> (Vec<GuiShowsSeries>, Vec<GuiShowsRow>) {
        let items = self
            .app
            .emby_library_id(lib_idx)
            .and_then(|library_id| self.gui.favourites.get(library_id))
            .map_or(&[][..], |request| request.items());
        let mut series: Vec<&EmbyItem> = items
            .iter()
            .filter(|item| item.item_type == "Series")
            .collect();
        series.sort_by_cached_key(|item| {
            (
                gui_title_sort_key(effective_sort_str(item)),
                item.id.clone(),
            )
        });
        let mut episodes: Vec<&EmbyItem> = items
            .iter()
            .filter(|item| item.item_type == "Episode")
            .collect();
        episodes.sort_by_cached_key(|item| {
            (
                gui_title_sort_key(shows_episode_series_name(item)),
                item.parent_index_number,
                item.index_number,
                item.id.clone(),
            )
        });
        (
            series
                .into_iter()
                .map(|item| self.shows_series_node(item, layout))
                .collect(),
            episodes
                .into_iter()
                .map(|episode| self.shows_episode_item_row(episode, None, layout))
                .collect(),
        )
    }

    /// The Upcoming tab's merged rows (design D9): every TV library's
    /// premieres, soonest first, with the same labels the old Home section
    /// carried. Every row is display-only. An aggregate destination takes only
    /// its checked members' shelves, de-duplicated by premiere key (change
    /// `aggregate-libraries` design D4); a single library keeps the
    /// every-library merged list it has always shown.
    fn gui_shows_upcoming_rows(
        &self,
        lib_idx: usize,
        layout: Option<GuiListLayout>,
    ) -> Vec<GuiShowsRow> {
        let shelves = super::shows_aggregate::shelf_library_ids(&self.app, &self.gui, lib_idx);
        let mut premieres: Vec<&mbv_emby_model::UpcomingPremiere> = match shelves.as_deref() {
            Some(ids) => ids
                .iter()
                .flat_map(|library_id| self.app.tv_upcoming_rows(library_id).into_iter().flatten())
                .collect(),
            None => self.app.tv_upcoming_premieres().collect(),
        };
        premieres.sort_by_cached_key(|premiere| {
            let secs = mbv_feed::parse_pub_date_secs(&premiere.premiere_date);
            (
                secs.is_none(),
                secs.unwrap_or_default(),
                premiere.stable_key(),
            )
        });
        let mut seen = std::collections::HashSet::new();
        premieres
            .into_iter()
            .filter(|premiere| shelves.is_none() || seen.insert(premiere.stable_key()))
            .map(|premiere| {
                let secs = mbv_feed::parse_pub_date_secs(&premiere.premiere_date);
                let series =
                    super::rows_in_view::shows_series_item(&self.app, premiere.series_id.as_str());
                let art = row_art(
                    &self.app,
                    layout,
                    Some(&upcoming_row_source(premiere, series.as_ref())),
                );
                GuiShowsRow {
                    id: premiere.stable_key(),
                    title: premiere.series_name.clone(),
                    subtitle: Some(format!(
                        "{} — {}",
                        premiere_number_label(premiere),
                        premiere.title
                    )),
                    date: row_date(secs),
                    // A premiere is not in the library yet, so it carries no
                    // date added and its card paints no date line.
                    date_added: None,
                    // A premiere holds no played or resume state: the Upcoming
                    // tab is display-only (design D4).
                    state: MediaSemanticState::Ordinary,
                    art,
                    media: GuiRowMediaKind::Video,
                }
            })
            .collect()
    }

    /// The series of the letter sections (design D14): every root-level series
    /// with its cached detail's seasons, and each season's episodes when their
    /// load has landed. An aggregate destination's list is the checked members'
    /// union in one name order (change `aggregate-libraries` design D4).
    fn gui_shows_series_tree(&self, lib_idx: usize) -> Vec<GuiShowsSeries> {
        shows_root_series(&self.app, &self.gui, lib_idx)
            .into_iter()
            // The tree offers no List layout, so its rows stay Compact.
            .map(|item| self.shows_series_node(item, None))
            .collect()
    }

    /// One series node: the series row's facts and its cached subtree. A
    /// series with no cached detail paints closed and expandable, and its open
    /// asks the core to load it.
    fn shows_series_node(&self, item: &EmbyItem, layout: Option<GuiListLayout>) -> GuiShowsSeries {
        let detail = self.app.series_detail(&item.id);
        let seasons = detail
            .map(|detail| {
                detail
                    .seasons
                    .iter()
                    .map(|season| {
                        let (episodes, episode_count) = season_episodes(detail, season);
                        GuiShowsSeasonNode {
                            id: season.id.clone(),
                            name: season.name.clone(),
                            episodes,
                            episode_count,
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        GuiShowsSeries {
            id: item.id.clone(),
            title: item.name.clone(),
            sort_letter: sort_letter(effective_sort_str(item)),
            expandable: detail.is_none_or(|detail| !detail.seasons.is_empty()),
            seasons,
            season_count: detail
                .map(|detail| detail.seasons.len())
                .or_else(|| listed_child_count(item)),
            state: MediaSemanticState::from_emby(item),
            art: row_art(&self.app, layout, emby_row_source(item).as_ref()),
            media: GuiRowMediaKind::Video,
        }
    }
}

/// One season of a cached series detail: its episode rows in fetch order, `None`
/// until that list lands, and its episode count — the landed list's length, else
/// the count the season listing gave.
fn season_episodes(
    detail: &SeriesDetail,
    season: &EmbyItem,
) -> (Option<Vec<GuiShowsEpisodeRow>>, Option<usize>) {
    let episodes: Option<Vec<_>> = detail.episodes.get(&season.id).map(|episodes| {
        episodes
            .iter()
            .enumerate()
            .map(|(position, episode)| episode_row(episode, position))
            .collect()
    });
    let count = episodes
        .as_ref()
        .map(Vec::len)
        .or_else(|| listed_child_count(season));
    (episodes, count)
}

/// The child count the Service gave with a listed series or season.
fn listed_child_count(item: &EmbyItem) -> Option<usize> {
    item.child_count
        .and_then(|count| usize::try_from(count).ok())
}

/// The series name an episode row leads with: the Service's series name, else
/// the episode's own name for an item that belongs to no series.
fn shows_episode_series_name(item: &EmbyItem) -> &str {
    if item.series_name.is_empty() {
        &item.name
    } else {
        &item.series_name
    }
}

/// One episode row of a season, as the tree and the Workspace paint it
/// (design D14): the number, the name, the runtime, the overview the Hero's
/// detailed row describes, and the played/progress state the TUI's episode rows
/// carry (`crates/mbv-components/src/tv_content/episode_rows.rs`).
pub(super) fn episode_row(episode: &EmbyItem, position: usize) -> GuiShowsEpisodeRow {
    GuiShowsEpisodeRow {
        episode_id: episode.id.clone(),
        number: episode_number(episode, position),
        name: episode.name.clone(),
        duration: if episode.runtime_ticks > 0 {
            fmt_duration_short(episode.runtime_ticks / TICKS_PER_SECOND)
        } else {
            String::new()
        },
        overview: description_line(&episode.overview),
        state: MediaSemanticState::from_emby(episode),
    }
}

/// The episode number a Workspace row paints: the Service's index number, or
/// the episode's position when it holds none (the TUI's row rule).
fn episode_number(episode: &EmbyItem, position: usize) -> i64 {
    if episode.index_number > 0 {
        episode.index_number
    } else {
        i64::try_from(position)
            .unwrap_or(i64::MAX)
            .saturating_add(1)
    }
}
