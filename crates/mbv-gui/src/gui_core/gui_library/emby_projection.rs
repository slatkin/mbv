//! The GUI Library's plain Emby-library projection (add-gui-library-panel
//! design D12, the USER-APPROVED GUI Emby-library design, row 8.1): a plain
//! library's flat list — the server's name order under the Title sort, else
//! the date order — with its rail letters under a name sort and no pills, an
//! aggregate's member union, the core's selected row, and the selected row's
//! Hero — the shared Emby hero producer's facts with no Workspace. The row and
//! label rules are the TUI's own (`row_for` and the All view's gutter,
//! `crates/mbv-components/src/emby_library_content.rs`), so the two Clients
//! cannot drift, and the projection reads `App` data only. Each row carries
//! the shared play state the one Emby derivation names
//! (`MediaSemanticState::from_emby`, gui-emby-row-played-marks design D1):
//! collections included, and music ordinary through the derivation's music
//! exception. A feed-view `homevideos` library paints its group tree instead
//! ([`feed_tree`], change `homevideos-grouped-tree-view` design D1), so this
//! projection carries no list for it.
//!
//! `rows` holds one list row's shape: the plain, Favourites, and tree row
//! builders with the item facts and art they read.

mod feed_tree;
pub(super) mod neutral;
pub(super) mod resolve;
pub(super) mod rows;
pub(super) mod summary;

pub(in crate::gui_core::gui_library) use self::feed_tree::keys::summary_video as feed_summary_video;
pub(in crate::gui_core::gui_library) use self::feed_tree::select_row as select_feed_tree_row;
pub(in crate::gui_core::gui_library) use self::summary::item_id as summary_item_id;

use mbv_emby_model::EmbyItem;
use mbv_ui_model::library_hero::ArtworkSource;
use mbv_ui_model::library_hero::producers::hero_content_emby;
use mbv_ui_model::media_list::MediaSemanticState;

use self::rows::plain_row;
use super::GuiLibraryArtwork;
use super::GuiListSortFrame;
use super::GuiSortTarget;
use super::artwork::{GuiRowArt, GuiRowMediaKind};
use super::collection::GuiCollections;
use super::hero_facts::{GuiCastMember, GuiHeroFacts, hero_cast_emby, hero_facts_emby};
use super::home::{GuiArtShape, artwork_shape};
use super::library_presentation::library_presentation;
use super::library_view::GuiLibraryView;
use super::list_layout::{GuiLayoutList, GuiListLayout, list_layout};
use super::movies_projection::is_movies_library;
use super::movies_projection::keys::{is_summary_row, movies_item_id};
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;
use mbv_ui_model::sort_filter::effective_sort_str;

/// One row's kind (row 8.1): `Collection` when the row is a folder or a
/// boxset — the container the folder-play rule expands — and `Media` on a
/// playable leaf, mirroring the Home rows' shared vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiEmbyRowKind {
    Collection,
    Media,
}

/// One row of the plain Emby-library list (row 8.1). The identity is the
/// stable Service id a select or play command sends, never a row position.
/// The row carries the shared play state (gui-emby-row-played-marks design
/// D1): the one derivation the TUI's rows use
/// (`MediaSemanticState::from_emby`), collections included, and music
/// ordinary through `from_emby`'s music exception.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiEmbyRow {
    /// The row's stable identity.
    pub id: String,
    /// The row's primary label: the TUI browse row's primary, with a
    /// folder's item-count decoration (`Name · N items`, `Name [count]`).
    pub title: String,
    /// The row's secondary label: the feed tree's programme, the root
    /// folder the item sits in, which stays under the title (design D8). `None`
    /// on a plain Emby list and its Favourites, whose facts ride the Fact
    /// columns.
    pub subtitle: Option<String>,
    /// The row's production year (design D8): the Year column's fact on a plain
    /// Emby list and its Favourites. `None` when the item carries no year.
    pub year: Option<String>,
    /// The row's short date-added text (`day month`, `row_date` over Emby's
    /// `DateCreated`): the Date column's fact, and the feed tree's date trail. `None`
    /// when the item carries no parseable `date_added`.
    pub date: Option<String>,
    /// The row's runtime in the list's short form (design D8). `None` when the
    /// item carries no runtime.
    pub runtime: Option<String>,
    /// The row's genres joined with `/`, the user-facing genre-list convention
    /// (design D8). `None` when the item carries no genre.
    pub genre: Option<String>,
    /// The row's description line (design D8): the item's overview as the shared
    /// cleaner leaves it. `None` when that cleans to nothing.
    pub description: Option<String>,
    /// The row's rail letter (design D6): the first letter of the
    /// article-stripped sort name, or `#`. Set exactly while the list's sort
    /// is a name sort, so a date-ordered list shows no rail.
    pub sort_letter: Option<char>,
    /// The row's kind.
    pub kind: GuiEmbyRowKind,
    /// The row's art (gui-delineated-rows design D4).
    pub art: GuiRowArt,
    /// The media kind the row shows when it has no image (design D4).
    pub media: GuiRowMediaKind,
    /// The row's shared play state (gui-emby-row-played-marks design D1):
    /// the one derivation the TUI's rows use, collections included, music
    /// ordinary through the derivation's exception.
    pub state: MediaSemanticState,
}

