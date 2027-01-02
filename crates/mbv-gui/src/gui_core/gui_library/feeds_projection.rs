//! The GUI Library's Feeds projection (add-gui-library-panel design D12,
//! row 11.1): the interim collection pill row of All and one pill per
//! subscription, the selection's entry list in the list's sort — Title orders
//! the entry titles, and the date sorts use the shared
//! `compare_gui_date_order` rule, newest first with undated entries last while
//! Newest — the core's selected entry, and its Hero. All merges every
//! subscription's entries; a checked set merges the checked subscriptions'.
//! The list shows the letter rail exactly while its sort is a name sort, and
//! the TUI's Watched filter is dropped. The Hero is the shared
//! `hero_content_feed` producer's facts — the entry title with the duration —
//! behind the subscription name, with the placeholder artwork only: a feed
//! entry has no artwork source, so the frame carries the shape and no image.
//! The per-subscription lists are the App's own
//! (`FeedTabState::rebuild_all_entries`), so the two Clients cannot drift; the
//! projection reads `App` data only.
//!
//! The projection is a free function over the `App` the GUI core owns, with the
//! `GuiCore` entry as a one-line call (design D4), so the steps other GUI
//! modules read stay reachable through the `App` they hold.

pub(super) mod neutral;
pub(super) mod resolve;

use mbv_emby_model::TICKS_PER_SECOND;
use mbv_feed::FeedPlatform;
use mbv_queue::FeedEntry;
use mbv_ui_model::library_hero::ArtworkSource;
use mbv_ui_model::library_hero::producers::hero_content_feed;
use mbv_ui_model::media_list::MediaSemanticState;
use mbv_ui_model::ui_util::{fmt_duration_short, row_date};

use super::GuiListSort;
use super::GuiSortTarget;
use super::artwork::{GuiLibraryArtwork, feed_media_kind, feed_row_source, row_art};
use super::collection::{GuiCollectionTarget, GuiCollections};
use super::entry_list::{GuiEntryListProjection, GuiEntryRow};
use super::hero_facts::{GuiHeroFacts, hero_facts_feed};
use super::home::{GuiArtShape, artwork_shape};
use super::list_layout::{GuiLayoutList, GuiListLayout, list_layout};
use super::list_sort::gui_title_sort_key;
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// One entry's stable identity across every list view and every
/// subscription (row 11.1): the subscription's URL — the feed identity the
/// fetch stamps on each entry and the state store keys on — with the entry's
/// own `guid`, because two subscriptions can publish the same `guid`. The
/// frame carries it as one opaque string, in the form
/// [`GuiFeedEntryId::encode`] writes and [`GuiFeedEntryId::decode`] reads, so
/// a command built from the frame addresses the entry that frame painted or
/// nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiFeedEntryId {
    feed_id: String,
    guid: String,
}

impl GuiFeedEntryId {
    /// The identity of the entry `guid` of the subscription `feed_id`.
    #[must_use]
    pub fn new(feed_id: String, guid: String) -> Self {
        Self { feed_id, guid }
    }

    /// The subscription's URL, empty on an entry that carries no subscription
    /// identity (a legacy snapshot the tab never fetches).
    #[must_use]
    pub fn feed_id(&self) -> &str {
        &self.feed_id
    }

    /// The entry's provider-native `guid`.
    #[must_use]
    pub fn guid(&self) -> &str {
        &self.guid
    }

    /// The row id the frame carries: the byte length of the subscription URL,
    /// a `:`, then the URL and the entry's `guid` run together. The length
    /// prefix is what makes the pair one unambiguous string whatever the two
    /// ids hold — a separator would collide with an id that contains it — and
    /// the decode is its only reader. An empty subscription URL is legal,
    /// because an entry the fetch stamped no identity on is still one row.
    #[must_use]
    pub fn encode(&self) -> String {
        format!("{}:{}{}", self.feed_id.len(), self.feed_id, self.guid)
    }

    /// The identity the frame's row id names, or `None` when the string is no
    /// encoding of this form: a length that is not a number, a length past the
    /// end, or an empty `guid`. Every command arm treats `None` as a stale
    /// frame's id and changes nothing.
    #[must_use]
    pub fn decode(encoded: &str) -> Option<Self> {
        let (length, rest) = encoded.split_once(':')?;
        let length: usize = length.parse().ok()?;
        let feed_id = rest.get(..length)?;
        let guid = rest.get(length..)?;
        if guid.is_empty() {
            return None;
        }
        Some(Self {
            feed_id: feed_id.to_string(),
            guid: guid.to_string(),
        })
    }
}

/// One row of the Feeds list (row 11.1) — the shared collection-scoped
/// entry-list row. The identity is the entry's `(subscription url, guid)` pair,
/// encoded as one opaque string a select, play, or enqueue command sends, never
/// a row position.
pub type GuiFeedsRow = GuiEntryRow;

