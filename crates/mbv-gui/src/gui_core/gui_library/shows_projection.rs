//! The GUI Library's Shows projection (add-gui-library-panel design D14;
//! gui-collection-dropdown design D8): the series list with its rail letters,
//! the selected series, and the Hero. A series' Hero is the Primary poster,
//! the TUI series producer's facts, its season pills, and its Workspace
//! episodes. The projection reads `App` data only, so the TUI's own
//! projections and paint do not change, and the row and sort rules are the
//! TUI's: series by `SortName`, seasons by `SortName` (the server order the
//! detail fetch requests), episodes by `IndexNumber`.

pub(super) mod hero;
pub(super) mod neutral;
pub(super) mod resolve;

/// The row key of a series node (design D6): the stable row id the tree's open
/// nodes, the rail, and a neutral act share.
#[must_use]
pub(crate) fn series_row_id(series_id: &str) -> String {
    format!("shows-series:{series_id}")
}

/// The row key of a season node: the series is part of the key, so two series
/// that share a season id cannot collide.
#[must_use]
pub(crate) fn season_row_id(series_id: &str, season_id: &str) -> String {
    format!("shows-season:{series_id}:{season_id}")
}

/// The row key of an episode leaf.
#[must_use]
pub(crate) fn episode_row_id(episode_id: &str) -> String {
    format!("shows-episode:{episode_id}")
}

use mbv_emby_model::{EmbyItem, TICKS_PER_SECOND};
use mbv_queue::{QueueItem, TvContentMode};
use mbv_ui_model::media_list::MediaSemanticState;
use mbv_ui_model::ui_util::{clean_overview, fmt_duration_short, premiere_number_label, row_date};

use super::GuiLibraryArtwork;
use super::GuiListSort;
use super::GuiListSortFrame;
use super::GuiSortTarget;
use super::artwork::{GuiRowArt, GuiRowMediaKind, emby_row_source, row_art, upcoming_row_source};
use super::collection::{GuiCollectionTarget, GuiCollections};
use super::hero_facts::GuiHeroFacts;
use super::home::GuiArtShape;
use super::library_view::GuiLibraryView;
use super::list_layout::{GuiLayoutList, list_layout};
use super::list_sort::gui_title_sort_key;
use super::projection::sort_letter;
use super::tabs::GuiDestinationKind;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;
use mbv_ui_model::sort_filter::effective_sort_str;

/// One flat row of the New or Upcoming list (gui-collection-dropdown design
/// D9): the row's stable identity, the two title lines the old Home sections
/// carried, its date, and its description. An Upcoming row is display-only: a
/// press, a play, and an enqueue name it but act on nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiShowsRow {
    /// The stable Service id: an episode's item id or a premiere's stable key.
    pub id: String,
    /// The primary label, the show's name on a flat row.
    pub title: String,
    /// The secondary label, the episode's own title.
    pub subtitle: Option<String>,
    /// The row's date, the provider date as `day month` text: the New view's
    /// `Date` column (gui-library-first-layout design D8), and the Upcoming
    /// view's trailing text, which names no column.
    pub date: Option<String>,
    /// The row's description line (design D8): the episode's overview as the
    /// shared cleaner leaves it. `None` when it cleans to nothing, which is
    /// every Upcoming row, whose premiere carries no overview.
    pub description: Option<String>,
    /// The row's rail letter (design D6): the first letter of the series name
    /// a New row shows, or `#` for a digit- or symbol-led name. `Some` exactly
    /// on a New row while the list's sort is a name sort; an Upcoming row
    /// carries none.
    pub sort_letter: Option<char>,
    /// Whether the row takes no select, play, or enqueue.
    pub display_only: bool,
    /// The row's art (gui-delineated-rows design D4).
    pub art: GuiRowArt,
    /// The media kind the row shows when it has no image (design D4).
    pub media: GuiRowMediaKind,
}