/// The Hero heart's facts (emby-favourites design D10): the id the press
/// names and the state the heart shows. One type serves every Emby Hero, so
/// the plain, Shows, Favourites, and Home Heroes wire the same control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiHeroHeart {
    /// The item the press favourites or unfavourites.
    pub item_id: String,
    /// Whether the item is a favourite: the heart paints filled while this
    /// holds, empty while it does not.
    pub favourite: bool,
}

impl GuiHeroHeart {
    /// The heart facts of one item (design D10, D11): `Some` exactly when the
    /// item supports favourites, so an unsupported item's Hero paints no
    /// heart. The Grouped Music exclusion never reaches here, because the
    /// Music destination's Hero is not an Emby-item Hero of this kind.
    pub(crate) fn of_item(item: &EmbyItem) -> Option<Self> {
        item.supports_favourite().then(|| Self {
            item_id: item.id.clone(),
            favourite: item.is_favorite,
        })
    }
}

/// The Hero's facts for the selected row (row 8.1): the item's facts as the
/// D1 builders split them — header pills and labelled rows — the movie's
/// cast, and the artwork at the artwork policy's chain. A plain Emby-library
/// Hero has no Workspace, so none rides here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiEmbyHero {
    /// The hero's title.
    pub title: String,
    /// The item's facts (gui-hero-design-polish design D1): the header
    /// band's pills and the detail block's labelled rows, each in paint
    /// order.
    pub facts: GuiHeroFacts,
    /// The cleaned overview text, when the item's payload carries one.
    pub overview: Option<String>,
    /// The artwork box the Hero reserves: the shape the destination's List
    /// layout names (design D11 of `gui-library-first-layout`), else the
    /// artwork policy's declared shape (`emby_artwork_policy`). The fetched
    /// image's own pixels re-arm it either way.
    pub art_shape: GuiArtShape,
    /// The Hero's artwork, fetched through the image cache at the chain the
    /// destination's List layout names. `None` when the item declares no image
    /// source, and on an audio item's Thumbnails Hero (design D11); the window
    /// content paints its own placeholder there.
    pub art: Option<GuiLibraryArtwork>,
    /// The movie's cast members (design D6 of `gui-library-first-layout`;
    /// user request 2026-12-08): the
    /// people that are not directors, in the order Emby gives. Empty when the
    /// item is not a movie or carries no people. The core fetches no cast
    /// photo, so a name is all a member carries.
    pub cast: Vec<GuiCastMember>,
    /// The heart control's facts (emby-favourites design D10): the item's id
    /// and favourite state, present exactly when the item supports
    /// favourites. `None` for an item whose type never favourites, which
    /// paints no heart in place of a disabled one.
    pub heart: Option<GuiHeroHeart>,
}

