//! The Podcasts destination's neutral frames (change `podcasts-grouped-tree-view`
//! design D3, D4; design D6 and D5 of `gui-component-architecture`; change
//! `library-summary-panel` design D4): one band per show as one
//! [`GuiListFrame`], the summary panel's `Recent` card
//! ([`summary::frame`](self::summary::frame)) above it, and the selected
//! episode's Hero as one [`GuiHeroFrame`]. The window paints these frames and
//! sends a `GuiListAct` or a `GuiHeroAct` back (design D7); the core resolves
//! each act to the command the destination runs today.
//!
//! The tree is [`tree_rows`]'s: its shape is `Tree` and its id
//! `podcasts:{lib_idx}:tree`, so its window state — the open set, the scroll,
//! the filter — is the tree's own, and its header offers the Service mark, the
//! filter field, and Refresh. It offers no sort, no List layout, no column, and
//! no dropdown: an episode row carries its publish date as a trail and its
//! facts as a second line.
//!
//! The tree paints the show bands alone: the library-wide stream the column
//! used to open as its own band above them is the summary panel's `Recent`
//! card now, narrowed by the same rolling window.
//!
//! The frame carries every row the tree builds. The window's filter text picks
//! the rows it paints (design D11), so the frame carries no filtered subset.
//!
//! [`GuiPodcastsDetail`] → [`GuiHeroFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `selected` | the list frame's `selected` key, which the window fills the picked row from; the Hero carries the selected episode's own facts |
//! | `hero` (`None`) | no Hero frame |
//!
//! [`GuiPodcastsHeroFrame`] → the Hero's bands:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `title` | the Hero's `title`: the episode's own name; no title is a link |
//! | `parent` | the meta line's first entry, the show's name, when the episode belongs to one |
//! | `facts.pills` | the meta line's remaining entries, in their old order |
//! | `facts.rows` | the Hero's labelled fact rows |
//! | `overview` | the Hero's `overview` |
//! | `art_shape` | the Hero's `art_shape`, the episode policy's Square |
//! | `art` | the Hero's `art`, the parent show's cover |
//! | the action row | `Play` and `Enqueue`, as `GuiHeroActionFrame`s with stable ids |
//! | the backdrop | no neutral field can carry it: the baked width is the window's pane width, so the Hero mints it |
//! | the cast, the favourite heart, and the body band | none on Podcasts: empty, `None`, and `None` |

use std::sync::Arc;

use mbv_audiobookshelf::{AudiobookshelfDownloadedEpisode, AudiobookshelfShow};
use mbv_client_core::App;
use mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseState;
use mbv_ui_model::ui_util::row_date;

use crate::bridge::frame::hero::{GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFrame};
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListId,
    GuiListNoticeFrame, GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiMetaSegmentFrame,
    GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
    GuiServiceMarkFrame,
};
use crate::gui_core::GuiListSort;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::artwork::{
    GuiRowArt, GuiRowMediaKind, catalog_show_row_source, row_art,
};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::gui_library::marks::playing_podcast_episode_id;
use crate::gui_core::gui_library::neutral_common::child_count;
use crate::gui_core::gui_library::neutral_common::heading_mark;
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::gui_library::neutral_common::item_row;
use crate::gui_core::gui_library::neutral_common::{fact_rows, hero_meta};

use crate::bridge::frame::library::{GuiArtShapeFrame, GuiLibrarySection};
use crate::gui_core::{GuiCore, GuiPodcastsHero};

use self::summary::frame as summary_frame;
use super::super::podcasts::open_group;
use super::keys::{PodcastGroupKey, PodcastRowKey};

pub(super) mod summary;

/// The filter field's placeholder and accessible label (design D3): the tree
/// lists episodes alone.
const FILTER_TEXT: &str = "Filter episodes";

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift.
pub(super) const HERO_PLAY: &str = "play";
pub(super) const HERO_ENQUEUE: &str = "enqueue";

/// The Hero's actions, in paint order (design D5): the stable id the core
/// resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 2] = [(HERO_PLAY, "Play"), (HERO_ENQUEUE, "Enqueue")];

