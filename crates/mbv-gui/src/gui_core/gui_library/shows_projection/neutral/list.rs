//! The Shows list (designs D6 and D5 of `gui-component-architecture`): the one
//! section tree as a [`GuiListFrame`], with the list's header facts and the one
//! notice it paints. The Shows tree carries no letter rail.

use std::sync::Arc;

use crate::bridge::frame::library::collections::collections_choice;
use crate::bridge::frame::list::{
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListId, GuiListNoticeFrame,
    GuiListRefreshFrame, GuiListShape, GuiRowKey, GuiServiceMarkFrame,
};
use crate::gui_core::GuiShowsProjection;
use crate::gui_core::gui_library::list_notice::list_notice as notice;
use crate::gui_core::gui_library::neutral_common::heading_mark;

use super::rows::tree_rows;
use super::{COLLECTIONS_CHOICE_ID, TEXTS};

/// The Shows list's neutral frame (design D6): the section tree, with its
/// header facts and its one notice.
pub(super) fn list_frame(
    lib_idx: usize,
    projection: &GuiShowsProjection,
    label: Option<&str>,
) -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new(format!("shows:{lib_idx}:tree")),
        shape: GuiListShape::Tree,
        selected: projection.picked_row.as_deref().map(GuiRowKey::new),
        header: Box::new(list_header(projection, label)),
        rows: Arc::from(tree_rows(projection)),
        letters: None,
        notice: list_notice(projection),
        // The section the window opens one time: the one the user left open,
        // or the tree's default first section.
        open_seed: projection
            .open_section
            .map(|section| GuiRowKey::new(section.row_id())),
        reveal: None,
    }
}

/// The list header's facts (design D6): the Emby mark, the member-library
/// selector of an aggregate destination, the refresh control, and the `/`
/// filter field. The tree offers no sort, no List layout, and no column.
fn list_header(projection: &GuiShowsProjection, label: Option<&str>) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: heading_mark(GuiServiceMarkFrame::Emby, label),
        sort: None,
        layout: None,
        columns: Vec::new(),
        choices: projection
            .collections
            .as_ref()
            .map(|collections| collections_choice(COLLECTIONS_CHOICE_ID, collections))
            .into_iter()
            .collect(),
        filter: Some(GuiListFilterFrame {
            placeholder: "Filter shows".to_owned(),
            label: "Filter series".to_owned(),
            search: false,
            value: None,
        }),
        refresh: GuiListRefreshFrame::Idle,
        view_switch: None,
    }
}

/// The one notice the list paints (design D6): the load line while the series
/// list has not landed.
fn list_notice(projection: &GuiShowsProjection) -> Option<GuiListNoticeFrame> {
    notice(projection.loading, false, false, &TEXTS)
}