/// The plain Emby-library projection the GUI Library panel paints (row 8.1):
/// the active list's rows, the core's selected row, and its Hero.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiEmbyProjection {
    /// The library's display name: the list header's title, so the column
    /// names the library it holds as the TUI's panel header does.
    pub library_name: String,
    /// The destination's collection selector (gui-collection-dropdown design
    /// D6): `Some` on a non-Music aggregate destination, with All and every
    /// member library in catalog order with its checked flag; `None` on a
    /// plain library, whose rail replaces the collection selector.
    pub collections: Option<GuiCollections>,
    /// The selected collection's names the list's filter placeholder reads
    /// (design D10): the aggregate's checked members' names, and nothing on a
    /// plain library, whose list is the whole library.
    pub collection_names: Vec<String>,
    /// Whether the active list has not landed yet: the root-list store's
    /// fetch on a plain library, a member still loading on an aggregate.
    pub loading: bool,
    /// Whether the root-list fetch failed (row 8.1): a plain library's store
    /// names its own failure, and a failed aggregate member names one.
    pub failed: bool,
    /// The destination's one active view (emby-favourites design D5): All or
    /// Favourites, All the default.
    pub view: GuiLibraryView,
    /// The active list's rows in the list's order: a plain library's root
    /// list — the server's `SortName` order under the Title sort, else the
    /// date order — and an aggregate's member union.
    pub rows: Vec<GuiEmbyRow>,
    /// The active list's sort control (design D7): the target a press names,
    /// its active sort, and the choices the library offers.
    pub sort: Option<GuiListSortFrame>,
    /// The core's selected row (design D2, row 8.1): the row the select
    /// command last named while the list still carries it, else the first
    /// row — the Hero default, so the Hero paints as soon as a list lands.
    /// `None` while the list holds no row.
    pub selected: Option<String>,
    /// The selected row's Hero facts; `None` while no row is selected.
    pub hero: Option<GuiEmbyHero>,
    /// The library's Favourites list (emby-favourites design D6), carried
    /// while the destination's view is Favourites and `None` otherwise: the
    /// list the destination paints in place of the All list, with its own
    /// rows, loading flag, pick, and Hero.
    pub favourites: Option<super::favourites::GuiFavouritesProjection>,
}

impl GuiCore {
    /// The plain Emby-library projection the GUI Library panel paints (row
    /// 8.1): the active list's rows, the selected row, and its Hero. A
    /// `lib_idx` that names no plain Emby library projects the empty
    /// projection, as the frame's gate excludes that destination anyway, and
    /// so does a feed-view `homevideos` library, whose group tree is the
    /// section's own (change `homevideos-grouped-tree-view` design D1).
    #[must_use]
    pub fn gui_emby_projection(&mut self, lib_idx: usize) -> GuiEmbyProjection {
        if !super::emby::emby_library(&self.app, lib_idx)
            || self.app.is_feed_home_video_library(lib_idx)
        {
            return GuiEmbyProjection::default();
        }
        if super::library_view::paints_favourites(&self.gui, lib_idx) {
            return self.emby_favourites_projection(lib_idx);
        }
        let mut projection = if super::emby_aggregate::is_member_aggregate(&self.app, lib_idx) {
            self.emby_aggregate_projection(lib_idx)
        } else {
            self.emby_plain_projection(lib_idx)
        };
        self.warm_emby_hero_neighbours(lib_idx, &projection);
        // A summary panel card's press highlights the panel alone (change
        // `library-summary-panel` design D7): the flat list paints no selected
        // row while the stored pick is the card's, and the Hero keeps the movie
        // the card names.
        if summary_card_pick(&self.gui, lib_idx, projection.selected.as_deref()) {
            projection.selected = None;
        }
        projection
    }

    /// The plain Emby-library projection while the view is Favourites
    /// (emby-favourites design D6, D7): the library's own header facts and the
    /// favourites list, and no All row, selection, sort control, or Hero — the
    /// All stores keep what pressing All restores.
    fn emby_favourites_projection(&mut self, lib_idx: usize) -> GuiEmbyProjection {
        GuiEmbyProjection {
            library_name: self.emby_library_name(lib_idx),
            collections: None,
            collection_names: Vec::new(),
            loading: false,
            failed: false,
            view: GuiLibraryView::Favourites,
            rows: Vec::new(),
            sort: None,
            selected: None,
            hero: None,
            favourites: Some(super::favourites::favourites_projection(
                &mut self.app,
                &self.gui,
                lib_idx,
            )),
        }
    }