/// The word the tree paints while the show catalog has not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the tree paints while that fetch failed.
const FAILED_TEXT: &str = "Couldn’t load this library.";

/// The word the tree paints while the catalog landed holding no show.
const EMPTY_TEXT: &str = "No episodes";

const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: FAILED_TEXT,
    empty: EMPTY_TEXT,
};

/// The noun a band's trailing count names.
const EPISODE_NOUN: &str = "episode";

/// The Podcasts destination's section frames (design D3, D5; change
/// `library-summary-panel` design D4): the summary panel above, the tree, and
/// the selected episode's Hero. The section's chrome is the Library's, not one
/// destination's, so the caller fills it.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    lib_idx: usize,
    label: Option<&str>,
) -> GuiLibrarySection {
    // The Hero's subject is the branch-scoped row key the select command
    // stores (design D3, D6), and the tree's picked row is the same key while
    // the tree paints it. The tree is the one row build: the pick resolves
    // against the rows the frame paints, so neither half builds them again.
    let rows = tree_rows(&core.app, lib_idx);
    let projection = super::projection(&mut core.app, &core.gui, lib_idx, &rows);
    GuiLibrarySection::without_chrome(
        list_frame(
            &core.app,
            &core.gui,
            lib_idx,
            label,
            projection.selected.as_deref(),
            rows,
        ),
        projection.hero.as_ref().map(hero_frame),
        summary_frame(&core.app, &core.gui, lib_idx),
    )
}

/// The Podcasts list's neutral frame (design D3): the tree's show bands and
/// their episode rows, its header facts, its one notice, the row the core holds
/// picked, and the band the window opens one time.
fn list_frame(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    label: Option<&str>,
    selected: Option<&str>,
    rows: Vec<GuiListRowFrame>,
) -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new(format!("podcasts:{lib_idx}:tree")),
        shape: GuiListShape::Tree,
        selected: selected.map(|key| GuiRowKey::new(key.to_owned())),
        header: Box::new(list_header(label)),
        rows: Arc::from(rows),
        letters: None,
        notice: list_notice(app, lib_idx),
        open_seed: open_group(gui, lib_idx)
            .map(PodcastGroupKey::row)
            .map(GuiRowKey::new),
        reveal: None,
    }
}

/// The list header's facts (design D3): the Audiobookshelf mark, the `/` filter
/// field, and Refresh. The tree offers no sort, no List layout, no column, and
/// no dropdown.
fn list_header(label: Option<&str>) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: heading_mark(GuiServiceMarkFrame::Audiobookshelf, label),
        sort: None,
        layout: None,
        columns: Vec::new(),
        choices: Vec::new(),
        filter: Some(GuiListFilterFrame {
            placeholder: FILTER_TEXT.to_owned(),
            label: FILTER_TEXT.to_owned(),
            search: false,
            value: None,
        }),
        refresh: GuiListRefreshFrame::Idle,
        view_switch: None,
    }
}

/// The one notice the tree paints (design D3): the load line while the show
/// catalog has not landed, its failure, and `No episodes` for a catalog that
/// landed holding no show. Every case is the unlanded-or-empty catalog's, so a
/// tree that paints bands paints no line beside them.
fn list_notice(app: &App, lib_idx: usize) -> Option<GuiListNoticeFrame> {
    let Some(state) = app.audiobookshelf_browse_state(lib_idx) else {
        return notice(true, false, false, &TEXTS);
    };
    let unlanded = state.shows.is_empty();
    let fetching = !state.loading_pages.is_empty();
    notice(
        unlanded && fetching,
        unlanded && state.error.is_some(),
        unlanded && !fetching && state.error.is_none(),
        &TEXTS,
    )
}

