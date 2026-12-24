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

use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListRowFrame, GuiRowActionId, GuiRowKey,
};
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryTab};
use crate::gui_core::GuiCore;
use crate::gui_core::gui_library::launch::destinations::destination_identity;
use crate::gui_core::gui_library::neutral_common::{child_count_text, item_row as card_row};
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
    let playing = projection.playing_episode_id.as_deref();
    let mut tabs = vec![
        Category {
            tab: GuiSummaryTab::Recent,
            art_shape: GuiSummaryArtShape::Landscape,
            supports_hide_played: true,
            rows: projection
                .recent
                .iter()
                .map(|row| item_row(recent_row_id(&row.id), row, true, playing))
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
                .map(|row| item_row(upcoming_row_id(&row.id), row, false, None))
                .collect(),
        },
    ];
    if !projection.favourite_series.is_empty() || !projection.favourite_episodes.is_empty() {
        tabs.push(Category {
            tab: GuiSummaryTab::Favourites,
            art_shape: GuiSummaryArtShape::Portrait,
            supports_hide_played: true,
            rows: favourites_rows(projection, playing),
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
fn favourites_rows(projection: &GuiShowsProjection, playing: Option<&str>) -> Vec<GuiListRowFrame> {
    let mut rows: Vec<GuiListRowFrame> =
        projection.favourite_series.iter().map(series_row).collect();
    rows.extend(
        projection
            .favourite_episodes
            .iter()
            .map(|row| item_row(favourite_row_id(&row.id), row, true, playing)),
    );
    rows
}

/// One favourite series card (design D4): a flat item that selects into the
/// Series Hero, with its poster, its season count as the subtitle, and the
/// playable controls a series offers.
fn series_row(series: &GuiShowsSeries) -> GuiListRowFrame {
    card_row(
        series_row_id(ShowsBranch::Favourites, &series.id),
        series.title.clone(),
        series
            .season_count
            .map(|count| child_count_text(count, "season")),
        None,
        Some(GuiHomeRowStateFrame::from(&series.state)),
        &series.art,
        series.media,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
    )
}

/// One episode or premiere card (design D4): its art, its date, its date added
/// as the card's line under the art, and the played or resume state the tab's
/// Hide played toggle reads. A display-only premiere
/// offers no hover action and paints no state.
fn item_row(
    key: String,
    row: &GuiShowsRow,
    playable: bool,
    playing: Option<&str>,
) -> GuiListRowFrame {
    let mut frame = card_row(
        key,
        row.title.clone(),
        row.subtitle.clone(),
        row.date.clone(),
        playable.then(|| GuiHomeRowStateFrame::from(&row.state)),
        &row.art,
        row.media,
        if playable {
            vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
        } else {
            Vec::new()
        },
    );
    frame.playing = playable && playing == Some(row.id.as_str());
    frame.date_added.clone_from(&row.date_added);
    frame
}