    /// Warm the Hero artwork of the rows neighbouring the picked one in the
    /// active list's order, through the shared navigation-idle gate (the TUI's
    /// cursor-neighbour rule, `App::fetch_nearby_movie_posters`, on the keys
    /// this Client's Hero paints instead of the list's). The pick's own art is
    /// the Hero's fetch, so the picked row is never warmed here.
    fn warm_emby_hero_neighbours(&mut self, lib_idx: usize, projection: &GuiEmbyProjection) {
        let Some(picked) = projection.selected.as_deref() else {
            return;
        };
        let ids: Vec<&str> = projection.rows.iter().map(|row| row.id.as_str()).collect();
        let Some(picked_index) = ids.iter().position(|id| *id == picked) else {
            return;
        };
        let gui = &self.gui;
        super::artwork::warm_hero_neighbours(&mut self.app, &ids, picked_index, |app, id| {
            emby_hero_source(app, gui, lib_idx, id)
        });
    }

    /// The plain mode's projection (row 8.1): the root-list store's rows —
    /// the server's `SortName` order under the Title sort, else the date
    /// order — each with its rail letter only while the sort is a name sort,
    /// and no pill, and the selected row's Hero.
    fn emby_plain_projection(&mut self, lib_idx: usize) -> GuiEmbyProjection {
        let app = &self.app;
        let gui = &self.gui;
        let (items, loading, failed) = match gui.emby_roots.get(&lib_idx) {
            Some(super::GuiEmbyRootItems::Loaded(items)) => (items.as_slice(), false, false),
            Some(super::GuiEmbyRootItems::Loading) | None => (&[][..], true, false),
            Some(super::GuiEmbyRootItems::Failed) => (&[][..], false, true),
        };
        let sort_frame =
            super::list_sort::list_sort_frame(app, gui, GuiSortTarget::Library(lib_idx));
        let sort = sort_frame.active;
        let mut items: Vec<&EmbyItem> = items.iter().collect();
        // Under the Title sort the store's own `SortName` order stands
        // (design D6); the date sorts order the same items here, so no
        // fetch backs a sort change.
        if !sort.is_name_sort() {
            sort.sort_by_added(&mut items);
        }
        let layout = list_layout(app, gui, GuiLayoutList::Library(lib_idx));
        let rows: Vec<GuiEmbyRow> = items
            .into_iter()
            .map(|item| {
                plain_row(
                    app,
                    layout,
                    item,
                    sort.rail_letter(effective_sort_str(item)),
                )
            })
            .collect();
        let view = super::library_view::library_view(gui, lib_idx);
        let selected = self.emby_selected(lib_idx, &rows);
        let hero = self.emby_hero_for(lib_idx, selected.as_deref());
        GuiEmbyProjection {
            library_name: self.emby_library_name(lib_idx),
            collections: None,
            collection_names: Vec::new(),
            view,
            loading,
            failed,
            rows,
            sort: Some(sort_frame),
            selected,
            hero,
            favourites: None,
        }
    }

    /// The core's selected row (design D2, row 8.1; change
    /// `library-summary-panel` design D4): the stored pick while the destination
    /// still paints it — a flat-list row, or an item the summary panel's
    /// `Favourites` tab lists — else none, so the Hero is hidden.
    pub(in crate::gui_core::gui_library) fn emby_selected(
        &self,
        lib_idx: usize,
        rows: &[GuiEmbyRow],
    ) -> Option<String> {
        let selection = self.gui.emby_libs.get(&lib_idx)?;
        selection
            .picked_row
            .resolve(|picked| {
                rows.iter().any(|row| row.id == *picked)
                    || favourites_member(&self.app, &self.gui, lib_idx, picked).is_some()
            })
            .cloned()
    }

    /// The library's display name (row 8.1): the list header's title.
    fn emby_library_name(&self, lib_idx: usize) -> String {
        self.app
            .emby_library_name(lib_idx)
            .map(str::to_string)
            .unwrap_or_default()
    }

    /// The selected row's Hero, when the row paints one (row 8.1): the
    /// resolved row's own Hero gate, and the artwork fetched through the image
    /// cache at the chain the destination's List layout names.
    pub(in crate::gui_core::gui_library) fn emby_hero_for(
        &mut self,
        lib_idx: usize,
        selected: Option<&str>,
    ) -> Option<GuiEmbyHero> {
        let item = emby_item(&self.app, &self.gui, lib_idx, selected?)?;
        hero_item(&self.app, lib_idx, &item).then(|| self.hero(lib_idx, &item))
    }