/// The tree's rows in paint order (change `podcasts-grouped-tree-view` design
/// D3; change `library-summary-panel` design D4): one band for each show that
/// holds an episode — in the show list's own title order — each with its
/// episodes newest first.
///
/// The tree paints no library-wide band and no spacer: the summary panel's
/// `Recent` card holds that stream, and the panel sits above the tree rather
/// than inside it.
///
/// The rows carry no open state and no filtered subset: the window's open nodes
/// and its filter text pick the rows it paints (design D11 of
/// `gui-component-architecture`), and a show whose episodes have not landed yet
/// paints its band and no row under it.
pub(in crate::gui_core::gui_library) fn tree_rows(
    app: &App,
    lib_idx: usize,
) -> Vec<GuiListRowFrame> {
    let Some(state) = app.audiobookshelf_browse_state(lib_idx) else {
        return Vec::new();
    };
    // A show whose landed detail holds no episode paints no band, and neither
    // does one whose catalog declares none; a show whose count has not landed
    // keeps its band, because it may still hold episodes (design D3).
    let shows: Vec<(&AudiobookshelfShow, Option<usize>)> = state
        .shows
        .iter()
        .filter_map(|show| {
            let count = effective_count(state, show);
            (count != Some(0)).then_some((show, count))
        })
        .collect();
    let playing = playing_podcast_episode_id(app);
    let mut rows = Vec::new();
    for (show, count) in shows {
        rows.push(band_row(
            PodcastGroupKey::row_of(&show.library_item_id),
            &show.title,
            count.and_then(|count| child_count(count, EPISODE_NOUN)),
        ));
        // Every row under the band paints the band's own art, so the band reads
        // it once and clones it to each of its episodes (design D5).
        let art = row_art(app, None, catalog_show_row_source(show).as_ref());
        rows.extend(
            newest_first(episodes_of(state, &show.library_item_id))
                .into_iter()
                .map(|episode| {
                    let is_playing = playing
                        == Some((
                            episode.library_item_id.as_str(),
                            episode.episode_id.as_str(),
                        ));
                    episode_row(
                        state,
                        EpisodeRow {
                            art: art.clone(),
                            show: Some(show),
                            episode,
                            key: PodcastRowKey::show_row(
                                &episode.library_item_id,
                                &episode.episode_id,
                            ),
                            place: EpisodePlace::Band,
                            playing: is_playing,
                        },
                    )
                }),
        );
    }
    rows
}

/// The cached episodes of the show `show_id` (design D3): none while that
/// show's episode fetch has not landed.
pub(super) fn episodes_of<'a>(
    state: &'a AudiobookshelfBrowseState,
    show_id: &str,
) -> impl Iterator<Item = &'a AudiobookshelfDownloadedEpisode> {
    state.detail_cache.get(show_id).into_iter().flatten()
}

/// The episodes newest first (design D3): by publish instant descending, an
/// undated episode last, and the `(library_item_id, episode_id)` identity the
/// tie-break.
pub(super) fn newest_first<'a>(
    episodes: impl IntoIterator<Item = &'a AudiobookshelfDownloadedEpisode>,
) -> Vec<&'a AudiobookshelfDownloadedEpisode> {
    let mut episodes: Vec<_> = episodes.into_iter().collect();
    episodes.sort_by(|left, right| {
        GuiListSort::Newest
            .compare_date(left.published_at, right.published_at)
            .then_with(|| {
                (left.library_item_id.as_str(), left.episode_id.as_str())
                    .cmp(&(right.library_item_id.as_str(), right.episode_id.as_str()))
            })
    });
    episodes
}

/// A show's episode count (design D3): the cached episodes' own length once the
/// show's detail has landed, else the count the catalog declared. `None` while
/// neither names one, so an unlanded show keeps its band instead of reading as
/// empty. Find in Library reads the same count (change
/// `expand-global-search-services` row 4.1), so a show target and a painted band
/// cannot disagree about whether the show holds an episode.
pub(in crate::gui_core::gui_library) fn effective_count(
    state: &AudiobookshelfBrowseState,
    show: &AudiobookshelfShow,
) -> Option<usize> {
    state
        .detail_cache
        .get(show.library_item_id.as_str())
        .map(Vec::len)
        .or(show.num_episodes)
}

/// One band row (design D3): a `Collection` row that opens and closes and paints
/// the trailing cell it is given.
fn band_row(key: String, title: &str, trailing: Option<GuiMetaSegmentFrame>) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Collection,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: title.to_owned(),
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
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: true,
        },
    }
}

