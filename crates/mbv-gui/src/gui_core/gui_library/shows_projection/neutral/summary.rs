//! The Shows destination's summary panel (change `library-summary-panel` design
//! D4): the Recent, Upcoming, and non-empty Favourites tabs as one
//! [`GuiSummaryFrame`]. Every row is a flat `Leaf` at depth zero, because the
//! panel holds items rather than tree nodes: a favourite series is a card that
//! selects into the Series Hero, and a premiere is display-only.
//!
//! The tabs, their counts, the Hide played filter, the active tab, and the pick
//! are the shared summary module's ([`super::super::summary`]); this file mints
//! the rows each tab hands it, at the layout the panel's stored mode names so a
//! card's read and its in-flight fetch address one image cache key (design D5).

use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame};
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListRowFrame, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId,
    GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryTab};
use crate::gui_core::GuiCore;
use crate::gui_core::gui_library::launch::destinations::destination_identity;
use crate::gui_core::gui_library::neutral_common::child_count_text;
use crate::gui_core::gui_library::summary::{self, Category};
use crate::gui_core::{GuiDestinationKind, GuiShowsProjection, GuiShowsRow, GuiShowsSeries};

use super::super::keys::{
    ShowsBranch, favourite_row_id, recent_row_id, series_row_id, upcoming_row_id,
};

/// The Shows summary panel (design D4): Recent, Upcoming (display-only), and
/// Favourites while the destination holds one. `None` while the destination
/// names no library, which presents no panel.
pub(super) fn frame(
    core: &GuiCore,
    lib_idx: usize,
    projection: &GuiShowsProjection,
) -> Option<GuiSummaryFrame> {
    let identity = destination_identity(&core.app, GuiDestinationKind::Shows { lib_idx })?;
    let state = summary::state(&core.gui, &identity);
    let mut tabs = vec![
        Category {
            tab: GuiSummaryTab::Recent,
            art_shape: GuiSummaryArtShape::Landscape,
            supports_hide_played: true,
            rows: projection
                .recent
                .iter()
                .map(|row| item_row(recent_row_id(&row.id), row, true))
                .collect(),
        },
        Category {
            tab: GuiSummaryTab::Upcoming,
            art_shape: GuiSummaryArtShape::Portrait,
            supports_hide_played: false,
            rows: projection
                .upcoming
                .iter()
                // A premiere is display-only: its row offers no hover action.
                .map(|row| item_row(upcoming_row_id(&row.id), row, false))
                .collect(),
        },
    ];
    if !projection.favourite_series.is_empty() || !projection.favourite_episodes.is_empty() {
        tabs.push(Category {
            tab: GuiSummaryTab::Favourites,
            art_shape: GuiSummaryArtShape::Portrait,
            supports_hide_played: true,
            rows: favourites_rows(projection),
        });
    }
    Some(summary::frame(
        summary::list_id("shows", lib_idx),
        state,
        tabs,
        projection.picked_row.as_deref().map(GuiRowKey::new),
    ))
}

/// The Favourites tab's rows (design D4): the favourite series first, in the
/// projection's title order, then the favourite episodes.
fn favourites_rows(projection: &GuiShowsProjection) -> Vec<GuiListRowFrame> {
    let mut rows: Vec<GuiListRowFrame> =
        projection.favourite_series.iter().map(series_row).collect();
    rows.extend(
        projection
            .favourite_episodes
            .iter()
            .map(|row| item_row(favourite_row_id(&row.id), row, true)),
    );
    rows
}

/// One favourite series card (design D4): a flat item that selects into the
/// Series Hero, with its poster, its season count as the subtitle, and the
/// playable controls a series offers.
fn series_row(series: &GuiShowsSeries) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(series_row_id(ShowsBranch::Favourites, &series.id)),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: series.title.clone(),
            subtitle: series
                .season_count
                .map(|count| child_count_text(count, "season")),
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: Some(GuiHomeRowStateFrame::from(&series.state)),
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(&series.art),
            GuiRowMediaKindFrame::from(series.media),
        )),
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
        switch: None,
    }
}

/// One episode or premiere card (design D4): its art, its date, and the played
/// or resume state the tab's Hide played toggle reads. A display-only premiere
/// offers no hover action and paints no state.
fn item_row(key: String, row: &GuiShowsRow, playable: bool) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: row.title.clone(),
            subtitle: row.subtitle.clone(),
            facts: Vec::new(),
            trailing: row.date.clone().map(|date| GuiMetaSegmentFrame {
                text: date,
                kind: GuiMetaKindFrame::Date,
            }),
        },
        columns: Vec::new(),
        description: None,
        play: playable.then(|| GuiHomeRowStateFrame::from(&row.state)),
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(&row.art),
            GuiRowMediaKindFrame::from(row.media),
        )),
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: if playable {
                vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
            } else {
                Vec::new()
            },
            toggle: false,
        },
        switch: None,
    }
}
