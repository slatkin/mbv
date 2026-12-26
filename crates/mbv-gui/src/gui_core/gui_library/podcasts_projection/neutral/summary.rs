//! The Podcasts destination's summary panel (change `library-summary-panel`
//! design D4): the `Recent` tab as one [`GuiSummaryFrame`]. `Recent` holds every
//! cached episode inside the destination's rolling window, newest first, on the
//! Square card a podcast's cover paints. It is the destination's one tab — a
//! Podcasts library offers no Favourites — and it is the stream the tree's own
//! library-wide `Incoming` band used to open, moved above the tree.
//!
//! Every row is a flat `Leaf` at depth zero, because the panel holds episodes
//! rather than tree nodes. The rows come from the bounded fan-out's per-show
//! cache, so the panel fills as each show's episodes land, and a show catalog
//! reload never blanks it: the fan-out keeps the published episodes until each
//! fresh result lands.
//!
//! The tabs, their counts, the Hide played filter, the active tab, the pick, and
//! the window switch are the shared summary module's
//! ([`super::super::super::summary`]); this file mints the rows the tab hands it,
//! at the layout the panel's stored mode names so a card's read and its in-flight
//! fetch address one image cache key (design D5).

use std::collections::HashMap;

use mbv_audiobookshelf::{AudiobookshelfDownloadedEpisode, AudiobookshelfShow};
use mbv_client_core::App;
use mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseState;
use mbv_ui_model::feed::IncomingWindow;
use mbv_ui_model::feed_age::current_time_secs;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryTab};
use crate::gui_core::GuiDestinationKind;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::artwork::{GuiRowArt, catalog_show_row_source, row_art};
use crate::gui_core::gui_library::launch::destinations::destination_identity;
use crate::gui_core::gui_library::marks::playing_podcast_episode_id;
use crate::gui_core::gui_library::podcasts::podcast_window;
use crate::gui_core::gui_library::summary::{self, Category};

use super::super::keys::PodcastRowKey;
use super::{EpisodePlace, EpisodeRow, episode_row, episodes_of, newest_first};

/// The Podcasts summary panel (design D4): `Recent`, carrying the destination's
/// rolling-window switch. `None` while the destination names no library, which
/// presents no panel.
pub(super) fn frame(app: &App, gui: &GuiClientState, lib_idx: usize) -> Option<GuiSummaryFrame> {
    let identity = destination_identity(app, GuiDestinationKind::Podcasts { lib_idx })?;
    let state = summary::state(gui, &identity);
    let layout = summary::row_layout(state);
    let window = podcast_window(app, gui, lib_idx);
    let browse = app.audiobookshelf_browse_state(lib_idx)?;
    // The parent show of every card and the art that show reads, one entry per
    // show: built one time, so no card scans the published show list and every
    // card of one show paints the show's one art value (design D5).
    let shows: HashMap<&str, (&AudiobookshelfShow, GuiRowArt)> = browse
        .shows
        .iter()
        .map(|show| {
            let art = row_art(app, layout, catalog_show_row_source(show).as_ref());
            (show.library_item_id.as_str(), (show, art))
        })
        .collect();
    // A card whose show the catalog no longer lists reads no source (design D5).
    let unlisted: (Option<&AudiobookshelfShow>, GuiRowArt) = (None, row_art(app, layout, None));
    let playing = playing_podcast_episode_id(app);
    let rows = recent_episodes(browse, window, current_time_secs())
        .into_iter()
        .map(|episode| {
            let (show, art) = shows
                .get(episode.library_item_id.as_str())
                .map_or((unlisted.0, &unlisted.1), |(show, art)| (Some(*show), art));
            let is_playing = playing
                == Some((
                    episode.library_item_id.as_str(),
                    episode.episode_id.as_str(),
                ));
            episode_row(
                browse,
                EpisodeRow {
                    art: Some(art.clone()),
                    show,
                    episode,
                    key: PodcastRowKey::recent_row(&episode.library_item_id, &episode.episode_id),
                    place: EpisodePlace::Card,
                    playing: is_playing,
                },
            )
        })
        .collect();
    Some(summary::frame_with_window(
        summary::list_id("podcast", lib_idx),
        state,
        vec![Category {
            tab: GuiSummaryTab::Recent,
            art_shape: GuiSummaryArtShape::Square,
            supports_hide_played: true,
            rows,
        }],
        pressed_card(gui, lib_idx),
        summary::window_switch(window),
    ))
}

/// `Recent`'s episodes (design D4): every cached episode the rolling window
/// covers, newest first, and no undated episode — an episode with no publish
/// instant has no place on a timeline. A finished or resuming episode stays,
/// because the tab narrows by age alone, and keeps its own play mark for the
/// Hide played toggle.
fn recent_episodes(
    state: &AudiobookshelfBrowseState,
    window: IncomingWindow,
    now: u64,
) -> Vec<&AudiobookshelfDownloadedEpisode> {
    newest_first(
        state
            .shows
            .iter()
            .flat_map(|show| episodes_of(state, &show.library_item_id))
            .filter(|episode| {
                episode
                    .published_at
                    .is_some_and(|published| window.is_within_window(now, published))
            }),
    )
}

/// The card the user pressed (design D7), which the panel highlights while its
/// active tab paints that card and the tree ignores otherwise. The tree row's
/// own key is another key, so pressing a card never highlights a band's row.
fn pressed_card(gui: &GuiClientState, lib_idx: usize) -> Option<GuiRowKey> {
    gui.podcast_libs
        .get(&lib_idx)
        .and_then(|selection| selection.picked_row.saved())
        .map(|row| GuiRowKey::new(row.clone()))
}
