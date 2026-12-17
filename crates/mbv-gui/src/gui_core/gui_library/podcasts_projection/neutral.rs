//! The Podcasts destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the selected shows' episode list as one
//! [`GuiListFrame`], and the selected episode's Hero as one [`GuiHeroFrame`].
//! The window paints these frames and sends a `GuiListAct` or a `GuiHeroAct`
//! back (design D7); the core resolves each act to the command the destination
//! runs today.
//!
//! The frame carries every row the projection builds. The window's filter text
//! picks the rows it paints (design D11), so the frame carries no filtered
//! subset.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiPodcastsList`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `lib_idx` | the list's `GuiListId`, `podcasts:{lib_idx}`; the index itself is the core's |
//! | `collections` | the header's one `GuiChoiceFrame` (id `collections`, the selector's own label as its trigger, and the All row plus every show with its checked flag) |
//! | `loading` | the list's one notice, `Loading` |
//! | `failed` | the notice, `Failed`, with `Couldn’t load this library.` |
//! | `rows` | `Heading` rows under a name sort, keyed `podcasts-letter:{letter}`, and flat `Leaf` rows at depth zero keyed by the encoded `(library_item_id, episode_id)` identity |
//! | `sort` | the header's `sort` |
//! | the List layout | the header's `layout` |
//! | the destination's Fact columns (design D8) | the header's `columns`: `Date, Duration, Description` |
//! | a landed list holding no row | the notice, `Empty` with `No episodes` |
//! | the header's Audiobookshelf mark | the header's `Mark(Audiobookshelf)` heading |
//! | the selection label and its paint hook | the collection choice's trigger label; the hook is the window's paint detail |
//! | the header's Refresh control | the header's `refresh` |
//! | the view dropdown (Podcasts paints none) | no view `GuiChoiceFrame` |
//! | the A to Z rail | the list's `letters`, present exactly while a painted row carries a letter |
//! | the list's filter text | no neutral field: it is window list state (design D11) |
//!
//! [`GuiEntryRowFrame`] → one flat `Leaf` row: the shared entry-list mapping,
//! which carries the row's title and subtitle cells — the show's name stays
//! under the title — its facts in the `Date, Duration, Description` Fact
//! columns, its description line, its played or resume state, its art thumb,
//! and the hover controls an entry offers. The Feeds list paints the same
//! mapping over its own columns.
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
use mbv_ui_model::feed::IncomingWindow;
use mbv_ui_model::feed_age::current_time_secs;
use mbv_ui_model::ui_util::row_date;

use crate::bridge::frame::hero::{GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFrame};
use crate::bridge::frame::list::{
    GuiChoiceKey, GuiFactColumn, GuiHomeRowStateFrame, GuiListFilterFrame, GuiListFrame,
    GuiListHeaderFrame, GuiListId, GuiListNoticeFrame, GuiListRefreshFrame, GuiListRowFrame,
    GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole, GuiRowSwitchFrame, GuiRowSwitchOptionFrame,
    GuiServiceMarkFrame,
};
use crate::gui_core::GuiListSort;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::GuiPodcastGroup;
use crate::gui_core::gui_library::artwork::{catalog_show_row_source, row_art};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, list_layout};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::gui_library::neutral_common::heading_mark;
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::gui_library::neutral_common::{child_count, spacer_row};
use crate::gui_core::gui_library::neutral_common::{fact_rows, hero_meta};

use crate::bridge::frame::library::{
    GuiArtShapeFrame, GuiLibrarySection, GuiRowArtFrame, GuiRowMediaKindFrame, lettered_list_rows,
    row_thumb_frame,
};
use crate::gui_core::{GuiCore, GuiListLayout, GuiPodcastsHero, GuiPodcastsProjection};

use super::super::entry_list::neutral_row;
use super::{GuiPodcastEpisodeId, keys};
use crate::bridge::frame::library::collections::{GuiCollectionsFrame as _, collections_choice};