/// Where one episode row paints (change `library-summary-panel` design D4): the
/// tree, under its show's band, or the summary panel's `Recent` card.
#[derive(Clone, Copy, Debug)]
pub(super) enum EpisodePlace {
    /// A depth-one row under its show's band, which already names the show, so
    /// the time left or the duration is the subtitle.
    Band,
    /// A flat card on the panel, which names the show it belongs to.
    Card,
}

/// One episode row's inputs (design D3, D5; change `library-summary-panel` design
/// D4): the episode, the art its surface already read for the episode's show, the
/// show it belongs to, and the row key its surface mints.
pub(super) struct EpisodeRow<'a> {
    /// The row art the surface read for the show (design D5): the band's own
    /// read, or the `Recent` card's read of the card's show.
    pub(super) art: GuiRowArt,
    /// The episode's parent show, when the catalog still lists it: a card names
    /// it in its subtitle, and a band's rows never read it.
    pub(super) show: Option<&'a AudiobookshelfShow>,
    /// The episode the row paints.
    pub(super) episode: &'a AudiobookshelfDownloadedEpisode,
    /// The branch-scoped key the row paints under.
    pub(super) key: String,
    /// The surface the row paints on.
    pub(super) place: EpisodePlace,
    /// Whether this episode is currently playing at the playhead.
    pub(super) playing: bool,
}

/// One episode row (design D3, D5): its subtitle from the surface it paints on,
/// its publish date as the trail and as the card's line under the art, the art
/// its surface already read for the show, and the played or resume mark the
/// episode's progress gives it.
pub(super) fn episode_row(
    state: &AudiobookshelfBrowseState,
    row: EpisodeRow<'_>,
) -> GuiListRowFrame {
    let progress = state.episode_progress(&row.episode.library_item_id, &row.episode.episode_id);
    let row_state = super::episode_row_state(progress, row.episode.duration_seconds);
    let subtitle = match row.place {
        EpisodePlace::Band => {
            super::episode_duration(row.episode.duration_seconds, progress, &row_state)
        }
        EpisodePlace::Card => row.show.map(|show| show.title.clone()),
    };
    let mut card = item_row(
        row.key,
        row.episode.title.clone(),
        subtitle,
        row_date(row.episode.published_at),
        Some(GuiHomeRowStateFrame::from(&row_state)),
        &row.art,
        GuiRowMediaKind::Audio,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
    );
    // The card's date line is the episode's publish date (user request
    // 2026-12-18): a podcast dates an episode by when it was published, which is
    // the same short date the row trails (design D3).
    card.playing = row.playing;
    card.date_added = row_date(row.episode.published_at);
    match row.place {
        EpisodePlace::Card => card,
        // A band row sits at depth one under its show's band, which already
        // names the show (design D4).
        EpisodePlace::Band => GuiListRowFrame {
            role: GuiRowRole::Root,
            depth: 1,
            ..card
        },
    }
}

/// The episode Hero's neutral frame (design D3, D5): the episode's own name as
/// the title, its meta line, and its labelled rows. Podcasts paints no list
/// band.
fn hero_frame(hero: &GuiPodcastsHero) -> GuiHeroFrame {
    GuiHeroFrame {
        // The picked episode's own name titles the Hero (design D3).
        title: hero.title.clone(),
        // The Podcasts Hero is already at the episode's place.
        title_link: false,
        title_caps: false,
        // The show's name leads the line when the episode belongs to one.
        meta: hero_meta(hero.parent.as_deref(), false, &hero.facts),
        rows: fact_rows(&hero.facts),
        art_shape: GuiArtShapeFrame::from(hero.art_shape),
        art: hero.art.as_ref().map(crate::art::GuiArtRef::from),
        overview: hero.overview.clone(),
        // No Podcasts item carries a cast (design D6).
        cast: Vec::new(),
        actions: hero_actions(),
        menu: Vec::new(),
        favourite: None,
        body: GuiHeroBodyFrame::None,
    }
}

/// The Hero's action row (design D5): Play, then Enqueue, in paint order.
fn hero_actions() -> Vec<GuiHeroActionFrame> {
    actions_of(&HERO_ACTIONS)
}

#[cfg(test)]
mod tests;
