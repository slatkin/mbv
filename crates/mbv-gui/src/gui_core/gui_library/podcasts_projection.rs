//! The GUI Library's Podcasts projection (add-gui-library-panel design D12,
//! row 10.1; change `podcasts-grouped-tree-view` design D4; change
//! `library-summary-panel` design D4): the episode's stable identity, the core's
//! picked row as the tree paints it, the pick the summary panel's `Recent` card
//! shares with it, and the selected episode's Hero. The Hero is the D1 episode
//! builder's facts — the duration pill and the publish date row — its
//! description, and the parent show's Square cover, which the Service-scoped
//! cover chain caches. The episode rows are the tree's own
//! ([`neutral::tree_rows`]) and the panel's ([`neutral::summary`]), and the
//! per-show episode views are the TUI's own
//! (`AudiobookshelfBrowseState::visible_episodes`, `visible_episodes_from`),
//! so the two Clients cannot drift; the projection reads `App` data only.

pub(in crate::gui_core::gui_library) mod keys;
pub(super) mod neutral;
pub(super) mod resolve;

use std::fmt::Write as _;

use mbv_audiobookshelf::AudiobookshelfProgress;
use mbv_emby_model::{TICKS_PER_SECOND, seconds_to_ticks};
use mbv_queue::{AudiobookshelfEpisodeCatalog, AudiobookshelfQueueItem};
use mbv_ui_model::library_hero::ArtworkSource;
use mbv_ui_model::library_hero::producers::hero_content_abs_episode;
use mbv_ui_model::media_list::MediaSemanticState;
use mbv_ui_model::ui_util::fmt_duration_short;
use mbv_ui_msg::PodcastEpisodeTarget;

use super::GuiLibraryArtwork;
use super::hero_facts::{GuiHeroFacts, hero_facts_abs_episode};
use super::home::{GuiArtShape, artwork_shape};
use crate::bridge::frame::list::GuiListRowFrame;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;
use mbv_client_core::dispatch::audiobookshelf::browse::seconds_to_ticks_u64;

/// One episode's stable identity across every list view (row 10.1): the
/// provider's `(library_item_id, episode_id)` pair — the identity the progress
/// map and the queue-item resolver use — because an episode id alone names no
/// row across shows. The frame carries it as one opaque string, in the form
/// [`GuiPodcastEpisodeId::encode`] writes and
/// [`GuiPodcastEpisodeId::decode`] reads, so a command built from the frame
/// addresses the episode that frame painted or nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiPodcastEpisodeId {
    library_item_id: String,
    episode_id: String,
}

impl GuiPodcastEpisodeId {
    /// The identity of the episode `episode_id` of the show `library_item_id`.
    #[must_use]
    pub fn new(library_item_id: String, episode_id: String) -> Self {
        Self {
            library_item_id,
            episode_id,
        }
    }

    /// The parent show's provider-native `library_item_id`.
    #[must_use]
    pub fn library_item_id(&self) -> &str {
        &self.library_item_id
    }

    /// The episode's provider-native `episode_id`.
    #[must_use]
    pub fn episode_id(&self) -> &str {
        &self.episode_id
    }

    /// The row id the frame carries: the byte length of the show id, a `:`,
    /// then the show id and the episode id run together. The length prefix is
    /// what makes the pair one unambiguous string whatever the ids hold — a
    /// separator would collide with an id that contains it — and the decode is
    /// its only reader.
    #[must_use]
    pub fn encode(&self) -> String {
        Self::encode_parts(&self.library_item_id, &self.episode_id)
    }

    /// The row id [`encode`](Self::encode) writes, from the two ids alone: the
    /// byte length of the show id, a `:`, then the show id and the episode id
    /// run together — the whole string into one buffer sized for it.
    #[must_use]
    pub fn encode_parts(show: &str, episode: &str) -> String {
        // The prefix is the show id's byte length in decimal: at most 20 digits
        // for a `usize`, and the `:` after it.
        let digits = show
            .len()
            .checked_ilog10()
            .map_or(1, |digits| digits as usize + 1);
        let mut encoded = String::with_capacity(digits + 1 + show.len() + episode.len());
        // Writing into a `String` cannot fail.
        let _ = write!(encoded, "{}:{show}{episode}", show.len());
        encoded
    }

