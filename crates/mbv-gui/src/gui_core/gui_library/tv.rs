//! The GUI Library's Shows data path (add-gui-library-panel design D12, the
//! USER-APPROVED GUI Shows design; gui-collection-dropdown design D8): the
//! per-library selection the core owns — the selected series, the picked tree
//! row, and the section a tree season press left behind — and the open,
//! select-series, and select-season actions the core's commands apply. The GUI
//! Shows destination has one view mode, the series list, which the load pass's
//! root step settles, so no mode command exists.
//! Every action runs the TUI's existing level-building and fetch functions, so
//! the two Clients cannot drift: the series load is `fetch_series_detail_quiet`,
//! and the seasons' episode loads are the in-view loader's (design D8). The TUI
//! never reads any of it.
//!
//! Every step is a free function over the `App` the GUI core owns, with the
//! `GuiCore` entries as one-line calls (design D4), so the core's `App` steps
//! reach them without a core.

use mbv_queue::TvContentMode;

use super::pick::Pick;
use super::tabs::GuiDestinationKind;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// The GUI Library's Shows selection (design D12, D8; change
/// `shows-hero-season-sections` design D9): per Shows library, the selected
/// series, the picked tree row, and the seed a tree season press left for the
/// Hero's body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiTvShowsSelection {
    /// The series the Hero shows, by stable Service id: the stored pick while
    /// the destination still holds the series ([`Pick::resolve`]).
    pub(crate) series_id: Pick<String>,
    /// The tree row the user picked ([`Pick::resolve`]): a series or season
    /// row, a Recent row, or a favourite episode row.
    pub(crate) row: Pick<String>,
    /// The section a tree season press asked the Hero's body to open, while it
    /// names a series: the body of that series alone carries it.
    pub section_seed: Option<GuiTvSectionSeed>,
    /// The episode highlighted inside the Series Hero's season workspace after
    /// a "Find in Library" landed on a specific episode.
    pub(crate) episode_id: Option<String>,
}

/// One tree season press's section seed (change `shows-hero-season-sections`
/// design D9): the series whose body carries it, the season whose section
/// opens, and the press number that minted it. The number rises on each press,
/// so the window opens the section once per press even though every later
/// frame of the series carries the same seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiTvSectionSeed {
    /// The series whose Hero body carries this seed.
    pub series_id: String,
    /// The season whose section the press opens.
    pub season_id: String,
    /// The press number, which rises by one on each tree season press.
    pub press: u64,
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
}

/// Whether `lib_idx` names an Emby TV (Shows) library: every GUI Shows
/// step's destination guard.
pub(in crate::gui_core::gui_library) fn tv_library(app: &App, lib_idx: usize) -> bool {
    app.emby_library_collection_type(lib_idx) == Some("tvshows")
}

/// Open the Shows library `lib_idx` (design D12, D8; gui-one-destination-ensure
/// design D4): the open asks for the section lists, the destination's load
/// pass root step settles the series list, and the in-view loader's pump starts
/// the seasons the shown series already misses (change
/// `shows-hero-season-sections` D8), so an opening is one of the triggers a
/// failed season waits for. The TUI's own activation, which an empty stack
/// needs, is that root step too. A `lib_idx` that names no Shows library is an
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
    super::shows_open_loads::pump_shows_open_loads(app, gui);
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

/// Select the series the Hero shows (design D12): the selection's series and
/// the series-detail load — the trigger that today lives only in the
/// presenting Client's workspace push (`push_tv_workspace_content`), so a
/// Client that keeps no shell state starts it here. The load is the quiet
/// in-view one, so its landing arms no season of its own and the in-view
/// loader starts every season of the shown series within its one budget
/// (change `shows-hero-season-sections` D8); the pick pumps the loader, so a
/// press is one of the triggers a failed season waits for. A stale frame's id —
/// a series the destination does not hold — is an ignored command. Returns
/// whether the series was selected.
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
    entry.series_id.set(series_id.to_string());
    entry.episode_id = None;
    entry.row.set(super::shows_projection::keys::series_row_id(
        super::shows_projection::keys::ShowsBranch::Letter,
        series_id,
    ));
    app.fetch_series_detail_quiet(series_id);
    super::shows_open_loads::pump_shows_open_loads(app, gui);
    true
}

/// Select the season a tree row names (change `shows-hero-season-sections`
/// design D9): the press selects the row's series, so a season of a series the
/// Hero does not show works too, and stores the section seed with the next
/// press number. The caller keeps the pressed season row as the picked one, so
/// the tree stays highlighted there.
///
/// The press starts no season load of its own: the select's pump lets the
/// in-view loader start every season of the shown series, within its budget
/// (design D8). A `lib_idx` that names no Shows library, and a stale frame's
/// series, change nothing.
pub(in crate::gui_core::gui_library) fn select_tv_season(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    series_id: &str,
    season_id: &str,
) -> bool {
    if !select_tv_series(app, gui, lib_idx, series_id) {
        return false;
    }
    let entry = gui.tv_shows.entry(lib_idx).or_default();
    let press = entry.section_seed.as_ref().map_or(1, |seed| seed.press + 1);
    entry.section_seed = Some(GuiTvSectionSeed {
        series_id: series_id.to_string(),
        season_id: season_id.to_string(),
        press,
    });
    true
}

/// Select an episode leaf in the Shows tree: selects its owning series and
/// season in the Hero and records the exact episode so both the tree and the
/// Hero workspace highlight that episode.
pub(in crate::gui_core::gui_library) fn select_tv_episode(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    episode_id: &str,
) -> bool {
    let Some(episode) = app.series_detail_item(episode_id) else {
        return false;
    };
    let series_id = episode.series_id.clone();
    if series_id.is_empty() {
        return false;
    }
    let season_id = app.series_detail(&series_id).and_then(|detail| {
        detail
            .episodes
            .iter()
            .find(|(_, eps)| eps.iter().any(|ep| ep.id == episode_id))
            .map(|(sid, _)| sid.clone())
    });
    let selected = match season_id.as_deref() {
        Some(sid) => select_tv_season(app, gui, lib_idx, &series_id, sid),
        None => select_tv_series(app, gui, lib_idx, &series_id),
    };
    if !selected {
        return false;
    }
    let entry = gui.tv_shows.entry(lib_idx).or_default();
    entry.episode_id = Some(episode_id.to_owned());
    true
}