/// The selected entry's Hero facts (row 11.1; gui-hero-design-polish design
/// D1): the D1 feed builder's facts — the duration pill over the Published
/// row (when the entry has a date) — and the placeholder artwork's shape. A
/// feed entry has no artwork source and no overview, so neither rides here,
/// and Feeds has no Workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiFeedsHero {
    /// The hero's title: the entry title.
    pub title: String,
    /// The name of the largest unit the item belongs to (the invariant 30 header
    /// title rule): the show, the feed, or the series. `None` when the item is
    /// its own largest unit. The facts never repeat it.
    pub parent: Option<String>,
    /// The item's facts (gui-hero-design-polish design D1): the header
    /// band's pills and the detail block's labelled rows, each in paint
    /// order.
    pub facts: GuiHeroFacts,
    /// The artwork box the Hero reserves: Square for a podcast feed
    /// (`FeedKind::Audio`), Landscape otherwise — refined by the fetched
    /// image's own pixels once cached.
    pub art_shape: GuiArtShape,
    /// The entry's thumbnail or channel cover artwork, fetched and read from
    /// the image cache. `None` when the feed declared no image URL.
    pub art: Option<GuiLibraryArtwork>,
}

/// The Feed platform every checked subscription shares (gui-library-header-
/// service-marks design D2): `None` for All, for no checked subscription, for
/// subscriptions of different platforms, and for a checked subscription whose
/// URL shows no known platform. The header's Feed mark follows this one answer,
/// so a Client paints it and no other site derives the rule. The projection
/// computes it once, when it builds (issue #1042): the frame copies it and
/// re-parses no subscription URL.
fn gui_feeds_platform(collections: &GuiCollections) -> Option<FeedPlatform> {
    if collections.all {
        return None;
    }
    let mut checked = collections.entries.iter().filter(|entry| entry.checked);
    let platform = FeedPlatform::of_url(&checked.next()?.key)?;
    checked
        .all(|entry| FeedPlatform::of_url(&entry.key) == Some(platform))
        .then_some(platform)
}

/// The Feeds projection the GUI Library panel paints (row 11.1) — the
/// shared collection-scoped entry-list projection over the collection selector
/// and Hero, with the Feed platform the checked set decides: All and the
/// subscriptions with their checked state, the selection's entry rows, the
/// core's selected entry, and its Hero. No Workspace and no state filter ride
/// here. The platform is the projection's own field (issue #1042): the frame
/// copies it and re-parses no subscription URL, and the Client state's memo
/// re-parses the URLs only when the checked set changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiFeedsProjection {
    /// The shared collection-scoped entry-list projection: the collection
    /// selector, the selection's entry rows, the core's selected entry, and
    /// its Hero.
    pub list: GuiEntryListProjection<GuiFeedsHero>,
    /// The Feed platform every checked subscription shares
    /// (gui-library-header-service-marks design D2): `None` for All, for a
    /// mixed or generic check set, and for an empty one, where the header
    /// keeps the RSS mark.
    pub platform: Option<FeedPlatform>,
    /// The feed entry playing at the playhead (design D6), in the row id form.
    /// The window marks the row whose id it equals. `None` while idle.
    pub playing_entry_id: Option<String>,
}

impl GuiCore {
    /// The Feeds projection the GUI Library panel paints (row 11.1): the
    /// collection selector, the selection's entry rows in the list's sort
    /// order, the selected entry, and its Hero.
    #[must_use]
    pub fn gui_feeds_projection(&mut self) -> GuiFeedsProjection {
        feeds_projection(&mut self.app, &mut self.gui)
    }
}