/// The choice id the header's collection selector carries (design D7): the
/// `Choose` act names it, and the core resolves it to the Podcasts library's
/// own selector.
pub(super) const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The heading key prefix of the list's letter headings (design D6): the hook
/// the episode list's headings keep today.
const HEADING_KEY: &str = "podcasts-letter";

/// The Fact columns the Podcasts list names (design D8), in priority order: the
/// publish date, the episode's duration (the time left while it resumes), and
/// the description. The show's name stays under the title, not in a column.
const PODCAST_COLUMNS: [GuiFactColumn; 3] = [
    GuiFactColumn::Date,
    GuiFactColumn::Duration,
    GuiFactColumn::Description,
];

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift.
pub(super) const HERO_PLAY: &str = "play";
pub(super) const HERO_ENQUEUE: &str = "enqueue";

/// The Hero's actions, in paint order (design D5): the stable id the core
/// resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 2] = [(HERO_PLAY, "Play"), (HERO_ENQUEUE, "Enqueue")];

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the list paints while its fetch failed.
const FAILED_TEXT: &str = "Couldn’t load this library.";

/// The word the list paints while it landed holding no row.
const EMPTY_TEXT: &str = "No episodes";

const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: FAILED_TEXT,
    empty: EMPTY_TEXT,
};

/// The title the `Incoming` band paints (change `podcasts-grouped-tree-view`
/// design D3).
const INCOMING_TITLE: &str = "Incoming";

/// The noun a band's trailing count names.
const EPISODE_NOUN: &str = "episode";

/// The `Incoming` band's rolling-window choices, in paint order (change
/// `podcasts-grouped-tree-view` design D3, D4): the option key a `RowChoice` act
/// names, which the control also paints as its label, and the window it selects.
const WINDOW_CHOICES: [(&str, IncomingWindow); 3] = [
    ("7d", IncomingWindow::Days7),
    ("14d", IncomingWindow::Days14),
    ("30d", IncomingWindow::Days30),
];

/// The accessible name of the `Incoming` band's window switch.
const WINDOW_SWITCH_LABEL: &str = "Incoming window";

/// The Podcasts destination's section frames (design D6, D5): the selection's
/// episode list and the selected episode's Hero. The section's chrome is the Library's, not one destination's, so
/// the caller fills it.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    lib_idx: usize,
    label: Option<&str>,
) -> GuiLibrarySection {
    let projection: GuiPodcastsProjection = core.gui_podcasts_projection(lib_idx);
    let layout = list_layout(&core.app, &core.gui, GuiLayoutList::Podcasts(lib_idx));
    GuiLibrarySection {
        list: list_frame(lib_idx, &projection, layout, label),
        hero: projection.hero.as_ref().map(hero_frame),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
    }
}