    /// The selected row's Hero facts (row 8.1): the item's facts as the D1
    /// builders split them, with the artwork fetched through the image cache
    /// at the chain the destination's List layout names and the movie's cast
    /// built through the shared cast helper.
    fn hero(&mut self, lib_idx: usize, item: &EmbyItem) -> GuiEmbyHero {
        let presentation = library_presentation(&self.app, &self.gui, lib_idx);
        let layout =
            super::movies_projection::hero_layout(&self.app, &self.gui, lib_idx, presentation);
        emby_hero(&mut self.app, layout, item)
    }
}

/// Whether the flat list's selected row is a summary panel card's pick (change
/// `library-summary-panel` design D7): the stored band names both the item the
/// list highlights and a card's own key, so the panel alone paints it.
fn summary_card_pick(gui: &GuiClientState, lib_idx: usize, selected: Option<&str>) -> bool {
    let Some(selected) = selected else {
        return false;
    };
    gui.emby_libs
        .get(&lib_idx)
        .and_then(|selection| selection.picked_band.as_deref())
        .is_some_and(|band| summary_row_item(band) == Some(selected))
}

/// The item a summary panel card's key names (change `library-summary-panel`
/// design D4, D7), over every destination whose panel this projection's flat
/// list attaches: the Movies tree's card keys — never its letter rows, which the
/// tree highlights — and the plain library's own.
fn summary_row_item(row: &str) -> Option<&str> {
    movies_item_id(row)
        .filter(|_| is_summary_row(row))
        .or_else(|| summary_item_id(row))
}

/// The favourites store's item `item_id` names in `lib_idx` (change
/// `library-summary-panel` design D4): the summary panel's `Favourites` tab
/// paints those rows beside the flat list, so a card's item resolves without the
/// destination's view being Favourites.
pub(in crate::gui_core::gui_library) fn favourites_member(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    item_id: &str,
) -> Option<(usize, EmbyItem)> {
    super::favourites::favourites_item(gui, app.emby_library_id(lib_idx)?, item_id)
        .map(|item| (lib_idx, item))
}

/// The Hero facts for one Emby item (row 8.1; emby-favourites design D6): the
/// item's facts as the D1 builders split them, the artwork fetched through the
/// image cache at the chain `layout` names (design D11 of
/// `gui-library-first-layout`), and the item's cast. It paints no `hero_item`
/// gate, so a Series, a `BoxSet`, an album, or an artist paints a Hero — the
/// Favourites list's rule, where every row paints one.
pub(in crate::gui_core::gui_library) fn emby_hero(
    app: &mut App,
    layout: Option<GuiListLayout>,
    item: &EmbyItem,
) -> GuiEmbyHero {
    let content = hero_content_emby(item);
    let artwork = super::artwork::layout_hero_artwork(layout, item, content.facts.artwork);
    let art = super::artwork::emby_hero_art(app, artwork.source.as_ref());
    let cast = hero_cast_emby(item);
    GuiEmbyHero {
        title: content.facts.title.clone(),
        facts: hero_facts_emby(item),
        overview: content.overview.clone(),
        art_shape: artwork_shape(super::artwork::hero_shape(app, artwork.shape, art.as_ref())),
        art,
        cast,
        heart: GuiHeroHeart::of_item(item),
    }
}

/// The Emby item a command names (row 8.1): the active list's rows — the feed
/// tree's cached videos, the root-list store's rows in plain mode. `None` when
/// no row carries the id, so a stale command plays nothing. It reads only the core's
/// Emby library state, so it is a core function the Hero's neighbour warm and
/// the play and select paths reach through the App they already have.
pub(crate) fn emby_item(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    item_id: &str,
) -> Option<EmbyItem> {
    emby_item_member(app, gui, lib_idx, item_id).map(|(_, item)| item)
}

