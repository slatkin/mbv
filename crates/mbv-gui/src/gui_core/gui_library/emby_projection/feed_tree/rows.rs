//! The feed-view tree's rows (change `homevideos-grouped-tree-view` design D2;
//! change `library-summary-panel` design D4): one band row for each non-empty
//! root folder, and one video row under each. The labels the summary panel's
//! cards paint are `summary.rs`'s.
//!
//! A band is a `Collection` row: it opens and closes and carries the trailing
//! count its group holds. A video row is a depth-1 `Root` row with its art
//! thumb, its played or resume mark, its short `date_added` trail, and the play
//! and enqueue hover actions. The rows are the flat feed list's own row facts
//! (the shared [`emby_row`](super::super::rows::emby_row) builder), so the
//! projection cannot disagree with the TUI about a title, a date, or a play
//! state.

use mbv_client_core::App;
use mbv_emby_model::EmbyItem;

use crate::bridge::frame::list::{
    GuiListRowFrame, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::gui_core::gui_library::list_layout::GuiListLayout;
use crate::gui_core::gui_library::neutral_common::child_count;

use super::super::neutral::item_row;
use super::super::rows::emby_row;
use super::keys;

/// One band row (design D2): a `Collection` row that opens and closes and
/// paints the trailing cell it is given.
pub(super) fn band_row(key: String, title: &str, count: usize, noun: &str) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Collection,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: title.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: child_count(count, noun),
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: true,
        letter_group: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: crate::gui_core::gui_library::command::group_actions(),
            toggle: true,
        },
    }
}

/// One video row (design D2): a depth-1 `Root` row under `folder_id`'s band,
/// with its art thumb, its played or resume mark, its short `date_added` trail,
/// and the play and enqueue hover actions it offers. The band already names the
/// channel, so the row names the runtime instead and its second line never
/// stays blank.
pub(super) fn video_row(
    app: &App,
    layout: Option<GuiListLayout>,
    item: &EmbyItem,
    folder_id: &str,
) -> GuiListRowFrame {
    let mut row = emby_row(app, layout, item, None, None);
    row.subtitle.clone_from(&row.runtime);
    let base = item_row(&row, &[]);
    GuiListRowFrame {
        key: GuiRowKey::new(video_key(folder_id, &item.id)),
        role: GuiRowRole::Root,
        depth: 1,
        cells: GuiRowCellsFrame {
            trailing: date_segment(row.date),
            ..base.cells
        },
        description: None,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
        ..base
    }
}

/// The row key of one video under the folder band `folder_id` (design D2): the
/// band's own key prefix, so the same video under two bands is two rows.
pub(super) fn video_key(folder_id: &str, item_id: &str) -> String {
    keys::folder_video(folder_id, item_id)
}

/// A row's short `date_added` trail (design D2): the `Date` cell, and no cell
/// while the item carries no parseable date.
pub(super) fn date_segment(date: Option<String>) -> Option<GuiMetaSegmentFrame> {
    date.map(|text| GuiMetaSegmentFrame {
        text,
        kind: GuiMetaKindFrame::Date,
    })
}