/// The Podcasts list's neutral frame (design D6): the selection's episode list
/// with its header facts, its letter headings, and its one notice.
fn list_frame(
    lib_idx: usize,
    projection: &GuiPodcastsProjection,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListFrame {
    let (rows, letters) = lettered_list_rows(
        HEADING_KEY,
        projection
            .rows
            .iter()
            .map(|row| (row.sort_letter, neutral_row(row, &PODCAST_COLUMNS))),
    );
    GuiListFrame {
        id: GuiListId::new(format!("podcasts:{lib_idx}")),
        shape: GuiListShape::Flat,
        selected: projection.selected.as_deref().map(GuiRowKey::new),
        header: Box::new(list_header(
            &projection.collections,
            projection.sort.as_ref(),
            layout,
            label,
        )),
        rows: Arc::from(rows),
        letters,
        notice: list_notice(projection),
        open_seed: None,
    }
}

/// The list header's facts (design D6): the Audiobookshelf mark, the show
/// selector, the sort control, the refresh control, and the `/` filter field,
/// whose placeholder names the selected show. Podcasts paints no view dropdown
/// and no tree, so it carries no tree control.
fn list_header(
    collections: &crate::gui_core::GuiCollections,
    sort: Option<&crate::gui_core::GuiListSortFrame>,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: heading_mark(GuiServiceMarkFrame::Audiobookshelf, label),
        sort: sort.cloned(),
        layout,
        columns: PODCAST_COLUMNS.to_vec(),
        choices: vec![collections_choice(COLLECTIONS_CHOICE_ID, collections)],
        filter: Some(GuiListFilterFrame {
            placeholder: format!("Filter {}", collections.label()),
            label: "Filter episodes".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
        view_switch: None,
    }
}

/// The one notice the list paints (design D6): the load line while the list
/// has not landed, else the failure line, else the empty line over a landed
/// list holding no row.
fn list_notice(list: &GuiPodcastsProjection) -> Option<GuiListNoticeFrame> {
    notice(list.loading, list.failed, list.rows.is_empty(), &TEXTS)
}

/// The tree's rows in paint order (change `podcasts-grouped-tree-view` design
/// D3): the `Incoming` band narrowed by the library's rolling window with its
/// episodes under it, the spacer when a show band follows, then one band for
/// each show that holds an episode — in the show list's own title order — each
/// with its episodes newest first.
///
/// The rows carry no open state and no filtered subset: the window's open nodes
/// and its filter text pick the rows it paints (design D11 of
/// `gui-component-architecture`), and a show whose episodes have not landed yet
/// paints its band and no row under it.
pub(in crate::gui_core::gui_library) fn tree_rows(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> Vec<GuiListRowFrame> {
    let Some(state) = app.audiobookshelf_browse_state(lib_idx) else {
        return Vec::new();
    };
    let window = gui
        .podcast_windows
        .get(&lib_idx)
        .copied()
        .unwrap_or_default();
    let layout = list_layout(app, gui, GuiLayoutList::Podcasts(lib_idx));
    let incoming = incoming_episodes(state, window, current_time_secs());
    let mut rows = vec![band_row(
        keys::group_row(&GuiPodcastGroup::Incoming),
        INCOMING_TITLE,
        child_count(incoming.len(), EPISODE_NOUN),
        Some(window_switch(window)),
    )];
    rows.extend(
        incoming
            .iter()
            .map(|episode| episode_row(app, state, episode, PodcastBranch::Incoming, layout)),
    );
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
    // The gap between `Incoming` and the shows: pushed only when a show band
    // follows, so a library holding no episode paints no gap.
    if !shows.is_empty() {
        rows.push(spacer_row(keys::spacer()));
    }
    for (show, count) in shows {
        rows.push(band_row(
            keys::group_row(&GuiPodcastGroup::Show(show.library_item_id.clone())),
            &show.title,
            count.and_then(|count| child_count(count, EPISODE_NOUN)),
            None,
        ));
        rows.extend(
            newest_first(episodes_of(state, &show.library_item_id))
                .into_iter()
                .map(|episode| {
                    episode_row(
                        app,
                        state,
                        episode,
                        PodcastBranch::Show(&show.library_item_id),
                        layout,
                    )
                }),
        );
    }
    rows
}

/// `Incoming`'s episodes (design D3): every cached episode the rolling window
/// covers, newest first, and no undated episode — an episode with no publish
/// instant has no place on a timeline. A finished or resuming episode stays,
/// because the band narrows by age alone, and keeps its own play mark.
fn incoming_episodes(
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

/// The cached episodes of the show `show_id` (design D3): none while that
/// show's episode fetch has not landed.
fn episodes_of<'a>(
    state: &'a AudiobookshelfBrowseState,
    show_id: &str,
) -> impl Iterator<Item = &'a AudiobookshelfDownloadedEpisode> {
    state.detail_cache.get(show_id).into_iter().flatten()
}

/// The episodes newest first (design D3): by publish instant descending, an
/// undated episode last, and the `(library_item_id, episode_id)` identity the
/// tie-break.
fn newest_first<'a>(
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
/// empty.
fn effective_count(state: &AudiobookshelfBrowseState, show: &AudiobookshelfShow) -> Option<usize> {
    state
        .detail_cache
        .get(show.library_item_id.as_str())
        .map(Vec::len)
        .or(show.num_episodes)
}

/// One band row (design D3): a `Collection` row that opens and closes, paints
/// the trailing cell it is given, and carries its inline switch when it has one.
fn band_row(
    key: String,
    title: &str,
    trailing: Option<GuiMetaSegmentFrame>,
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
        switch,
    }
}

/// The `Incoming` band's rolling-window switch (design D3): one option per
/// window, the active one marked, each option's key the string a `RowChoice` act
/// names.
fn window_switch(window: IncomingWindow) -> GuiRowSwitchFrame {
    GuiRowSwitchFrame {
        label: WINDOW_SWITCH_LABEL.to_owned(),
        options: WINDOW_CHOICES
            .iter()
            .map(|(key, choice)| GuiRowSwitchOptionFrame {
                key: GuiChoiceKey::new(*key),
                label: (*key).to_owned(),
                active: *choice == window,
            })
            .collect(),
    }
}

/// Which band an episode row hangs under (design D3): the branch-scoped key
/// prefix, and the subtitle the branch names.
#[derive(Clone, Copy, Debug)]
enum PodcastBranch<'a> {
    /// The library-wide `Incoming` stream: the show's title is the subtitle.
    Incoming,
    /// One show's band: the time left, or else the episode's duration, is the
    /// subtitle, because the band already names the show.
    Show(&'a str),
}

/// One episode row (design D3): a depth-1 `Root` row under its band, with the
/// branch's subtitle, its publish date as the trail, the parent show's cover,
/// and the played or resume mark the episode's progress gives it.
fn episode_row(
    app: &App,
    state: &AudiobookshelfBrowseState,
    episode: &AudiobookshelfDownloadedEpisode,
    branch: PodcastBranch<'_>,
    layout: Option<GuiListLayout>,
) -> GuiListRowFrame {
    let show = super::show_of(state, &episode.library_item_id);
    let progress = state
        .progress
        .get(&(episode.library_item_id.clone(), episode.episode_id.clone()));
    let row_state = super::episode_row_state(progress, episode.duration_seconds);
    let subtitle = match branch {
        PodcastBranch::Incoming => show.map(|show| show.title.clone()),
        PodcastBranch::Show(_) => {
            super::episode_duration(episode.duration_seconds, progress, &row_state)
        }
    };
    GuiListRowFrame {
        key: GuiRowKey::new(episode_key(&branch, episode)),
        role: GuiRowRole::Root,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: episode.title.clone(),
            subtitle,
            facts: Vec::new(),
            trailing: row_date(episode.published_at).map(|date| GuiMetaSegmentFrame {
                text: date,
                kind: GuiMetaKindFrame::Date,
            }),
        },
        columns: Vec::new(),
        description: None,
        play: Some(GuiHomeRowStateFrame::from(&row_state)),
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(&row_art(
                app,
                layout,
                show.and_then(catalog_show_row_source).as_ref(),
            )),
            GuiRowMediaKindFrame::Audio,
        )),
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
        switch: None,
    }
}

/// The row key of one episode under `branch` (design D3): the band's own key
/// prefix, so the same episode under two bands is two rows.
fn episode_key(branch: &PodcastBranch<'_>, episode: &AudiobookshelfDownloadedEpisode) -> String {
    let encoded =
        GuiPodcastEpisodeId::new(episode.library_item_id.clone(), episode.episode_id.clone())
            .encode();
    match branch {
        PodcastBranch::Incoming => keys::incoming_episode(&encoded),
        PodcastBranch::Show(show_id) => keys::show_episode(show_id, &encoded),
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
