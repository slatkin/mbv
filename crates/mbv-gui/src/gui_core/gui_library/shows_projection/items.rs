//! The Shows destination's series roots and item resolution
//! (add-gui-library-panel design D12; change `aggregate-libraries` design D4):
//! the presented series roots, the list's loading state, the Recent episodes,
//! the Hero's subject, the root load's gate, and the Emby item a play or select
//! command names. These are catalog reads, not row shape: the projection, its
//! vocabulary, and the row builders live one level up.

use mbv_emby_model::EmbyItem;
use mbv_queue::TvContentMode;

use super::super::list_sort::GuiListSort;
use super::keys::{ShowsBranch, ShowsPick, row_pick, series_row_id};
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// The series roots the destination presents (change `aggregate-libraries`
/// design D4): a single library's own root level in its server order, and an
/// aggregate destination's checked members' roots merged into one list in the
/// single-library name order — the effective sort name, then the stable id as
/// the last tie-break. A member whose root has not landed contributes no row,
/// so the union never fabricates one, and a row two members both hold is kept
/// once. It reads only the core's library state and the destination's stored
/// set, so it is a core function the projection, the default selection, and
/// the destination's load site share.
pub(in crate::gui_core::gui_library) fn shows_root_series<'a>(
    app: &'a App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> Vec<&'a EmbyItem> {
    if super::super::emby_aggregate::is_member_aggregate(app, lib_idx) {
        let mut seen = std::collections::HashSet::new();
        let mut series: Vec<&EmbyItem> =
            super::super::emby_aggregate::checked_members(app, gui, lib_idx)
                .into_iter()
                .filter_map(|member| app.emby_library_level(member))
                .flat_map(|level| level.items.iter())
                .filter(|item| item.item_type == "Series" && seen.insert(item.id.as_str()))
                .collect();
        super::super::emby_aggregate::sort_union_by_name(&mut series);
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

/// Whether the destination's series list has not landed (design D12; change
/// `aggregate-libraries` design D4): a single library's own root level, or an
/// aggregate destination's every checked member's root level. A checked
/// member whose root has not landed keeps the union list loading, so its rows
/// are never fabricated from an absent level; an unchecked member's state
/// never holds the list back.
pub(in crate::gui_core::gui_library) fn shows_list_loading(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> bool {
    super::super::emby_aggregate::scope_members(app, gui, lib_idx)
        .into_iter()
        .any(|member| {
            app.emby_library_level(member)
                .is_none_or(|level| level.loading)
        })
}

/// Whether the destination holds `series_id` as a series it can show: a row of
/// its presented series roots (change `aggregate-libraries` design D4), or a
/// favourite series. The select command's staleness check and the Hero's
/// subject read it.
pub(crate) fn shows_holds_series(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    series_id: &str,
) -> bool {
    shows_root_series(app, gui, lib_idx)
        .iter()
        .any(|item| item.id == series_id)
        || shows_favourite(app, gui, lib_idx, series_id)
            .is_some_and(|item| item.item_type == "Series")
}

/// The library's favourite item `item_id` names (emby-favourites design D6).
pub(crate) fn shows_favourite(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    item_id: &str,
) -> Option<EmbyItem> {
    super::super::favourites::favourites_item(gui, app.emby_library_id(lib_idx)?, item_id)
}

/// The rolling window the Shows Recent section keeps: seven days back from now,
/// so only episodes added in the last seven days appear under Recent.
const RECENT_LIST_WINDOW_SECS: u64 = 7 * 24 * 60 * 60;

/// Whether an episode's `date_added` falls inside the rolling seven-day window
/// that backs the Shows Recent section. Episodes older than seven days or
/// lacking a parseable `date_added` are excluded.
pub(in crate::gui_core::gui_library) fn is_recent_episode(item: &EmbyItem, now_secs: u64) -> bool {
    mbv_ui_model::home_latest::emby_date_added_secs(item)
        .is_some_and(|added| now_secs.saturating_sub(added) <= RECENT_LIST_WINDOW_SECS)
}

/// The Recent section's episodes from the last seven days, newest `date_added`
/// first, de-duplicated by item id: every TV library's latest episodes, or
/// only the checked members' for an aggregate destination (change
/// `aggregate-libraries` design D4). The item id is the last tie-break.
pub(super) fn shows_recent_items<'a>(
    app: &App,
    gui: &'a GuiClientState,
    lib_idx: usize,
) -> Vec<&'a EmbyItem> {
    let now_secs = mbv_ui_model::feed_age::current_time_secs();
    let shelves = super::super::shows_aggregate::shelf_library_ids(app, gui, lib_idx);
    let mut items: Vec<&EmbyItem> = gui
        .shows_new
        .iter()
        .filter(|(library_id, _)| {
            super::super::shows_aggregate::shelf_holds(shelves.as_deref(), library_id.as_str())
        })
        .flat_map(|(_, request)| request.items())
        .filter(|item| is_recent_episode(item, now_secs))
        .collect();
    items.sort_by(|a, b| {
        GuiListSort::Newest
            .compare_date(
                mbv_ui_model::home_latest::emby_date_added_secs(a),
                mbv_ui_model::home_latest::emby_date_added_secs(b),
            )
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut seen = std::collections::HashSet::new();
    items.retain(|item| seen.insert(item.id.as_str()));
    items
}

/// What the Shows Hero shows, with the tree row the list fills for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum GuiShowsSubject {
    /// A series Hero.
    Series { id: String, row: String },
    /// A Recent or favourite episode's Hero.
    Episode { id: String, row: String },
}

/// The Hero's subject: the picked episode or series while the destination
/// still holds it, else none, so the Hero is hidden. The projection and the
/// destination's load steps share it.
pub(crate) fn shows_subject(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> Option<GuiShowsSubject> {
    let stored = gui.tv_shows.get(&lib_idx);
    // The series the destination holds: the stored pick while its list still
    // carries it (`Pick::resolve`).
    let series = stored
        .and_then(|selection| {
            selection
                .series_id
                .resolve(|id| shows_holds_series(app, gui, lib_idx, id))
        })
        .map(String::as_str);
    // The picked tree row, while the destination still holds what it names.
    let row = stored.and_then(|selection| {
        selection
            .row
            .resolve(|row| shows_row_listed(app, gui, lib_idx, series, row))
    });
    if let Some(row) = row {
        // The row key carries the episode's own id, which is the id the
        // listing test above matched, so the subject reads no item.
        let episode = match row_pick(row) {
            Some(ShowsPick::Recent(id) | ShowsPick::FavouriteEpisode(id)) => Some(id),
            Some(ShowsPick::Series(_) | ShowsPick::Season { .. } | ShowsPick::TreeEpisode(_))
            | None => None,
        };
        if let Some(id) = episode {
            return Some(GuiShowsSubject::Episode {
                id: id.to_owned(),
                row: row.clone(),
            });
        }
    }
    let id = series?;
    let row = row
        .filter(|row| match row_pick(row) {
            Some(ShowsPick::Series(series_id) | ShowsPick::Season { series_id, .. }) => {
                series_id == id
            }
            Some(ShowsPick::TreeEpisode(_)) => true,
            Some(ShowsPick::Recent(_) | ShowsPick::FavouriteEpisode(_)) | None => false,
        })
        .map_or_else(|| series_row_id(ShowsBranch::Letter, id), String::clone);
    Some(GuiShowsSubject::Series {
        id: id.to_owned(),
        row,
    })
}

/// Whether the destination still carries the tree row `row` names: an episode
/// its Recent or Favourites list holds, or a branch of the series the Hero
/// holds (`series`, `None` while it holds none).
fn shows_row_listed(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    series: Option<&str>,
    row: &str,
) -> bool {
    match row_pick(row) {
        Some(ShowsPick::Recent(id)) => {
            super::super::shows::shows_new_item(app, gui, lib_idx, id).is_some()
        }
        Some(ShowsPick::FavouriteEpisode(id)) => shows_favourite(app, gui, lib_idx, id).is_some(),
        Some(ShowsPick::Series(series_id) | ShowsPick::Season { series_id, .. }) => {
            series == Some(series_id)
        }
        Some(ShowsPick::TreeEpisode(episode_id)) => series
            .and_then(|series_id| app.series_detail(series_id))
            .is_some_and(|detail| {
                detail
                    .episodes
                    .values()
                    .any(|episodes| episodes.iter().any(|episode| episode.id == episode_id))
            }),
        None => false,
    }
}

/// The series whose detail and episodes the Hero needs: `None` while the Hero
/// shows an episode or nothing.
pub(crate) fn shows_subject_series(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> Option<String> {
    match shows_subject(app, gui, lib_idx)? {
        GuiShowsSubject::Series { id, .. } => Some(id),
        GuiShowsSubject::Episode { .. } => None,
    }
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
    if !super::super::tv::tv_library(app, lib_idx) {
        return false;
    }
    if app.emby_library_level(lib_idx).is_none() {
        return true;
    }
    app.emby_library_stored_tv_mode(lib_idx) != Some(&TvContentMode::All)
}

/// The Emby item a Shows play command names (design D12, D9): a series, season,
/// or episode of the tree, a Recent episode, or a favourite. An Upcoming
/// premiere is no item and resolves nothing, and a stale command plays nothing.
/// The Hero, the row art, and the play paths share it.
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
    if let Some((member, item)) = super::super::emby_aggregate::scope_members(app, gui, lib_idx)
        .into_iter()
        .find_map(|member| nav_stack_item(app, member, item_id).map(|item| (member, item.clone())))
    {
        return Some((member, item));
    }
    // A season is a folder item the Hero's season buttons name: the shared
    // folder play, play-next, and enqueue expand it, as they do a series.
    if let Some(item) = app.series_detail_item(item_id) {
        let member = series_member(app, gui, lib_idx, &item).unwrap_or(lib_idx);
        return Some((member, item));
    }
    super::super::shows::shows_new_item_member(app, gui, lib_idx, item_id)
        .or_else(|| shows_favourite(app, gui, lib_idx, item_id).map(|item| (lib_idx, item)))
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
    super::super::emby_aggregate::scope_members(app, gui, lib_idx)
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
