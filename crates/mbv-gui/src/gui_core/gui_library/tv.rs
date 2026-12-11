//! The GUI Library's Shows data path (add-gui-library-panel design D12, the
//! USER-APPROVED GUI Shows design; gui-collection-dropdown design D8): the
//! per-library selection the core owns — the selected series and season — and
//! the open, select-series, and select-season actions the core's commands
//! apply. The GUI Shows destination has one view mode, the series list, which
//! the load pass's root step settles, so no mode command exists.
//! Every action runs the TUI's existing level-building and fetch functions, so
//! the two Clients cannot drift: the series and season loads are
//! `fetch_series_detail` and `fetch_series_season_episodes`. The TUI never
//! reads any of it.
//!
//! Every step is a free function over the `App` the GUI core owns, with the
//! `GuiCore` entries as one-line calls (design D4), so the core's `App` steps
//! reach them without a core.

use mbv_queue::TvContentMode;

use super::tabs::GuiDestinationKind;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// The GUI Library's Shows selection (design D12, D8): per Shows library, the
/// selected series, the selected season, and the picked tree row. The season is
/// never kept across a series change — the season pills start on the first
/// season.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiTvShowsSelection {
    /// The series the Hero shows, by stable Service id.
    pub series_id: Option<String>,
    /// The season whose episodes the Hero's Workspace shows, by stable
    /// Service id.
    pub season_id: Option<String>,
    /// The tree row the user picked: a series or season row, a Recent row, or
    /// a favourite episode row.
    pub row: Option<String>,
}

impl GuiCore {
    /// Open the Shows library `lib_idx` (design D12, D8; gui-one-destination-ensure
    /// design D4): the open asks for the section lists, and the destination's
    /// load pass root step settles the series list.
    pub fn gui_tv_open(&mut self, lib_idx: usize) {
        open_tv(&mut self.app, &mut self.gui, lib_idx);
    }

    /// Select the series the Hero shows (design D12).
    pub fn gui_tv_select_series(&mut self, lib_idx: usize, series_id: &str) {
        select_tv_series(&mut self.app, &mut self.gui, lib_idx, series_id);
    }

    /// Select the season whose episodes the Hero's Workspace shows (design
    /// D12).
    pub fn gui_tv_select_season(&mut self, lib_idx: usize, season_id: &str) {
        select_tv_season(&mut self.app, &mut self.gui, lib_idx, season_id);
    }
}

/// Whether `lib_idx` names an Emby TV (Shows) library: every GUI Shows
/// step's destination guard.
pub(in crate::gui_core::gui_library) fn tv_library(app: &App, lib_idx: usize) -> bool {
    app.emby_library_collection_type(lib_idx) == Some("tvshows")
}

/// Open the Shows library `lib_idx` (design D12, D8; gui-one-destination-ensure
/// design D4): the open asks for the section lists, and the destination's load
/// pass root step settles the series list. The TUI's own activation, which an empty stack needs,
/// is that root step too. A `lib_idx` that names no Shows library is an
/// ignored command.
pub(in crate::gui_core::gui_library) fn open_tv(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
) {
    if !tv_library(app, lib_idx) {
        super::log_ignored_library_command(
            "tvOpen",
            format_args!("the destination is no Shows library"),
        );
        return;
    }
    super::shows::open_shows_sections(app, gui, lib_idx);
    // The ordered load pass is the GUI core's, so the open step hands the
    // core the App it holds.
    let mut core = GuiCore::new(std::mem::replace(app, mbv_client_core::handoff_app()));
    *core.gui_state_mut() = std::mem::take(gui);
    core.ensure_gui_destination(GuiDestinationKind::Shows { lib_idx });
    *gui = std::mem::take(core.gui_state_mut());
    *app = core.into_app();
}

/// Start the Shows library's root load (gui-one-destination-ensure design D3):
/// the shared activation path when the stack holds no level, then the TUI's
/// own All-mode load, so a library whose TUI default or saved position is
/// another mode lands the series list. The pass's root step calls this, and so
/// the GUI's frame keeps the one root load however the destination opened.
pub(in crate::gui_core::gui_library) fn load_shows_root(app: &mut App, lib_idx: usize) {
    if app.emby_library_level(lib_idx).is_none() {
        app.activate_library_position(lib_idx);
    }
    app.apply_tv_letter_mode(lib_idx, &TvContentMode::All);
}

/// Select the series the Hero shows (design D12): the selection's series, the
/// season reset (the pills are not kept across series), and the series-detail
/// load — the trigger that today lives only in the presenting Client's
/// workspace push (`push_tv_workspace_content`), so a Client that keeps no
/// shell state starts it here. A stale frame's id — a series the destination
/// does not hold — is an ignored command. Returns whether the series was
/// selected.
pub(in crate::gui_core::gui_library) fn select_tv_series(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    series_id: &str,
) -> bool {
    if !tv_library(app, lib_idx) {
        super::log_ignored_library_command(
            "tvSelectSeries",
            format_args!("the destination is no Shows library"),
        );
        return false;
    }
    if !super::shows_projection::items::shows_holds_series(app, gui, lib_idx, series_id) {
        super::log_stale_library_item("tvSelectSeries", series_id);
        return false;
    }
    let entry = gui.tv_shows.entry(lib_idx).or_default();
    if entry.series_id.as_deref() != Some(series_id) {
        entry.season_id = None;
    }
    entry.series_id = Some(series_id.to_string());
    entry.row = Some(super::shows_projection::keys::series_row_id(
        super::shows_projection::keys::ShowsBranch::Letter,
        series_id,
    ));
    app.fetch_series_detail(series_id);
    true
}

/// Select the season whose episodes the Hero's Workspace shows (design D12):
/// the selection's season and the season-episodes load —
/// `fetch_series_season_episodes`, which fetches the series detail first when
/// the cache lacks it and deduplicates what is in flight or cached. A season
/// command with no selected series is an ignored command, as is a `lib_idx`
/// that names no Shows library.
pub(in crate::gui_core::gui_library) fn select_tv_season(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    season_id: &str,
) {
    if !tv_library(app, lib_idx) {
        super::log_ignored_library_command(
            "tvSelectSeason",
            format_args!("the destination is no Shows library"),
        );
        return;
    }
    let entry = gui.tv_shows.entry(lib_idx).or_default();
    let Some(series_id) = entry.series_id.clone() else {
        super::log_ignored_library_command("tvSelectSeason", format_args!("no series is selected"));
        return;
    };
    entry.season_id = Some(season_id.to_string());
    app.fetch_series_season_episodes(series_id, season_id.to_string());
}
