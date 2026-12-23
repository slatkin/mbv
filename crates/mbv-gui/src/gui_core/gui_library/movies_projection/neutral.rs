//! The Movies grouped tree's neutral frames (change `movies-grouped-tree-view`
//! design D4): the tree list with its header switch, the picked movie's Hero,
//! and the summary panel above the tree (change `library-summary-panel` design
//! D4).

mod summary;

use std::sync::Arc;

use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::library::collections::collections_choice;
use crate::bridge::frame::list::{
    GuiChoiceId, GuiHeaderSwitchFrame, GuiHeaderSwitchOptionFrame, GuiListFilterFrame,
    GuiListFrame, GuiListHeaderFrame, GuiListId, GuiListNoticeFrame, GuiListRefreshFrame,
    GuiListShape, GuiRowKey, GuiServiceMarkFrame,
};
use crate::bridge::frame::summary::GuiSummaryFrame;
use crate::gui_core::gui_library::emby_projection::neutral::{
    COLLECTIONS_CHOICE_ID, PLAIN_COLUMNS, emby_hero_frame, filter_placeholder,
};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::gui_library::neutral_common::heading_mark;
use crate::gui_core::{GuiCore, GuiMoviesViewMode};

use super::keys::VIEW_MODE_CHOICE_ID;
use super::{GuiMoviesTree, tree};

/// The word the list paints while its catalog has not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the list paints while its catalog failed and holds no movie.
const FAILED_TEXT: &str = "Couldn’t load this library.";

/// The words the tree paints: loading and failure alone; an empty library
/// still paints its letter groups' absence, with the summary panel above it.
const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: FAILED_TEXT,
    empty: "",
};

/// The Movies destination's section frames (design D4): the grouped tree, its
/// picked movie's Hero, and the summary panel above the tree, built with the
/// grouped default poster layout.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    lib_idx: usize,
    label: Option<&str>,
) -> GuiLibrarySection {
    let tree = tree(&core.app, &core.gui, lib_idx);
    let hero = tree
        .picked_item
        .as_deref()
        .and_then(|item_id| core.emby_hero_for(lib_idx, Some(item_id)));
    let list = list_frame(lib_idx, tree, label);
    GuiLibrarySection {
        list,
        hero: hero.as_ref().map(emby_hero_frame),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        summary: summary_frame(core, lib_idx),
        reveal_panel: 0,
        searchable_services: Vec::new(),
        search_reset_epoch: 0,
        find_clear_filter_id: 0,
        rail_pins: Vec::new(),
    }
}

/// The Movies summary panel (design D4) one build paints: the Recent and
/// non-empty Favourites tabs. The grouped tree and the flat list both attach
/// this one frame, so the view switch keeps the panel.
pub(in crate::gui_core::gui_library) fn summary_frame(
    core: &GuiCore,
    lib_idx: usize,
) -> Option<GuiSummaryFrame> {
    summary::frame(core, lib_idx)
}

/// The grouped tree's neutral frame (design D4): the tree shape, its header
/// switch, the aggregate's optional member selector, and its open seed.
fn list_frame(lib_idx: usize, tree: GuiMoviesTree, label: Option<&str>) -> GuiListFrame {
    let header = Box::new(list_header(&tree, label));
    let notice = list_notice(&tree);
    let selected = tree.selected.as_deref().map(GuiRowKey::new);
    let open_seed = tree
        .open_section
        .map(|section| GuiRowKey::new(section.row_id()));
    GuiListFrame {
        id: GuiListId::new(format!("emby:{lib_idx}:movies-tree")),
        shape: GuiListShape::Tree,
        selected,
        header,
        rows: Arc::from(tree.rows),
        letters: None,
        notice,
        open_seed,
        reveal: None,
    }
}

/// The grouped tree's header (design D4): the Emby mark, the Grouped/Flat
/// switch, the member selector only on an aggregate, the filter field, and
/// Refresh; no sort, no List layout, and no letter rail.
fn list_header(tree: &GuiMoviesTree, label: Option<&str>) -> GuiListHeaderFrame {
    let placeholder = filter_placeholder(&tree.collection_names, "Filter movies");
    GuiListHeaderFrame {
        heading: heading_mark(GuiServiceMarkFrame::Emby, label),
        sort: None,
        layout: None,
        columns: PLAIN_COLUMNS.to_vec(),
        choices: tree
            .collections
            .as_ref()
            .map(|collections| collections_choice(COLLECTIONS_CHOICE_ID, collections))
            .into_iter()
            .collect(),
        view_switch: Some(view_switch(GuiMoviesViewMode::Grouped)),
        filter: Some(GuiListFilterFrame {
            placeholder,
            label: "Filter movies".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
    }
}

/// The header's destination-neutral `Grouped` / `Flat` switch (design D3), the
/// active choice marked.
pub(in crate::gui_core::gui_library) fn view_switch(
    mode: GuiMoviesViewMode,
) -> GuiHeaderSwitchFrame {
    let option = |candidate: GuiMoviesViewMode, label: &str| GuiHeaderSwitchOptionFrame {
        key: crate::bridge::frame::list::GuiChoiceKey::new(candidate.key()),
        label: label.to_owned(),
        active: candidate == mode,
    };
    GuiHeaderSwitchFrame {
        id: GuiChoiceId::new(VIEW_MODE_CHOICE_ID),
        label: "View mode".to_owned(),
        options: vec![
            option(GuiMoviesViewMode::Grouped, "Grouped"),
            option(GuiMoviesViewMode::Flat, "Flat"),
        ],
    }
}

/// The one notice the grouped tree paints (design D4): loading or failure.
fn list_notice(tree: &GuiMoviesTree) -> Option<GuiListNoticeFrame> {
    notice(tree.loading, tree.failed, false, &TEXTS)
}
