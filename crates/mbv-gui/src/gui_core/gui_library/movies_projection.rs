//! The GUI Library's Movies projection (change `movies-grouped-tree-view`
//! design D2, D4): the catalog read, the grouped tree's rows and pick, the
//! view-mode state, and the shared vocabulary the Emby projection and the
//! launch layer read.

pub(crate) mod keys;
pub(super) mod neutral;
pub(super) mod resolve;

pub use self::keys::{GuiMoviesSection, GuiMoviesViewMode};

use std::collections::BTreeMap;

use mbv_client_core::App;
use mbv_emby_model::EmbyItem;
use mbv_ui_model::home_latest::emby_date_added_secs;
use mbv_ui_model::sort_filter::effective_sort_str;

use self::keys::{SPACER, favourite_row_id, letter_row_id, movies_item_id, recent_row_id};
use super::collection::{GuiCollectionTarget, GuiCollections};
use super::emby::GuiEmbyRootItems;
use super::emby_projection::neutral::{PLAIN_COLUMNS, item_row};
use super::emby_projection::rows::plain_row;
use super::launch::destinations::destination_identity;
use super::letter_group::GuiLetterGroup;
use super::library_presentation::LibraryPresentation;
use super::list_layout::{GuiLayoutList, GuiListLayout, list_layout};
use super::list_sort::{GuiListSort, install_by_identity, stored_by_identity};
use super::log_ignored_library_command;
use super::neutral_common::{child_count, spacer_row};
use super::projection::sort_letter;
use super::tabs::GuiDestinationKind;
use crate::bridge::frame::list::{
    GuiListRowFrame, GuiMetaSegmentFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey,
    GuiRowRole,
};
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;

/// One library's movie catalog, in Title order (design D4): a single
/// library's root store, or an aggregate's checked-member union, with the
/// loading and failure facts the tree's notice reads.
pub(super) struct MoviesCatalog<'a> {
    /// The movie items in the library's active catalog, in Title order.
    pub(super) items: Vec<&'a EmbyItem>,
    /// Whether a catalog the library still wants has not landed.
    pub(super) loading: bool,
    /// Whether every catalog source failed and no item landed.
    pub(super) failed: bool,
}

/// The Movies grouped tree one build paints (design D4, D6): its rows in
/// paint order, the pick the
/// list and Hero resolve, and the header's member-selector facts.
pub(super) struct GuiMoviesTree {
    /// The rows in paint order: Recent, its rows, Favourites when non-empty
    /// with its rows, the spacer when any movie exists, and each non-empty
    /// letter band with its rows.
    pub(super) rows: Vec<GuiListRowFrame>,
    /// Whether the catalog has not landed yet.
    pub(super) loading: bool,
    /// Whether the catalog failed and holds no movie.
    pub(super) failed: bool,
    /// The painted row key the list fills, resolved through the movie's item
    /// id across Grouped and Flat modes.
    pub(super) selected: Option<String>,
    /// The picked movie's stable Service id, which the Hero describes.
    pub(super) picked_item: Option<String>,
    /// The section the tree opens one time: the one the user left open.
    pub(super) open_section: Option<GuiMoviesSection>,
    /// The member-library selector of an aggregate destination.
    pub(super) collections: Option<GuiCollections>,
    /// The checked members' names the filter placeholder reads.
    pub(super) collection_names: Vec<String>,
}

/// The Movies grouped tree (design D4): the catalog, the sections, the rows,
/// and the pick.
pub(super) fn tree(app: &App, gui: &GuiClientState, lib_idx: usize) -> GuiMoviesTree {
    let catalog = movie_catalog(app, gui, lib_idx);
    let mut rows: Vec<GuiListRowFrame> = Vec::new();

    let recent = recent_items(&catalog.items);
    push_band(
        app,
        &mut rows,
        GuiMoviesSection::Recent,
        "movie",
        recent,
        recent_row_id,
    );

    let favourites: Vec<&EmbyItem> = catalog
        .items
        .iter()
        .copied()
        .filter(|item| item.is_favorite)
        .collect();
    if !favourites.is_empty() {
        push_band(
            app,
            &mut rows,
            GuiMoviesSection::Favourites,
            "favourite",
            favourites,
            favourite_row_id,
        );
    }

    if !catalog.items.is_empty() {
        rows.push(spacer_row(SPACER.to_owned()));
    }

    for (group, items) in by_group(&catalog.items) {
        push_band(
            app,
            &mut rows,
            GuiMoviesSection::Group(group),
            "movie",
            items,
            letter_row_id,
        );
    }

    let (selected, picked_item) = resolve_pick(gui, lib_idx, &catalog, &rows);
    let collections = super::emby_aggregate::is_member_aggregate(app, lib_idx).then(|| {
        super::collection_command::collections(
            app,
            gui,
            GuiCollectionTarget::EmbyLibraries(lib_idx),
        )
    });
    let collection_names = collections
        .as_ref()
        .map(GuiCollections::selected_names)
        .unwrap_or_default();
    GuiMoviesTree {
        rows,
        loading: catalog.loading,
        failed: catalog.failed,
        selected,
        picked_item,
        open_section: gui.movies_open_sections.get(&lib_idx).copied().flatten(),
        collections,
        collection_names,
    }
}