/// One series node of the All series tree (design D14): the series row, its
/// rail letter, and the seasons the cached detail holds. The tree is the
/// Music tree's shape (artists → albums → tracks), with the TUI's node kinds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiShowsSeries {
    /// The series' stable Service id: the select command names it, and it
    /// keys the detail cache.
    pub id: String,
    /// The series' display name, the row's label.
    pub title: String,
    /// The letter heading and rail letter above this row.
    pub sort_letter: char,
    /// Whether the node opens: a series whose detail has not landed counts as
    /// expandable (the TUI's optimistic flag, corrected when the detail
    /// lands), and a landed detail is expandable exactly when it holds a
    /// season.
    pub expandable: bool,
    /// The series' seasons in the detail's order; empty while the detail has
    /// not landed.
    pub seasons: Vec<GuiShowsSeasonNode>,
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
}

/// One season pill of a series' Hero (design D12): the detail's seasons in
/// their fetch order, the selected one the core's season selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiShowsSeasonPill {
    /// The season's stable Service id: the select-season command carries it.
    pub season_id: String,
    /// The pill's label.
    pub name: String,
    /// Whether this is the Workspace's selected season.
    pub selected: bool,
}

/// One episode row of the Hero's Workspace (design D12): the number, name,
/// runtime, and played/progress state the TUI's episode rows paint
/// (`crates/mbv-components/src/tv_content/episode_rows.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiShowsEpisodeRow {
    /// The episode's stable Service id: a play, play-next, or add command
    /// carries it.
    pub episode_id: String,
    /// The number the row paints: the Service's index number, or the
    /// episode's position when it holds none.
    pub number: i64,
    /// The episode's display name.
    pub name: String,
    /// The episode's runtime, `M:SS` or `H:MM:SS`; empty when the Service
    /// holds none.
    pub duration: String,
    /// The played/progress state, the shared media-list semantic state's
    /// arms.
    pub state: MediaSemanticState,
}

/// A series Hero's Workspace (design D12): the season pills and the selected
/// season's episodes. The season pills start on the first season — the core
/// never keeps a season across a series change — so the selected season is
/// the stored choice while the detail still holds it, else the first season.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiShowsWorkspace {
    /// The season pills in the detail's order.
    pub seasons: Vec<GuiShowsSeasonPill>,
    /// The selected season's id; `None` while the detail holds no season.
    pub selected_season: Option<String>,
    /// The selected season's episodes in their fetch order (the season
    /// fetch's `IndexNumber` ascending); empty while that fetch has not
    /// landed, which the projection's `workspace_loading` names.
    pub episodes: Vec<GuiShowsEpisodeRow>,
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