    /// The identity the frame's row id names, or `None` when the string is no
    /// encoding of this form: a length that is not a number, a length past the
    /// end, or a split that leaves one half empty. Every command arm treats
    /// `None` as a stale frame's id and changes nothing.
    #[must_use]
    pub fn decode(encoded: &str) -> Option<Self> {
        let (length, rest) = encoded.split_once(':')?;
        let length: usize = length.parse().ok()?;
        let library_item_id = rest.get(..length)?;
        let episode_id = rest.get(length..)?;
        if library_item_id.is_empty() || episode_id.is_empty() {
            return None;
        }
        Some(Self {
            library_item_id: library_item_id.to_string(),
            episode_id: episode_id.to_string(),
        })
    }

    /// The player's target for this identity: the value the TUI's own play,
    /// chapter, and select entries take.
    #[must_use]
    pub fn target(&self) -> PodcastEpisodeTarget {
        PodcastEpisodeTarget::new(self.library_item_id.clone(), self.episode_id.clone())
    }
}

impl From<&PodcastEpisodeTarget> for GuiPodcastEpisodeId {
    fn from(target: &PodcastEpisodeTarget) -> Self {
        Self::new(
            target.library_item_id().to_string(),
            target.episode_id().to_string(),
        )
    }
}

/// The selected episode's Hero facts (row 10.1; gui-hero-design-polish
/// design D1): the D1 episode builder's facts — the duration pill over the
/// Published row — with the cleaned description as the overview, and the
/// parent show's Square cover. Podcasts have no Workspace, so none rides
/// here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiPodcastsHero {
    /// The hero's title: the episode title.
    pub title: String,
    /// The name of the largest unit the item belongs to (the invariant 30 header
    /// title rule): the show, the feed, or the series. `None` when the item is
    /// its own largest unit. The facts never repeat it.
    pub parent: Option<String>,
    /// The item's facts (gui-hero-design-polish design D1): the header
    /// band's pills and the detail block's labelled rows, each in paint
    /// order.
    pub facts: GuiHeroFacts,
    /// The cleaned description text, when the episode's payload carries one.
    pub overview: Option<String>,
    /// The artwork box the Hero reserves: the episode artwork policy's
    /// Square, which is every podcast's shape.
    pub art_shape: GuiArtShape,
    /// The parent show's cover, fetched through the Service-scoped cover
    /// chain. `None` when the show declares no cover or no server is
    /// configured; the window content paints its own placeholder there.
    pub art: Option<GuiLibraryArtwork>,
}

/// The Podcasts projection the GUI Library panel paints (change
/// `podcasts-grouped-tree-view` design D4; change `library-summary-panel`
/// design D4): the pick the Hero follows, the same pick as the tree paints it,
/// and that episode's Hero. The destinations paint their own rows, so the
/// projection carries none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiPodcastsProjection {
    /// The core's pick, whatever surface painted the row the user pressed: the
    /// branch-scoped key the select command last stored, on the summary panel's
    /// `Recent` card or under a show band. It names the Hero's episode and the
    /// controls the Hero runs, and it stays stored while the picked episode is
    /// no longer cached, so it returns when the episode does ([`Pick`]).
    pub picked_row: Option<String>,
    /// The pick as the tree paints it: the key while the tree still carries
    /// that row. A card's key is no tree row, so pressing a card highlights the
    /// card alone (design D7).
    pub selected: Option<String>,
    /// The selected episode's Hero facts; `None` while no episode is picked.
    pub hero: Option<GuiPodcastsHero>,
}