/// The library's movie catalog in Title order (design D4).
fn movie_catalog<'a>(app: &App, gui: &'a GuiClientState, lib_idx: usize) -> MoviesCatalog<'a> {
    if super::emby_aggregate::is_member_aggregate(app, lib_idx) {
        let mut union = super::emby_aggregate::root_union(app, gui, lib_idx);
        super::emby_aggregate::sort_union_by_name(&mut union.items);
        return MoviesCatalog {
            items: union.items,
            loading: union.loading,
            failed: !union.any_loaded && union.any_failed,
        };
    }
    match gui.emby_roots.get(&lib_idx) {
        Some(GuiEmbyRootItems::Loaded(items)) => MoviesCatalog {
            items: items.iter().collect(),
            loading: false,
            failed: false,
        },
        Some(GuiEmbyRootItems::Loading) | None => MoviesCatalog {
            items: Vec::new(),
            loading: true,
            failed: false,
        },
        Some(GuiEmbyRootItems::Failed) => MoviesCatalog {
            items: Vec::new(),
            loading: false,
            failed: true,
        },
    }
}

/// The Recent section's items (design D4): the six newest dated movies, newest
/// first, with undated movies excluded and the item id as the tie-break.
fn recent_items<'a>(items: &[&'a EmbyItem]) -> Vec<&'a EmbyItem> {
    let mut dated: Vec<(u64, &EmbyItem)> = items
        .iter()
        .filter_map(|item| emby_date_added_secs(item).map(|added| (added, *item)))
        .collect();
    dated.sort_by(|(a, left), (b, right)| {
        GuiListSort::Newest
            .compare_date(Some(*a), Some(*b))
            .then_with(|| left.id.cmp(&right.id))
    });
    dated.truncate(6);
    dated.into_iter().map(|(_, item)| item).collect()
}

/// The catalog's movies in three-letter groups (design D4): `A-C` through
/// `Y-Z`, with `#` last; an empty group holds no entry.
fn by_group<'a>(items: &[&'a EmbyItem]) -> BTreeMap<GuiLetterGroup, Vec<&'a EmbyItem>> {
    let mut groups: BTreeMap<GuiLetterGroup, Vec<&EmbyItem>> = BTreeMap::new();
    for item in items {
        groups
            .entry(GuiLetterGroup::of(sort_letter(effective_sort_str(item))))
            .or_default()
            .push(*item);
    }
    groups
}

/// One top-level Movies band (design D4): it opens and closes and nothing
/// else, carrying its trailing count.
fn band_row(section: GuiMoviesSection, trailing: Option<GuiMetaSegmentFrame>) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(section.row_id()),
        role: GuiRowRole::Collection,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: section.title(),
            subtitle: None,
            facts: Vec::new(),
            trailing,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: true,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: true,
        },
        switch: None,
    }
}

/// One band and its movie rows (design D4): the band row with its count of
/// `noun`, then each item's row keyed by `row_id`.
fn push_band(
    app: &App,
    rows: &mut Vec<GuiListRowFrame>,
    section: GuiMoviesSection,
    noun: &str,
    items: Vec<&EmbyItem>,
    row_id: fn(&str) -> String,
) {
    rows.push(band_row(section, child_count(items.len(), noun)));
    for item in items {
        push_movie_row(app, rows, item, row_id(&item.id));
    }
}

/// One movie row under a band (design D4): the unchanged flat Compact movie
/// row content, branch-scoped by `key` and placed at depth 1 as a tree `Root`.
fn push_movie_row(app: &App, rows: &mut Vec<GuiListRowFrame>, item: &EmbyItem, key: String) {
    let letter = sort_letter(effective_sort_str(item));
    let emby_row = plain_row(app, None, item, Some(letter));
    let mut frame = item_row(&emby_row, &PLAIN_COLUMNS);
    frame.key = GuiRowKey::new(key);
    frame.role = GuiRowRole::Root;
    frame.depth = 1;
    rows.push(frame);
}