/// The Shows projection the GUI Library panel paints (design D12, D8): the
/// series list, the core's selected series, and its Hero.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiShowsProjection {
    /// The one active view (design D8; emby-favourites design D5): one of
    /// the destination's choices. All is the default for a library with no
    /// stored choice.
    pub view: GuiLibraryView,
    /// Whether the active list has not landed yet.
    pub loading: bool,
    /// The New or Upcoming list's flat rows in paint order (design D9); empty
    /// in All, where the `series` tree paints.
    pub rows: Vec<GuiShowsRow>,
    /// The New list's sort control (design D7): the target a press names, its
    /// active sort, and the choices the Shows library offers. `Some` only
    /// while the view is New, whose list is the one the sort orders.
    pub sort: Option<GuiListSortFrame>,
    /// Whether the selected series' detail or the selected season's episodes
    /// fetch has not landed yet. The window paints the Workspace's loading
    /// state with it.
    pub workspace_loading: bool,
    /// The All series list's tree (design D14): the series nodes with their
    /// seasons and loaded episodes; empty in the flat views.
    pub series: Vec<GuiShowsSeries>,
    /// The core's selected series (design D2, D12): the series the select
    /// command last named while the list still carries it, else the first row
    /// — the Hero default, so a series Hero paints as soon as the series list
    /// lands. `None` while the list holds no row.
    pub selected: Option<String>,
    /// The selected series' Hero facts; `None` while no series is selected.
    pub hero: Option<GuiShowsHero>,
    /// The Emby episode playing at the playhead (design D6), by its stable
    /// Service id: the Workspace row whose id equals it is the playing row.
    /// `None` while no episode plays or the item at the playhead is not one.
    pub playing_episode_id: Option<String>,
    /// The library's Favourites list (emby-favourites design D6), carried
    /// while the view is Favourites and `None` otherwise: the list the
    /// destination paints in place of the All tree, with its own rows,
    /// loading flag, pick, and Hero.
    pub favourites: Option<super::favourites::GuiFavouritesProjection>,
    /// The member-library selector (change `aggregate-libraries` design D4):
    /// the member libraries take the role a single library's groups hold, so
    /// an aggregate destination's All list carries their selector and a
    /// single library carries none. The checked set narrows the union tree to
    /// its members.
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

    /// The Shows projection the GUI Library panel paints (design D12, D8,
    /// D9): the active view's rows, the selected row, and its Hero. All paints
    /// the series tree; New and Upcoming paint the merged flat lists. A
    /// `lib_idx` that names no Shows library projects the empty projection.
    #[must_use]
    pub fn gui_shows_projection(&mut self, lib_idx: usize) -> GuiShowsProjection {
        if !super::tv::tv_library(&self.app, lib_idx) {
            return GuiShowsProjection::default();
        }
        let view = super::library_view::library_view(&self.gui, lib_idx);
        let mut sort_frame = None;
        let (series, rows, selected, hero, workspace_loading, loading, favourites) = match view {
            GuiLibraryView::All => {
                let series = self.gui_shows_series_tree(lib_idx);
                let loading = shows_list_loading(&self.app, &self.gui, lib_idx);
                let selected = shows_default_series(&self.app, &self.gui, lib_idx);
                let hero = selected
                    .as_ref()
                    .and_then(|selected| self.shows_hero(lib_idx, selected));
                let workspace_loading = selected
                    .as_ref()
                    .is_some_and(|series_id| self.shows_workspace_loading(lib_idx, series_id));
                (
                    series,
                    Vec::new(),
                    selected,
                    hero,
                    workspace_loading,
                    loading,
                    None,
                )
            }
            GuiLibraryView::New => {
                let frame = super::list_sort::list_sort_frame(
                    &self.app,
                    &self.gui,
                    GuiSortTarget::ShowsNew(lib_idx),
                );
                let rows = self.gui_shows_new_rows(lib_idx, frame.active);
                sort_frame = Some(frame);
                let selected = self
                    .gui
                    .shows_flat_selection
                    .clone()
                    .filter(|id| rows.iter().any(|row| row.id == *id))
                    .or_else(|| rows.first().map(|row| row.id.clone()));
                let hero = selected
                    .as_ref()
                    .and_then(|id| super::shows::shows_new_item(&self.app, &self.gui, lib_idx, id))
                    .map(|item| super::shows::shows_flat_hero(&mut self.app, &item));
                let loading =
                    super::shows_aggregate::shelf_new_loading(&self.app, &self.gui, lib_idx);
                (Vec::new(), rows, selected, hero, false, loading, None)
            }
            GuiLibraryView::Upcoming => {
                // An Upcoming row is display-only: the Hero keeps the series
                // the All view showed, so the detail part stays meaningful.
                let selected = shows_default_series(&self.app, &self.gui, lib_idx);
                let hero = selected
                    .as_ref()
                    .and_then(|selected| self.shows_hero(lib_idx, selected));
                (
                    Vec::new(),
                    self.gui_shows_upcoming_rows(lib_idx),
                    selected,
                    hero,
                    false,
                    false,
                    None,
                )
            }
            // The Favourites view paints the favourites list in place of the
            // All tree (emby-favourites design D6, D7): no All row, selection,
            // or Hero projects, so no All row paints as a favourite, and the
            // All stores keep what pressing All restores.
            GuiLibraryView::Favourites
            | GuiLibraryView::FavouriteShows
            | GuiLibraryView::FavouriteEpisodes => (
                Vec::new(),
                Vec::new(),
                None,
                None,
                false,
                false,
                Some(self.gui_favourites_projection(lib_idx)),
            ),
        };
        let collections = self.shows_member_selector(lib_idx, view);
        let projection = GuiShowsProjection {
            view,
            loading,
            rows,
            sort: sort_frame,
            workspace_loading,
            series,
            selected,
            hero,
            playing_episode_id: crate::gui_core::gui_library::marks::playing_episode_id(&self.app),
            favourites,
            collections,
        };
        if view == GuiLibraryView::All {
            self.warm_shows_hero_neighbours(lib_idx, &projection);
        }
        projection
    }

    /// The member selector an aggregate destination's lists carry (change
    /// `aggregate-libraries` design D4): the checked members take the role a
    /// single library's groups hold, so the list narrows to them. `None` for a
    /// single library, whose lists are the whole library. All, New, and
    /// Upcoming paint it because every one of them narrows to the checked
    /// members; a favourites view paints its own list instead.
    fn shows_member_selector(
        &self,
        lib_idx: usize,
        view: GuiLibraryView,
    ) -> Option<GuiCollections> {
        let scoped = matches!(
            view,
            GuiLibraryView::All | GuiLibraryView::New | GuiLibraryView::Upcoming
        );
        (scoped && super::emby_aggregate::is_member_aggregate(&self.app, lib_idx)).then(|| {
            super::collection_command::collections(
                &self.app,
                &self.gui,
                GuiCollectionTarget::EmbyLibraries(lib_idx),
            )
        })
    }

    /// The New list's merged flat rows (design D9, D6): every TV library's
    /// latest episodes as one list, de-duplicated by item id, in the list's
    /// sort — the series name, then the season and episode numbers under
    /// Title, else newest `date_added` first. Every order's last tie-break is
    /// the item id, and the sort runs before the de-duplication, so a
    /// duplicated item keeps the row its order puts first. The split
    /// show/episode title and the provider-date gutter are the old `Latest
    /// episodes` section's. An aggregate destination takes only its checked
    /// members' shelves (change `aggregate-libraries` design D4); a single
    /// library keeps the every-library merged list it has always shown.
    fn gui_shows_new_rows(&self, lib_idx: usize, sort: GuiListSort) -> Vec<GuiShowsRow> {
        let shelves = super::shows_aggregate::shelf_library_ids(&self.app, &self.gui, lib_idx);
        let mut items: Vec<EmbyItem> = self
            .gui
            .shows_new
            .iter()
            .filter(|(library_id, _)| {
                super::shows_aggregate::shelf_holds(shelves.as_deref(), library_id.as_str())
            })
            .flat_map(|(_, request)| request.items())
            .cloned()
            .collect();
        if sort.is_name_sort() {
            items.sort_by_cached_key(|item| {
                (
                    gui_title_sort_key(shows_new_series_name(item)),
                    item.parent_index_number,
                    item.index_number,
                    item.id.clone(),
                )
            });
        } else {
            items.sort_by(|a, b| {
                sort.compare_date(
                    mbv_ui_model::home_latest::emby_date_added_secs(a),
                    mbv_ui_model::home_latest::emby_date_added_secs(b),
                )
                .then_with(|| a.id.cmp(&b.id))
            });
        }
        let mut seen = std::collections::HashSet::new();
        let layout = list_layout(&self.app, &self.gui, GuiLayoutList::ShowsNew(lib_idx));
        items
            .into_iter()
            .filter(|item| seen.insert(item.id.clone()))
            .map(|episode| {
                let item = QueueItem::Emby(Box::new(episode.clone()));
                let parts = item.playback_title_parts(None);
                let (title, subtitle) = match &parts.context {
                    Some(context) => (context.text.clone(), Some(parts.title.text.clone())),
                    None => (parts.title.text.clone(), None),
                };
                let art = row_art(&self.app, layout, emby_row_source(&episode).as_ref());
                let description = row_description(&episode);
                GuiShowsRow {
                    sort_letter: sort.rail_letter(&title),
                    id: episode.id,
                    title,
                    subtitle,
                    date: row_date(mbv_ui_model::home_latest::provider_timestamp_secs(&item)),
                    description,
                    display_only: false,
                    art,
                    media: GuiRowMediaKind::Video,
                }
            })
            .collect()
    }

    /// The Upcoming list's merged flat rows (design D9): every TV library's
    /// premieres, soonest first, with the same labels the old Home section
    /// carried. Every row is display-only. An aggregate destination takes only
    /// its checked members' shelves, de-duplicated by premiere key (change
    /// `aggregate-libraries` design D4); a single library keeps the
    /// every-library merged list it has always shown.
    fn gui_shows_upcoming_rows(&self, lib_idx: usize) -> Vec<GuiShowsRow> {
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
                // The Upcoming list offers no List layout, so its rows stay
                // Compact (design D10).
                let art = row_art(
                    &self.app,
                    None,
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
                    // A premiere notice carries no overview, and the Upcoming
                    // list names no Description column, so its rows carry no
                    // description line.
                    description: None,
                    sort_letter: None,
                    display_only: true,
                    art,
                    media: GuiRowMediaKind::Video,
                }
            })
            .collect()
    }

    /// The series list's tree (design D14): every root-level series with
    /// its cached detail's seasons, and each season's episodes when their
    /// load has landed. The Music tree's shape over the TUI's node kinds; a
    /// series with no cached detail paints closed and expandable, and its
    /// open asks the core to load it. An aggregate destination's tree is the
    /// checked members' union in one name order (change `aggregate-libraries`
    /// design D4), so member rows never concatenate in library order.
    fn gui_shows_series_tree(&self, lib_idx: usize) -> Vec<GuiShowsSeries> {
        shows_root_series(&self.app, &self.gui, lib_idx)
            .into_iter()
            .map(|item| {
                let detail = self.app.series_detail(&item.id);
                let seasons = detail
                    .map(|detail| {
                        detail
                            .seasons
                            .iter()
                            .map(|season| GuiShowsSeasonNode {
                                id: season.id.clone(),
                                name: season.name.clone(),
                                episodes: detail.episodes.get(&season.id).map(|episodes| {
                                    episodes
                                        .iter()
                                        .enumerate()
                                        .map(|(position, episode)| episode_row(episode, position))
                                        .collect()
                                }),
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
                    // The series tree offers no List layout, so its rows stay
                    // Compact (design D10).
                    art: row_art(&self.app, None, emby_row_source(item).as_ref()),
                    media: GuiRowMediaKind::Video,
                }
            })
            .collect()
    }
}

/// The series roots the destination presents (change `aggregate-libraries`
/// design D4): a single library's own root level in its server order, and an
/// aggregate destination's checked members' roots merged into one list in the
/// single-library name order — the effective sort name, then the stable id as
/// the last tie-break. A member whose root has not landed contributes no row,
/// so the union never fabricates one, and a row two members both hold is kept
/// once. It reads only the core's library state and the destination's stored
/// set, so it is a core function the projection, the default selection, and
/// the destination's load site share.
fn shows_root_series<'a>(app: &'a App, gui: &GuiClientState, lib_idx: usize) -> Vec<&'a EmbyItem> {
    if super::emby_aggregate::is_member_aggregate(app, lib_idx) {
        let mut seen = std::collections::HashSet::new();
        let mut series: Vec<&EmbyItem> = super::emby_aggregate::checked_members(app, gui, lib_idx)
            .into_iter()
            .filter_map(|member| app.emby_library_level(member))
            .flat_map(|level| level.items.iter())
            .filter(|item| item.item_type == "Series" && seen.insert(item.id.as_str()))
            .collect();
        super::emby_aggregate::sort_union_by_name(&mut series);
        return series;
    }
    app.emby_library_level(lib_idx)
        .map_or_else(Vec::new, |level| {
            level
                .items
                .iter()
                .filter(|item| item.item_type == "Series")
                .collect()
        })
}

