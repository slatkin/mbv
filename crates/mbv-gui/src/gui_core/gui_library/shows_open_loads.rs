//! The Shows in-view loader (gui-list-header-buttons design D5): the open
//! series and season rows a Shows list paints, and the series the shows Hero
//! paints, drive one bounded set of loads, so a row that comes into view shows
//! its children, a season of a shown series fills in, and a row the list
//! scrolled past never loads.
//!
//! The window knows which open rows it paints and the core knows what each row
//! still misses, so one command (`GuiLibraryCommand::ShowsOpenInView`) carries
//! the report and no coordinates. Each report replaces the last: one Shows list
//! paints at a time, so a row that leaves the view leaves the report with it and
//! its load never starts (spec "A row scrolled past"). The Hero needs no report:
//! its series and its seasons come from the core's own selection and cache, so
//! every season of the shown series loads wherever the list reports nothing —
//! its Favourites view, or a Hero whose tree rows are all closed.
//!
//! The loads the loader started and the pump that starts them are GUI-only, so
//! they live here; the report itself is stored in `GuiClientState`, and the
//! core reaches the pump through the store seam's
//! [`ClientLibraryEffect::SeriesContentChanged`](mbv_client_core::dispatch::library::stores::ClientLibraryEffect::SeriesContentChanged)
//! after a landing, so the core names no GUI type.

use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

use super::GuiDestinationKind;
use super::tabs;

/// The loads this loader runs at one time (design D5): the rest wait for a
/// landing. The series cache cap stays at its own size, and the view never
/// shows more open series than the cap holds, so an in-view series is not
/// evicted by its neighbours. The Hero's seasons share the same budget, so a
/// long series never runs a burst of its own.
pub(crate) const SHOWS_OPEN_LOAD_LIMIT: usize = 4;

/// The open Shows rows one report names (design D5), in paint order: the source
/// id of each open series row, and the `(series_id, source_id)` pair of each
/// open season row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GuiShowsOpenInView {
    /// The Shows library the reporting list belongs to.
    pub(crate) lib_idx: usize,
    /// The open series rows' source ids, in paint order.
    pub(crate) series: Vec<String>,
    /// The open season rows' `(series_id, source_id)` pairs, in paint order.
    pub(crate) seasons: Vec<(String, String)>,
}

impl GuiCore {
    /// Store one in-view report and pump its loads (design D5): a report for a
    /// library that is not a Shows library is an ignored command, because no
    /// other destination paints a tree whose rows this loader could load.
    pub(crate) fn apply_gui_shows_open_in_view(
        &mut self,
        lib_idx: usize,
        series: Vec<String>,
        seasons: Vec<(String, String)>,
    ) {
        if self.app.emby_library_collection_type(lib_idx) != Some("tvshows") {
            super::log_ignored_library_command(
                "showsOpenInView",
                format_args!("the library {lib_idx} is not a Shows library"),
            );
            return;
        }
        self.gui.shows_open_in_view = Some(GuiShowsOpenInView {
            lib_idx,
            series,
            seasons,
        });
        self.pump_gui_shows_open_loads();
    }

    /// Start the loads the in-view report and the shown series miss (design
    /// D5): the report handler runs it after each report, and the store seam
    /// runs it after each series or season landing.
    pub(crate) fn pump_gui_shows_open_loads(&mut self) {
        pump_shows_open_loads(&mut self.app, &mut self.gui);
    }
}

/// Start the loads the in-view report and the shown series miss, up to
/// [`SHOWS_OPEN_LOAD_LIMIT`] at once (design D5, and change
/// `shows-hero-season-sections` D8 for the Hero's seasons): the free function
/// the store seam's `SeriesContentChanged` effect, the report handler, the
/// Shows open, and the series pick all run.
///
/// Nothing starts while the active destination is not a Shows library, because
/// the report then describes a list the Client no longer paints. A started load
/// whose fetch the core no longer runs, or whose detail has already landed,
/// drops out first, so a landing or a failed fetch frees its slot. A failed
/// load caches nothing (its event retires the marks), so the next report,
/// landing, or pick starts it again; the failure itself raises no effect, so a
/// sustained outage never retries without backoff. A series whose detail is
/// stale keeps its slot while its refresh runs, because the detail the cache
/// still paints is not the landing the loader waits for. The series rows start
/// before the season rows, in report order, and a season starts only once its
/// series' detail is cached. A stale entry starts through its refetch, so a
/// refresh keeps the content the view paints (design D9).
///
/// The seasons the Hero shows start last, from the cached detail alone: they
/// need no report, so every season of a shown series loads in any Shows view,
/// and the seasons of the open tree rows and of the Hero share one budget.
///
/// An open series whose cached detail holds exactly one season reports no
/// season row, because the projection flattens it into that season's episodes
/// (design D9). It loads that season's episodes as if the `(series_id,
/// season_id)` pair were reported, after its detail lands: the detail's landing
/// runs this pump again, so no window report is needed.
pub(crate) fn pump_shows_open_loads(app: &mut App, gui: &mut GuiClientState) {
    let Some(lib_idx) = active_shows_library(app) else {
        return;
    };
    let report = gui
        .shows_open_in_view
        .clone()
        .filter(|report| report.lib_idx == lib_idx);
    gui.shows_open_series_loads.retain(|series_id| {
        app.series_detail_loading(series_id)
            && (app.series_detail(series_id).is_none() || app.series_detail_stale(series_id))
    });
    gui.shows_open_season_loads
        .retain(|(series_id, season_id)| app.series_season_loading(series_id, season_id));
    let Some(report) = report else {
        start_hero_season_loads(app, gui, lib_idx);
        return;
    };
    for series_id in &report.series {
        if in_flight_loads(gui) >= SHOWS_OPEN_LOAD_LIMIT {
            return;
        }
        if !series_missing(app, series_id) {
            continue;
        }
        if app.series_detail_stale(series_id) {
            app.refetch_series_detail(series_id);
        } else {
            app.fetch_series_detail_quiet(series_id);
        }
        if app.series_detail_loading(series_id) {
            gui.shows_open_series_loads.insert(series_id.clone());
        }
    }
    let flattened = flattened_seasons(app, &report.series);
    for (series_id, season_id) in report.seasons.iter().chain(&flattened) {
        if in_flight_loads(gui) >= SHOWS_OPEN_LOAD_LIMIT {
            return;
        }
        start_season_load(app, gui, series_id, season_id);
    }
    start_hero_season_loads(app, gui, lib_idx);
}