/// The Feeds projection the GUI Library panel paints (row 11.1): the
/// collection selector, the selection's entry rows in the list's sort order,
/// the selected entry, and its Hero. A Client with no configured subscription
/// projects the empty projection, as the frame's gate excludes that
/// destination anyway. The selection's entries are built once and sorted
/// once; the rows and the Hero lookup read the sorted list, so the frame never
/// rebuilds it.
#[must_use]
pub(crate) fn feeds_projection(app: &mut App, gui: &mut GuiClientState) -> GuiFeedsProjection {
    if !super::feeds::feeds_present(app) {
        return GuiFeedsProjection::default();
    }
    let sort_frame = super::list_sort::list_sort_frame(app, gui, GuiSortTarget::Feeds);
    let sort = sort_frame.active;
    let collections = super::collection_command::collections(app, gui, GuiCollectionTarget::Feeds);
    // The platform the checked set decides (issue #1042): recomputed only
    // when the set changes — a set the memo answers is not re-parsed. The
    // set is the memo's whole key, so an equal set cannot have a different
    // platform.
    let cached_platform = gui
        .feeds_platform
        .as_ref()
        .filter(|(cached, _)| *cached == collections)
        .map(|(_, platform)| *platform);
    let platform = if let Some(platform) = cached_platform {
        platform
    } else {
        let platform = gui_feeds_platform(&collections);
        gui.feeds_platform = Some((collections.clone(), platform));
        platform
    };
    let (rows, selected, selected_entry) = {
        let mut entries = super::feeds::feeds_entries(app, gui);
        sort_feeds_entries(&mut entries, sort);
        let layout = list_layout(app, gui, GuiLayoutList::Feeds);
        let rows = feeds_rows(app, &entries, sort, layout);
        let selected = feeds_selected(gui, &rows);
        let selected_entry = selected
            .as_deref()
            .and_then(GuiFeedEntryId::decode)
            .and_then(|id| {
                entries
                    .iter()
                    .find(|known| feed_entry_matches(known, &id))
                    .copied()
                    .cloned()
            });
        (rows, selected, selected_entry)
    };
    let hero = selected_entry.as_ref().map(|entry| feeds_hero(app, entry));
    GuiFeedsProjection {
        list: GuiEntryListProjection {
            collections,
            loading: app.feeds_state().loading,
            failed: false,
            rows,
            sort: Some(sort_frame),
            selected,
            hero,
        },
        platform,
        playing_entry_id: super::marks::playing_feed_entry_id(app),
    }
}

/// Order the selection's entries by the list's sort (row 11.1, design D6), in
/// place. Find in Library reads the same order (change
/// `expand-global-search-services` row 4.1) to land on the entry the list
/// paints first, so a landing and a painted list cannot disagree.
fn sort_feeds_entries(entries: &mut [&FeedEntry], sort: GuiListSort) {
    if sort.is_name_sort() {
        entries.sort_by_cached_key(|entry| feeds_name_sort_key(entry));
    } else {
        entries.sort_by(|left, right| feeds_date_order(sort, left, right));
    }
}

/// The key the Feeds name sort compares (design D6): the entry title's own sort
/// key first, then the date newest, then the entry's identity, so two entries of
/// one title keep the newest first.
fn feeds_name_sort_key(
    entry: &FeedEntry,
) -> (String, bool, std::cmp::Reverse<u64>, String, String) {
    (
        gui_title_sort_key(&entry.title),
        entry.pub_date_secs.is_none(),
        std::cmp::Reverse(entry.pub_date_secs.unwrap_or_default()),
        entry.feed_id.clone().unwrap_or_default(),
        entry.guid.clone(),
    )
}

/// The order the Feeds date sorts put two entries in: the sort's own date rule,
/// then the entry's identity.
fn feeds_date_order(sort: GuiListSort, left: &FeedEntry, right: &FeedEntry) -> std::cmp::Ordering {
    sort.compare_date(left.pub_date_secs, right.pub_date_secs)
        .then_with(|| feeds_identity(left).cmp(&feeds_identity(right)))
}

/// The fact that breaks a tie under every Feeds sort: the subscription's URL,
/// then the entry's `guid`.
fn feeds_identity(entry: &FeedEntry) -> (&str, &str) {
    (
        entry.feed_id.as_deref().unwrap_or_default(),
        entry.guid.as_str(),
    )
}

/// The first entry the Feeds list paints for the checked selection (change
/// `expand-global-search-services` row 4.1): the entry the active sort puts
/// first, read through the same order the projection paints with, as the least
/// entry instead of by sorting the whole list. A minimum keeps the first of two
/// entries the order calls equal, as the stable sort does.
pub(in crate::gui_core::gui_library) fn first_listed_feed_entry(
    app: &App,
    gui: &GuiClientState,
) -> Option<String> {
    let sort = super::list_sort::list_sort_frame(app, gui, GuiSortTarget::Feeds).active;
    let entries = super::feeds::feeds_entries(app, gui);
    let first = if sort.is_name_sort() {
        entries
            .iter()
            .copied()
            .min_by_key(|entry| feeds_name_sort_key(entry))
    } else {
        entries
            .iter()
            .copied()
            .min_by(|left, right| feeds_date_order(sort, left, right))
    };
    first.map(feed_entry_row_id)
}

/// The Feeds collection selector's catalog (row 11.1): each configured
/// subscription by its name in the tab's order, keyed by its URL.
pub(in crate::gui_core::gui_library) fn feeds_subscriptions(app: &App) -> Vec<(String, String)> {
    app.feeds_state()
        .subscriptions
        .iter()
        .map(|subscription| (subscription.url.clone(), subscription.name.clone()))
        .collect()
}