/// Whether the destination's presented series roots hold `series_id` as a
/// Series row (design D12; change `aggregate-libraries` design D4): the lead
/// library's own root, or any checked member's root for an aggregate. The
/// select command's staleness check and the default selection read it, so a
/// series row of a non-lead member is as live as the lead's.
pub(crate) fn shows_root_holds_series(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    series_id: &str,
) -> bool {
    shows_root_series(app, gui, lib_idx)
        .iter()
        .any(|item| item.id == series_id)
}

/// Whether the destination's series list has not landed (design D12; change
/// `aggregate-libraries` design D4): a single library's own root level, or an
/// aggregate destination's every checked member's root level. A checked
/// member whose root has not landed keeps the union list loading, so its rows
/// are never fabricated from an absent level; an unchecked member's state
/// never holds the list back.
fn shows_list_loading(app: &App, gui: &GuiClientState, lib_idx: usize) -> bool {
    super::emby_aggregate::scope_members(app, gui, lib_idx)
        .into_iter()
        .any(|member| {
            app.emby_library_level(member)
                .is_none_or(|level| level.loading)
        })
}

/// The series the Shows Hero shows (design D12): the stored selection while
/// the root list still carries it as a Series, else the root list's first
/// series row — the Hero default, so the Hero paints as soon as the series list
/// lands and the detail load can start for it before any select does. `None`
/// while the root list holds no series. The root list is the destination's
/// presented union (change `aggregate-libraries` design D4), so the default of
/// an aggregate is its first series in the union's name order. It reads only
/// the core's library state and the destination's stored selection, so it is a
/// core function the projection and the destination's load site share.
pub(crate) fn shows_default_series(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> Option<String> {
    let roots = shows_root_series(app, gui, lib_idx);
    gui.tv_shows
        .get(&lib_idx)
        .and_then(|selection| selection.series_id.clone())
        .filter(|stored| roots.iter().any(|item| item.id == *stored))
        .or_else(|| roots.first().map(|item| item.id.clone()))
}

/// Whether the frame path must start the Shows root load: no root level yet, or
/// a root whose mode is not the All series list. A root loading as All is left
/// alone so a repaint never starts a second request, and a settled All list is
/// left alone — landed rows or not — because the All series list is exactly
/// what the destination presents. Any other mode must be reloaded as All,
/// loading or settled, because the mode is what the destination presents and
/// not the level's progress: the tab's activation pushes a root with no mode
/// yet and its own browse request in flight, so a loading root without the All
/// mode would otherwise land a list the destination never presents. The shared
/// landing path's default-mode resolution
/// (`maybe_capture_library_total_and_apply_default_pill`) replaces the first
/// landed root with the Latest episodes list (`resolve_tv_content_mode`'s
/// any-size Latest default), whose episodes project no series row and leave the
/// tree blank (the live defect of 2026-11-18: a launch restored onto Shows
/// painted nothing until a destination click forced the All list). It reads
/// only the core's library state, so it is a core function the projection and
/// the destination's load site share.
pub(crate) fn shows_root_needs_load(app: &App, lib_idx: usize) -> bool {
    if !super::tv::tv_library(app, lib_idx) {
        return false;
    }
    if app.emby_library_level(lib_idx).is_none() {
        return true;
    }
    app.emby_library_stored_tv_mode(lib_idx) != Some(&TvContentMode::All)
}

/// The Emby item a Shows play command names (design D12, D9): a New row
/// resolves through the merged episodes; an Upcoming row resolves nothing,
/// because it is display-only; All resolves the series, season, and Workspace
/// episode rows. An aggregate destination's All view resolves the row in
/// whichever checked member's root holds it (change `aggregate-libraries`
/// design D4), so a row of a non-lead member is as live as the lead's. A stale
/// command plays nothing. It reads only the core's library state and the
/// destination's cached episodes, so it is a core function the Hero, the row
/// art, and the play paths share.
pub(crate) fn shows_item(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    item_id: &str,
) -> Option<EmbyItem> {
    shows_item_member(app, gui, lib_idx, item_id).map(|(_, item)| item)
}

/// The Shows row a play or add command names, with the member library whose
/// route the Owner's play or add resolves (change `aggregate-libraries` design
/// D7): the row's own member for an aggregate destination, the library itself
/// otherwise.
pub(crate) fn shows_item_member(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    item_id: &str,
) -> Option<(usize, EmbyItem)> {
    match super::library_view::library_view(gui, lib_idx) {
        GuiLibraryView::New => {
            return super::shows::shows_new_item_member(app, gui, lib_idx, item_id);
        }
        // A Favourites id resolves through the favourites store, only while
        // that library's view is Favourites (emby-favourites design D6).
        GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => {
            let library_id = app.emby_library_id(lib_idx)?;
            return super::favourites::favourites_item(gui, library_id, item_id)
                .map(|item| (lib_idx, item));
        }
        // An Upcoming row is display-only.
        GuiLibraryView::Upcoming => return None,
        GuiLibraryView::All => {}
    }
    if let Some((member, item)) = super::emby_aggregate::scope_members(app, gui, lib_idx)
        .into_iter()
        .find_map(|member| nav_stack_item(app, member, item_id).map(|item| (member, item.clone())))
    {
        return Some((member, item));
    }
    // A season is a folder item the Hero's season buttons name: the shared
    // folder play, play-next, and enqueue expand it, as they do a series.
    let item = app.series_detail_item(item_id)?;
    let member = series_member(app, gui, lib_idx, &item).unwrap_or(lib_idx);
    Some((member, item))
}

/// The member library whose open levels hold the series a cached season or
/// episode belongs to (change `aggregate-libraries` design D7): the series
/// row the tree opened from. `None` when no member's open levels hold it.
fn series_member(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    item: &EmbyItem,
) -> Option<usize> {
    if item.series_id.is_empty() {
        return None;
    }
    super::emby_aggregate::scope_members(app, gui, lib_idx)
        .into_iter()
        .find(|member| nav_stack_item(app, *member, &item.series_id).is_some())
}

/// The item `item_id` names in `lib_idx`'s open navigation levels, nearest
/// level first (design D12): the root list and the folders opened above it.
fn nav_stack_item<'a>(app: &'a App, lib_idx: usize, item_id: &str) -> Option<&'a EmbyItem> {
    app.emby_library(lib_idx)?
        .nav_stack
        .iter()
        .rev()
        .find_map(|level| level.items.iter().find(|item| item.id == item_id))
}

/// The series name a New row leads with, and the key its Title sort compares
/// (design D6): the Service's series name, else the episode's own name for an
/// item that belongs to no series.
fn shows_new_series_name(item: &EmbyItem) -> &str {
    if item.series_name.is_empty() {
        &item.name
    } else {
        &item.series_name
    }
}

/// The flat row's description line (gui-library-first-layout design D8): the
/// episode's overview, cleaned by the one shared cleaner, `None` when it cleans
/// to nothing.
fn row_description(episode: &EmbyItem) -> Option<String> {
    let overview = clean_overview(&episode.overview);
    (!overview.is_empty()).then_some(overview)
}

/// One episode row of a season, as the tree and the Workspace paint it
/// (design D14): the number, the name, the runtime, and the played/progress
/// state the TUI's episode rows carry
/// (`crates/mbv-components/src/tv_content/episode_rows.rs`).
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