impl GuiCore {
    /// The Podcasts projection the GUI Library panel paints (row 10.1): the
    /// tree's picked row and the selected episode's Hero. A `lib_idx` that
    /// names no podcast library projects the empty projection, as the frame's
    /// gate excludes that destination anyway.
    #[must_use]
    pub fn gui_podcasts_projection(&mut self, lib_idx: usize) -> GuiPodcastsProjection {
        let rows = neutral::tree_rows(&self.app, lib_idx);
        projection(&mut self.app, &self.gui, lib_idx, &rows)
    }
}

/// The Podcasts projection over the tree rows the frame already built (change
/// `podcasts-grouped-tree-view` design D4): the row build is the expensive
/// half, so the frame passes its own rows instead of building them twice.
fn projection(
    app: &mut App,
    gui: &GuiClientState,
    lib_idx: usize,
    rows: &[GuiListRowFrame],
) -> GuiPodcastsProjection {
    if !super::podcasts::podcast_library(app, lib_idx) {
        return GuiPodcastsProjection::default();
    }
    // The pick is the pressed row's branch-scoped key (design D3), so the tree
    // resolves it against the rows it paints while the Hero follows it on every
    // surface (design D7).
    let picked_row = podcast_pick(gui, lib_idx);
    let selected = picked_row
        .clone()
        .filter(|picked| rows.iter().any(|row| row.key.as_str() == picked));
    let hero = picked_row
        .as_deref()
        .and_then(episode_of_row)
        .and_then(|episode| podcast_hero(app, lib_idx, &episode));
    GuiPodcastsProjection {
        picked_row,
        selected,
        hero,
    }
}

/// The row the select command last stored (design D3, D7): the branch-scoped
/// key of the row the user pressed, on either surface. The Hero reads it, and a
/// row no surface still paints keeps it stored ([`Pick`]).
fn podcast_pick(gui: &GuiClientState, lib_idx: usize) -> Option<String> {
    gui.podcast_libs.get(&lib_idx)?.picked_row.saved().cloned()
}

/// The episode a row key names (design D3): the tree's branch-scoped key, or a
/// legacy unprefixed [`GuiPodcastEpisodeId::encode`] string a saved pick still
/// carries. `None` while the key names no episode.
pub(in crate::gui_core::gui_library) fn episode_of_row(row: &str) -> Option<GuiPodcastEpisodeId> {
    keys::episode_of(row)
        .and_then(GuiPodcastEpisodeId::decode)
        .or_else(|| GuiPodcastEpisodeId::decode(row))
}

/// The branch-scoped row key a saved pick names (change
/// `podcasts-grouped-tree-view` design D5): a key this tree paints reads back as
/// itself, and a legacy raw [`GuiPodcastEpisodeId::encode`] string an older
/// build saved normalizes to the row under its show's band, so a pick from
/// before the tree still resolves. `None` while the string names no episode row.
pub(in crate::gui_core::gui_library) fn saved_row(row: &str) -> Option<String> {
    if keys::episode_of(row).is_some() {
        return Some(row.to_owned());
    }
    let episode = GuiPodcastEpisodeId::decode(row)?;
    Some(keys::show_episode(episode.library_item_id(), row))
}

/// The selected episode's Hero (row 10.1): the shared
/// `hero_content_abs_episode` producer's facts and description, and the
/// parent show's cover fetched through the Service-scoped cover chain —
/// the same fetch the TUI's hero projection issues.
fn podcast_hero(
    app: &mut App,
    lib_idx: usize,
    episode: &GuiPodcastEpisodeId,
) -> Option<GuiPodcastsHero> {
    let item = podcast_hero_item(app, lib_idx, episode)?;
    let content = hero_content_abs_episode(&item);
    let art = match &content.facts.artwork.source {
        Some(ArtworkSource::AudiobookshelfCover {
            library_item_id,
            book: false,
        }) => podcast_episode_artwork(app, library_item_id),
        Some(_) | None => None,
    };
    // The show is the largest unit and rides as the parent: the D1 episode
    // builder's rows never repeat it.
    let parent = item.show_title.clone().filter(|show| !show.is_empty());
    Some(GuiPodcastsHero {
        title: content.facts.title.clone(),
        parent,
        facts: hero_facts_abs_episode(&item),
        overview: content.overview.clone(),
        art_shape: artwork_shape(super::artwork::hero_shape(
            app,
            content.facts.artwork.shape,
            art.as_ref(),
        )),
        art,
    })
}

