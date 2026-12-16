//! The feed-view tree's rows (change `homevideos-grouped-tree-view` design D2):
//! one band row for `Incoming`, `Favourites`, and each non-empty root folder,
//! and one video row under each.
//!
//! A band is a `Collection` row: it opens and closes and carries the trailing
//! count its group holds — and, on `Incoming` alone, the rolling-window switch.
//! A video row is a depth-1 `Root` row with its art thumb, its played or resume
//! mark, its short `date_added` trail, and the play and enqueue hover actions.
//! The rows are the flat feed list's own row facts (the shared
//! [`emby_row`](super::super::rows::emby_row) builder), so the two projections
//! cannot disagree about a title, a date, or a play state.

use std::collections::HashMap;

use mbv_client_core::App;
use mbv_emby_model::EmbyItem;
use mbv_ui_model::feed::IncomingWindow;

use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame};
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListRowFrame, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId,
    GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole, GuiRowSwitchFrame,
    GuiRowSwitchOptionFrame,
};
use crate::gui_core::gui_library::list_layout::GuiListLayout;
use crate::gui_core::gui_library::neutral_common::child_count_segment;

use super::super::rows::{emby_row, programme_of};
use super::keys;

/// The `Incoming` band's window choices, in paint order (change
/// `homevideos-grouped-tree-view` design D3, D4): the option key a `RowChoice`
/// act names, the label the control paints, and the window it selects.
const WINDOW_CHOICES: [(&str, &str, IncomingWindow); 3] = [
    ("7d", "7d", IncomingWindow::Days7),
    ("14d", "14d", IncomingWindow::Days14),
    ("30d", "30d", IncomingWindow::Days30),
];

/// The accessible name of the `Incoming` band's window switch.
const WINDOW_SWITCH_LABEL: &str = "Incoming window";

/// Which band a video row hangs under (design D2): the branch-scoped key
/// prefix, and the subtitle the branch names.
#[derive(Clone, Copy, Debug)]
pub(super) enum VideoBranch<'a> {
    /// The library-wide `Incoming` stream: the programme is the subtitle.
    Incoming,
    /// The library's favourites: the programme is the subtitle.
    Favourites,
    /// One root folder's videos: the runtime is the subtitle.
    Folder(&'a str),
}

/// One band row (design D2): a `Collection` row that opens and closes, paints
/// the trailing cell it is given, and carries its inline switch when it has one.
pub(super) fn band_row(
    key: String,
    title: &str,
    count: usize,
    noun: &str,
    switch: Option<GuiRowSwitchFrame>,
) -> GuiListRowFrame {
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
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: true,
        },
        switch,
    }
}

/// The gap between the `Favourites` band and the first folder band (design D2):
/// a `Spacer` row, which paints no cell, takes no press, and opens nothing.
pub(super) fn spacer_row() -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(keys::spacer()),
        role: GuiRowRole::Spacer,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: String::new(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
        switch: None,
    }
}

/// The `Incoming` band's rolling-window switch (design D4): one option per
/// window, the active one marked, each option's key the string a `RowChoice`
/// act names.
pub(super) fn window_switch(window: IncomingWindow) -> GuiRowSwitchFrame {
    GuiRowSwitchFrame {
        label: WINDOW_SWITCH_LABEL.to_owned(),
        options: WINDOW_CHOICES
            .iter()
            .map(|(key, label, choice)| GuiRowSwitchOptionFrame {
                key: crate::bridge::frame::list::GuiChoiceKey::new(*key),
                label: (*label).to_owned(),
                active: *choice == window,
            })
            .collect(),
    }
}

/// The window the `Incoming` band's switch option `key` selects (design D3,
/// D4): the mirror of [`window_switch`], so the option a `RowChoice` act names
/// and the option the band paints are one vocabulary. `None` for an option key
/// the band paints none of.
pub(super) fn window_choice(key: &str) -> Option<IncomingWindow> {
    WINDOW_CHOICES
        .iter()
        .find(|(option, _, _)| *option == key)
        .map(|(_, _, choice)| *choice)
}

/// One video row (design D2): a depth-1 `Root` row under its band, with its art
/// thumb, its played or resume mark, its short `date_added` trail, and the play
/// and enqueue hover actions it offers.
pub(super) fn video_row(
    app: &App,
    layout: Option<GuiListLayout>,
    item: &EmbyItem,
    branch: VideoBranch<'_>,
    programmes: &HashMap<&str, &str>,
) -> GuiListRowFrame {
    let programme = match branch {
        VideoBranch::Incoming | VideoBranch::Favourites => programme_of(item, programmes),
        VideoBranch::Folder(_) => None,
    };
    let mut row = emby_row(app, layout, item, programme, None);
    // A folder band already names the channel, so its rows name the runtime
    // instead and the second line never stays blank (design D2).
    if matches!(branch, VideoBranch::Folder(_)) {
        row.subtitle.clone_from(&row.runtime);
    }
    GuiListRowFrame {
        key: GuiRowKey::new(video_key(&branch, &item.id)),
        role: GuiRowRole::Root,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: row.title,
            subtitle: row.subtitle,
            facts: Vec::new(),
            trailing: date_segment(row.date),
        },
        columns: Vec::new(),
        description: None,
        play: Some(GuiHomeRowStateFrame::from(&row.state)),
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(&row.art),
            GuiRowMediaKindFrame::from(row.media),
        )),
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
        switch: None,
    }
}

/// The row key of one video under `branch` (design D2): the band's own key
/// prefix, so the same video under two bands is two rows.
pub(super) fn video_key(branch: &VideoBranch<'_>, item_id: &str) -> String {
    match branch {
        VideoBranch::Incoming => keys::incoming_video(item_id),
        VideoBranch::Favourites => keys::favourites_video(item_id),
        VideoBranch::Folder(folder_id) => keys::folder_video(folder_id, item_id),
    }
}

/// A band's trailing count (design D2): its child count, or no cell while it
/// holds none.
fn child_count(count: usize, noun: &str) -> Option<GuiMetaSegmentFrame> {
    (count > 0).then(|| child_count_segment(count, noun))
}

/// A row's short `date_added` trail (design D2): the `Date` cell, and no cell
/// while the item carries no parseable date.
fn date_segment(date: Option<String>) -> Option<GuiMetaSegmentFrame> {
    date.map(|text| GuiMetaSegmentFrame {
        text,
        kind: GuiMetaKindFrame::Date,
    })
}