/// The selection's entry rows (row 11.1; gui-collection-dropdown design D2,
/// D4): the projection has already ordered the entries by the list's sort,
/// and these rows carry that order as it is, with the rail letter a name sort
/// gives each row (design D6).
fn feeds_rows(
    app: &App,
    entries: &[&FeedEntry],
    sort: GuiListSort,
    layout: Option<GuiListLayout>,
) -> Vec<GuiFeedsRow> {
    entries
        .iter()
        .map(|entry| feeds_row(app, entry, sort, layout))
        .collect()
}

/// The row id an entry's Feeds row carries (design D6): the entry's
/// `GuiFeedEntryId`, encoded, with an entry that has no feed id using the empty
/// feed. The Feeds rows and the playing-entry mark both read it, so they agree.
pub(crate) fn feed_entry_row_id(entry: &FeedEntry) -> String {
    GuiFeedEntryId::new(
        entry.feed_id.clone().unwrap_or_default(),
        entry.guid.clone(),
    )
    .encode()
}

/// One row of the active list (row 11.1): the TUI feed row's facts — the entry
/// title with its subscription's name staying under it, the publish date
/// filling the Date column, and the duration filling the Duration column — with
/// the row's played state, the rail letter a name sort gives it (design D6),
/// the art its artwork policy declares (gui-delineated-rows design D5: none, so
/// the row is the no-source state), and the media kind that state shows.
fn feeds_row(
    app: &App,
    entry: &FeedEntry,
    sort: GuiListSort,
    layout: Option<GuiListLayout>,
) -> GuiFeedsRow {
    GuiFeedsRow {
        id: feed_entry_row_id(entry),
        title: entry.title.clone(),
        subtitle: feeds_subscription_name(app, entry.feed_id.as_deref()).map(str::to_string),
        date: row_date(entry.pub_date_secs),
        duration: entry_duration(entry),
        description: None,
        state: MediaSemanticState::from_feed_entry(entry),
        sort_letter: sort.rail_letter(&entry.title),
        art: row_art(app, layout, feed_row_source(entry).as_ref()),
        media: feed_media_kind(entry),
    }
}

/// The row's Duration column (design D8): the entry's total duration in the
/// list's short form, whatever position the entry holds — a feed row never
/// paints time left. `None` when the entry carries no duration.
fn entry_duration(entry: &FeedEntry) -> Option<String> {
    let ticks = i64::try_from(entry.duration_ticks?).unwrap_or(i64::MAX);
    (ticks > 0).then(|| fmt_duration_short(ticks / TICKS_PER_SECOND))
}

/// The entry the Hero shows (row 11.1): the core's pick while the active
/// list still carries it, else none, so the Hero is hidden.
fn feeds_selected(gui: &GuiClientState, rows: &[GuiFeedsRow]) -> Option<String> {
    super::feeds::feeds_picked_entry(gui, |picked| rows.iter().any(|row| row.id == picked))
        .map(str::to_string)
}

/// The selected entry's Hero (row 11.1): the D1 feed builder's facts, the
/// subscription name as the parent, and the entry's thumbnail or channel cover
/// artwork when declared by the feed.
fn feeds_hero(app: &mut App, entry: &FeedEntry) -> GuiFeedsHero {
    let content = hero_content_feed(entry);
    let parent = feeds_subscription_name(app, entry.feed_id.as_deref()).map(str::to_string);
    let art = match content.facts.artwork.source.as_ref() {
        Some(ArtworkSource::FeedImage { url }) => Some(super::artwork::feed_image_art(app, url)),
        _ => None,
    };
    let art_shape = artwork_shape(super::artwork::hero_shape(
        app,
        content.facts.artwork.shape,
        art.as_ref(),
    ));
    GuiFeedsHero {
        title: content.facts.title.clone(),
        parent,
        facts: hero_facts_feed(entry),
        art_shape,
        art,
    }
}

/// The name of the subscription `feed_id` names (row 11.1), or `None` when
/// the tab no longer holds it.
fn feeds_subscription_name<'a>(app: &'a App, feed_id: Option<&str>) -> Option<&'a str> {
    let feed_id = feed_id?;
    app.feeds_state()
        .subscriptions
        .iter()
        .find(|subscription| subscription.url == feed_id)
        .map(|subscription| subscription.name.as_str())
}

/// Whether `entry` is the one `id` names (row 11.1): the subscription's URL
/// and the entry's `guid`, both — the pair two subscriptions' entries can
/// share half of. An entry the fetch stamped no identity on matches an empty
/// subscription URL.
pub(in crate::gui_core::gui_library) fn feed_entry_matches(
    entry: &FeedEntry,
    id: &GuiFeedEntryId,
) -> bool {
    entry.feed_id.as_deref().unwrap_or_default() == id.feed_id() && entry.guid == id.guid()
}