/// The seasons a flattened one-season series stands for (design D9): each open
/// series whose cached detail holds exactly one season loads that season's
/// episodes, as if its own `(series_id, season_id)` pair were reported. A
/// series whose detail has not landed names no season here; the landing runs
/// the pump again, so the season starts on that pass.
fn flattened_seasons(app: &App, series: &[String]) -> Vec<(String, String)> {
    series
        .iter()
        .filter_map(|series_id| {
            let detail = app.series_detail(series_id)?;
            let [season] = detail.seasons.as_slice() else {
                return None;
            };
            Some((series_id.clone(), season.id.clone()))
        })
        .collect()
}

/// Start the seasons the Hero's shown series misses (change
/// `shows-hero-season-sections` D8): the cached detail names them, so a season
/// of a shown series loads with no press and however the list paints, and each
/// landing's pump starts the next one while the budget holds. A Hero that
/// shows an episode or nothing starts none, and a series whose detail has not
/// landed has no season to start.
fn start_hero_season_loads(app: &mut App, gui: &mut GuiClientState, lib_idx: usize) {
    let Some(series_id) = super::shows_projection::items::shows_subject_series(app, gui, lib_idx)
    else {
        return;
    };
    let Some(detail) = app.series_detail(&series_id) else {
        return;
    };
    let season_ids: Vec<String> = detail
        .seasons
        .iter()
        .map(|season| season.id.clone())
        .collect();
    for season_id in season_ids {
        if in_flight_loads(gui) >= SHOWS_OPEN_LOAD_LIMIT {
            return;
        }
        start_season_load(app, gui, &series_id, &season_id);
    }
}

/// Start one season's episode fetch through the loader's own store (design D5,
/// D9): a stale season takes its refetch, which keeps the content the view
/// paints, and any other missing season takes the first load. The store records
/// only a load this call started, so the in-flight count is the loader's.
fn start_season_load(app: &mut App, gui: &mut GuiClientState, series_id: &str, season_id: &str) {
    if !season_missing(app, series_id, season_id) {
        return;
    }
    if app.series_season_stale(series_id, season_id) {
        app.refetch_series_season_episodes(series_id.to_owned(), season_id.to_owned());
    } else {
        app.fetch_series_season_episodes(series_id.to_owned(), season_id.to_owned());
    }
    if app.series_season_loading(series_id, season_id) {
        gui.shows_open_season_loads
            .insert((series_id.to_owned(), season_id.to_owned()));
    }
}

/// The Shows library the Client paints, while it paints one: the report's and
/// the Hero's loads start only for the library whose list is on screen.
fn active_shows_library(app: &App) -> Option<usize> {
    match tabs::active_destination(app) {
        Some(GuiDestinationKind::Shows { lib_idx }) => Some(lib_idx),
        _ => None,
    }
}

/// The loads this loader has running: the ones whose fetch the core still
/// runs, as the pump's own drop pass has just left them.
fn in_flight_loads(gui: &GuiClientState) -> usize {
    gui.shows_open_series_loads.len() + gui.shows_open_season_loads.len()
}

/// Whether `series_id` misses its detail: no cached detail, or a stale cached
/// detail, and no running fetch (design D5, widened by group 5 to stale entries
/// per design D9).
fn series_missing(app: &App, series_id: &str) -> bool {
    (app.series_detail(series_id).is_none() || app.series_detail_stale(series_id))
        && !app.series_detail_loading(series_id)
}

/// Whether `(series_id, season_id)` misses its episodes: the series' detail is
/// cached, the detail holds no episode list for the season or its list is stale,
/// and no fetch runs for it.
fn season_missing(app: &App, series_id: &str, season_id: &str) -> bool {
    let Some(detail) = app.series_detail(series_id) else {
        return false;
    };
    let stale = app.series_season_stale(series_id, season_id);
    (stale || !detail.episodes.contains_key(season_id))
        && !app.series_season_loading(series_id, season_id)
}