/// The Emby row a play or add command names, with the member library whose
/// route the Owner's play or add resolves (`aggregate-libraries` design D7):
/// the row's own member for a non-Music aggregate destination, the library
/// itself otherwise.
pub(crate) fn emby_item_member(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    item_id: &str,
) -> Option<(usize, EmbyItem)> {
    // While the library's view is Favourites the painted rows are the
    // favourites list's (emby-favourites design D6), so the id resolves there
    // and nowhere else of this library's.
    if super::library_view::paints_favourites(gui, lib_idx) {
        return super::favourites::favourites_item(gui, app.emby_library_id(lib_idx)?, item_id)
            .map(|item| (lib_idx, item));
    }
    if app.is_feed_home_video_library(lib_idx) {
        return feed_tree_item(app, gui, lib_idx, item_id).map(|item| (lib_idx, item));
    }
    if super::emby_aggregate::is_member_aggregate(app, lib_idx) {
        return super::emby_aggregate::union_item(app, gui, lib_idx, item_id)
            .or_else(|| favourites_member(app, gui, lib_idx, item_id));
    }
    // The summary panel's `Favourites` tab lists the library's favourites
    // beside the flat list (change `library-summary-panel` design D4), and a
    // favourite row can be an item the root listing does not hold — an episode,
    // a song, a Series — so the store resolves it too.
    super::emby::stored_emby_root_items(gui, lib_idx)
        .find(|item| item.id == item_id)
        .cloned()
        .map(|item| (lib_idx, item))
        .or_else(|| favourites_member(app, gui, lib_idx, item_id))
}

/// The feed-view library's video a command names (change
/// `homevideos-grouped-tree-view` row 4.2): the item any cached group list
/// holds — the `All` list and every folder list — or a landed favourites row.
/// The tree paints each video under its own band, so a video the user opened
/// one group for resolves wherever its cache entry lives, and the group the
/// tree has open names no fetch of its own here.
fn feed_tree_item(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    item_id: &str,
) -> Option<EmbyItem> {
    if let Some(item) = super::emby::feed_cached_video(app, lib_idx, item_id) {
        return Some(item.clone());
    }
    super::favourites::favourites_item(gui, app.emby_library_id(lib_idx)?, item_id)
}

/// Whether the selected row paints a Hero (row 8.1): the TUI's own gate
/// (`hero_item`, `crates/mbv-components/src/emby_library_content.rs`). A folder
/// paints none, because the Hero describes an item and a folder is a
/// container; a Movies library additionally admits only a `Movie`, so a
/// `BoxSet` row — a collection — paints no Hero either. It reads only the
/// core's Emby library state, so it is a core function the Hero's neighbour
/// warm reaches through the App it already has.
pub(super) fn hero_item(app: &App, lib_idx: usize, item: &EmbyItem) -> bool {
    if item.is_folder {
        return false;
    }
    !is_movies_library(app, lib_idx) || item.item_type == "Movie"
}

/// The artwork source the Hero paints for `item_id`: the source the pick's Hero
/// fetches at the destination's stored List layout (design D11 of
/// `gui-library-first-layout`), and `None` for a row the Hero gate excludes — a
/// folder, or a non-`Movie` in a Movies library — or an id the App no longer
/// holds. It reads the layout and the policy source the Hero's own fetch reads,
/// so a warmed neighbour lands under the very key the next pick requests. It
/// reads only the core's Emby library state, so it is a core function the
/// Hero's neighbour warm reaches through the App it already has.
fn emby_hero_source(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    item_id: &str,
) -> Option<ArtworkSource> {
    let item = emby_item(app, gui, lib_idx, item_id)?;
    if !hero_item(app, lib_idx, &item) {
        return None;
    }
    let presentation = library_presentation(app, gui, lib_idx);
    let layout = super::movies_projection::hero_layout(app, gui, lib_idx, presentation);
    super::artwork::layout_hero_artwork(layout, &item, hero_content_emby(&item).facts.artwork)
        .source
}

/// The root listing's folders as borrowed `(id, name)` pairs (row 8.1): the
/// programme lookup's source and the folder bands' catalog — the listing the
/// group tree already holds. Empty while the listing has not landed. It reads
/// only the core's Emby library state, so it is a core function the tree
/// projection reaches through the `App` it already has.
pub(crate) fn root_folder_names(app: &App, lib_idx: usize) -> Vec<(&str, &str)> {
    app.emby_library_root_level(lib_idx)
        .map(|root| {
            root.items
                .iter()
                .filter(|item| item.is_folder)
                .map(|item| (item.id.as_str(), item.name.as_str()))
                .collect()
        })
        .unwrap_or_default()
}

/// Whether the feed-view library's root listing has not landed yet: the tree
/// paints the load line until the listing names its folder bands.
fn emby_root_loading(app: &App, lib_idx: usize) -> bool {
    app.emby_library_root_level(lib_idx)
        .is_none_or(|root| root.loading)
}