/// The pick the tree resolves (design D6): the stored movie id while the
/// catalog still holds it, else none. The Hero acts read it without the rows.
pub(super) fn picked_item(app: &App, gui: &GuiClientState, lib_idx: usize) -> Option<String> {
    picked_in_catalog(gui, lib_idx, &movie_catalog(app, gui, lib_idx))
}

fn picked_in_catalog(
    gui: &GuiClientState,
    lib_idx: usize,
    catalog: &MoviesCatalog<'_>,
) -> Option<String> {
    let selection = gui.emby_libs.get(&lib_idx)?;
    let stored = selection.picked_row.saved()?;
    catalog
        .items
        .iter()
        .any(|item| item.id == *stored)
        .then(|| stored.clone())
}

/// The painted row the tree highlights (design D6): the pressed branch's key
/// while that exact branch still paints the pick, else the pick's letter row.
fn resolve_pick(
    gui: &GuiClientState,
    lib_idx: usize,
    catalog: &MoviesCatalog<'_>,
    rows: &[GuiListRowFrame],
) -> (Option<String>, Option<String>) {
    let Some(item_id) = picked_in_catalog(gui, lib_idx, catalog) else {
        return (None, None);
    };
    let band = gui
        .emby_libs
        .get(&lib_idx)
        .and_then(|selection| selection.picked_band.as_deref())
        .filter(|band| movies_item_id(band) == Some(item_id.as_str()))
        .filter(|band| rows.iter().any(|row| row.key.as_str() == *band));
    let selected = band.map_or_else(|| letter_row_id(&item_id), str::to_owned);
    (Some(selected), Some(item_id))
}

/// Whether `lib_idx` names an Emby Movies library (`collection_type ==
/// "movies"`), single or aggregate lead (design D1): an aggregate only groups
/// libraries of the same collection type, so its lead always carries it.
#[must_use]
pub(crate) fn is_movies_library(app: &App, lib_idx: usize) -> bool {
    app.emby_library_collection_type(lib_idx) == Some("movies")
}

/// The List layout a library's Hero builds its artwork at (design D6): none in
/// the Movies grouped tree, whose Hero keeps the default portrait poster policy
/// and never a Flat layout override, else the library's own stored layout.
pub(in crate::gui_core::gui_library) fn hero_layout(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    presentation: LibraryPresentation,
) -> Option<GuiListLayout> {
    match presentation {
        LibraryPresentation::MoviesTree => None,
        LibraryPresentation::Flat
        | LibraryPresentation::FeedTree
        | LibraryPresentation::MoviesFlat => list_layout(app, gui, GuiLayoutList::Library(lib_idx)),
    }
}

/// The view mode a Movies library paints: the stored mode by destination
/// identity, else Grouped (design D2).
#[must_use]
pub(in crate::gui_core::gui_library) fn movies_view_mode(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> GuiMoviesViewMode {
    destination_identity(app, GuiDestinationKind::Library { lib_idx })
        .and_then(|identity| stored_by_identity(&gui.movies_view_modes, &identity))
        .unwrap_or_default()
}

/// Apply the view-mode switch's command (design D3): install the mode, drop
/// the waiting row requests the previous mode queued, and re-request the rows
/// in view at the new mode's size.
pub(in crate::gui_core::gui_library) fn apply_movies_view_mode(
    app: &mut App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    mode: GuiMoviesViewMode,
) {
    if !is_movies_library(app, lib_idx) {
        log_ignored_library_command(
            "moviesSetViewMode",
            format_args!("the library {lib_idx} is not a Movies library"),
        );
        return;
    }
    let Some(identity) = destination_identity(app, GuiDestinationKind::Library { lib_idx }) else {
        log_ignored_library_command(
            "moviesSetViewMode",
            "the destination's identity does not resolve yet",
        );
        return;
    };
    install_by_identity(&mut gui.movies_view_modes, identity, mode);
    app.drop_pending_row_fetches();
    super::rows_in_view::queue_in_view_row_fetches(app, gui);
}

impl GuiCore {
    /// Apply the Movies view-mode switch command (design D3).
    pub(in crate::gui_core::gui_library) fn apply_gui_movies_set_view_mode(
        &mut self,
        lib_idx: usize,
        mode: GuiMoviesViewMode,
    ) {
        apply_movies_view_mode(&mut self.app, &mut self.gui, lib_idx, mode);
    }
}