/// The episode as the shared hero producer's input (row 10.1): the cached
/// episode over its parent show's identity, title, and cover — the same
/// catalog the TUI's podcast owner builds for its own hero
/// (`PodcastContent::selected_episode_item`), the description included.
/// `None` when the per-show cache no longer carries the episode.
pub(in crate::gui_core::gui_library) fn podcast_hero_item(
    app: &App,
    lib_idx: usize,
    episode: &GuiPodcastEpisodeId,
) -> Option<AudiobookshelfQueueItem> {
    let state = app.audiobookshelf_browse_state(lib_idx)?;
    let episode = state.episode_by_identity(episode.library_item_id(), episode.episode_id())?;
    let show = state
        .shows
        .iter()
        .find(|show| show.library_item_id == episode.library_item_id);
    let catalog = AudiobookshelfEpisodeCatalog {
        library_item_id: episode.library_item_id.clone(),
        episode_id: episode.episode_id.clone(),
        title: episode.title.clone(),
        show_title: show.map(|show| show.title.clone()),
        author: show.and_then(|show| show.author.clone()),
        description: episode.description.clone(),
        duration_ticks: episode.duration_seconds.and_then(seconds_to_ticks_u64),
        pub_date_secs: episode.published_at,
        cover_path: show.and_then(|show| show.cover_path.clone()),
    };
    let resume = state.episode_resume(&catalog.library_item_id, &catalog.episode_id);
    Some(AudiobookshelfQueueItem::from_catalog(catalog, resume))
}

/// The Hero's cover artwork (row 10.1): the Service-scoped show-cover
/// cache key the episode's artwork policy names, fetched here and encoded
/// from the image cache once per key — the same resolution the other
/// projections' hero art runs. `None` when no Audiobookshelf server is
/// configured.
fn podcast_episode_artwork(app: &mut App, show_id: &str) -> Option<GuiLibraryArtwork> {
    let cache_key = app.audiobookshelf_cover_key(show_id)?;
    Some(super::artwork::resolve_gui_art(app, &cache_key))
}

/// The row's Duration column (design D8): the episode's total duration in the
/// list's short form, or — while the row resumes — the time it has left, the
/// duration minus the saved position clamped at zero, under the same
/// `should_resume` gate that makes the row `Active`. A finished episode keeps
/// its total, as an unstarted one does. `None` when the episode carries no
/// duration.
fn episode_duration(
    duration_seconds: Option<f64>,
    progress: Option<&AudiobookshelfProgress>,
    state: &MediaSemanticState,
) -> Option<String> {
    let total = seconds_to_ticks(duration_seconds?);
    let position = match (state, progress) {
        (MediaSemanticState::Active { .. }, Some(progress)) => {
            seconds_to_ticks(progress.current_time_seconds)
        }
        _ => 0,
    };
    (total > 0).then(|| fmt_duration_short((total - position).max(0) / TICKS_PER_SECOND))
}

/// One row's played state (row 10.1): the TUI podcast row's rule through the
/// shared Audiobookshelf constructor — a finished episode is `Played`
/// whatever its position, because the server restarts it; an unfinished one
/// is `Active` exactly when Play would resume from its position, with the
/// progress percentage of its duration (no percentage when the duration is
/// unknown, but still `Active`); and an episode with no progress entry has
/// neither fact, so its row is `Ordinary`.
fn episode_row_state(
    progress: Option<&AudiobookshelfProgress>,
    duration_seconds: Option<f64>,
) -> MediaSemanticState {
    match progress {
        Some(progress) => MediaSemanticState::from_audiobookshelf(
            progress.is_finished,
            seconds_to_ticks(progress.current_time_seconds),
            duration_seconds.map_or(0, seconds_to_ticks),
        ),
        None => MediaSemanticState::Ordinary,
    }
}
