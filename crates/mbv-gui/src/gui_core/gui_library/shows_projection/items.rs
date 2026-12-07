//! The Shows destination's series roots and item resolution
//! (add-gui-library-panel design D12; change `aggregate-libraries` design D4):
//! the presented series roots, the list's loading state, the Hero's default
//! series, the root load's gate, and the Emby item a play or select command
//! names. These are catalog reads, not row shape: the projection, its
//! vocabulary, and the row builders live one level up.

use mbv_emby_model::EmbyItem;
use mbv_queue::TvContentMode;

use super::super::library_view::GuiLibraryView;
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
pub(super) fn shows_root_series<'a>(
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
pub(super) fn shows_list_loading(app: &App, gui: &GuiClientState, lib_idx: usize) -> bool {
    super::super::emby_aggregate::scope_members(app, gui, lib_idx)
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
    if !super::super::tv::tv_library(app, lib_idx) {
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
    match super::super::library_view::library_view(gui, lib_idx) {
        GuiLibraryView::New => {
            return super::super::shows::shows_new_item_member(app, gui, lib_idx, item_id);
        }
        // A Favourites id resolves through the favourites store, only while
        // that library's view is Favourites (emby-favourites design D6).
        GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => {
            let library_id = app.emby_library_id(lib_idx)?;
            return super::super::favourites::favourites_item(gui, library_id, item_id)
                .map(|item| (lib_idx, item));
        }
        // An Upcoming row is display-only.
        GuiLibraryView::Upcoming => return None,
        GuiLibraryView::All => {}
    }
    if let Some((member, item)) = super::super::emby_aggregate::scope_members(app, gui, lib_idx)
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
