//! Tests of the GUI Library's Music collection store and its projection
//! (add-gui-library-panel design D5, rows 3.2 and 3.3): a selected group's
//! albums land in the store outside `nav_stack`, a loaded group is not fetched
//! again, one failing group keeps the other groups' albums, and the projection
//! unions the selected groups' artists with their facts. The group store's
//! refetches (gui-list-header-buttons design D8) keep a loaded group's albums
//! until their landing and report a failed refresh. The Emby boundary is the
//! in-memory mock transport, so no request leaves the process. The group store's
//! fetch lifecycle tests live in the `store` child module, and the selection and
//! union tests in the `selection` child module. The Hero's and the warm window's
//! tests live in the `projection` child module, and the presented destinations'
//! tests in the `destinations` child module.

use mbv_queue::ServiceKind;
use std::io::ErrorKind;

use super::*;
use crate::gui_core::gui_library::GuiGroupAlbums;
use crate::gui_core::gui_library::GuiMusicArtistPagePick;
use crate::gui_core::gui_library::install_library_collection;
use mbv_emby_model::TICKS_PER_SECOND;
use mbv_music_model::MusicAlbum;
use mbv_net::mock_http::MockHttp;
use mbv_ui_model::browse::{BrowseResting, ServerRows};

mod aggregate_music;
mod aggregate_shows_loads;
mod aggregate_shows_union;
mod aggregate_union;
mod aggregate_union_loads;
mod artist_page;
mod audiobooks_podcasts_feeds_resolve;
mod branch_facts;
mod destinations;
mod home_emby_resolve;
mod launch;
mod music_resolve;
mod projection;
mod queued_at;
mod row_shuffle;
mod search_hero_resolve;
mod selection;
mod shows_resolve;
mod store;
mod subsonic_go_to_library;
mod subsonic_music;

const LIB_ID: &str = "lib-music";
const HIPHOP: &str = "grp-hiphop";
const SOUL: &str = "grp-soul";

/// One album of a group's listing, as the mock transport returns it.
const ALBUMS: &str = r#"{"Items":[{"Id":"alb-ill","Name":"Licensed to Ill","Type":"MusicAlbum"},{"Id":"alb-paul","Name":"Paul's Boutique","Type":"MusicAlbum"}],"TotalRecordCount":2}"#;

/// One album of a second group's listing, with ids the first group's list does
/// not hold, so a union assertion can tell the two lists apart.
const SOUL_ALBUMS: &str = r#"{"Items":[{"Id":"alb-3ft","Name":"3 Feet High and Rising","Type":"MusicAlbum"}],"TotalRecordCount":1}"#;

/// A group row of a music group level.
fn group_item(id: &str, name: &str) -> mbv_emby_model::EmbyItem {
    let mut item = make_item(name, "MusicArtist");
    item.id = id.to_string();
    item.is_folder = true;
    item
}

/// A browse level over `items`, hanging off `parent_id`.
fn level(parent_id: &str, title: &str, items: Vec<mbv_emby_model::EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: parent_id.to_string(),
        title: title.to_string(),
        items,
        rows: ServerRows::new(0),
        resting: BrowseResting::new(0, 0),
        item_types: None,
        unplayed_only: false,
        sort_by: "SortName".to_string(),
        sort_order: "Ascending".to_string(),
        loading: false,
        all_items: None,
        letter_filter: None,
        tv_content_mode: None,
    }
}

/// A stub `App` whose Emby runtime holds a client over `http`, with a grouped
/// Music library active: the group level holds Hip-Hop and Soul, and the album
/// level holds Hip-Hop's.
fn app_with_music_groups(http: &MockHttp) -> App {
    let mut app = make_app_stub();
    let mut config = app.config_for_test(|config| config.clone());
    config.server_url = "http://127.0.0.1:1".into();
    install_test_emby(&mut app, config);
    let client = app
        .cached_emby_client_for_test()
        .expect("the installed setup holds a client")
        .with_test_agent(http.agent());
    app.adopt_ready_emby_client_for_test(client);
    app.seed_music_levels_for_test(&["group", "album"]);
    let mut library = make_item("Music", "CollectionFolder");
    library.id = LIB_ID.into();
    library.collection_type = "music".into();
    let mut tab = LibraryTab::new(library);
    tab.nav_stack.push(level(
        LIB_ID,
        "Music",
        vec![group_item(HIPHOP, "Hip-Hop"), group_item(SOUL, "Soul")],
    ));
    tab.nav_stack.push(level(HIPHOP, "Hip-Hop", Vec::new()));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// Select `group_id` for the stub's Music library as its one checked group
/// (one group is always selected). The fetch it started lands through
/// `land_one_group`, as a Client tick drains it. The selection installs
/// directly, so these store tests read the one-group rule the collection
/// commands build on.
fn select_group(app: &mut App, group_id: &str) {
    crate::gui_core::test_support::stub_gui_state(|state| {
        install_library_collection(
            app,
            state,
            MusicDestination::emby(0),
            GuiCollectionSet::Checked(vec![group_id.to_string()]),
        );
    });
}

/// One album as the store holds it, with the display artist and year the
/// projection's facts come from.
fn stored_album(id: &str, name: &str, artist: &str, year: u32) -> MusicAlbum {
    MusicAlbum {
        id: id.to_string(),
        name: name.to_string(),
        artist: artist.to_string(),
        artist_refs: Vec::new(),
        year,
        child_count: None,
        cover_id: None,
    }
}

/// One cached track of an album, `seconds` long.
fn cached_track(id: &str, name: &str, number: i64, seconds: i64) -> mbv_emby_model::EmbyItem {
    let mut item = make_item(name, "Audio");
    item.id = id.to_string();
    item.media_type = "Audio".to_string();
    item.index_number = number;
    item.runtime_ticks = seconds * TICKS_PER_SECOND;
    item
}

/// The first artist row of the Music projection's tree, in paint order: the
/// first collection's first artist, which is the artist a single-collection
/// fixture's pick names.
fn first_artist(projection: &GuiMusicProjection) -> &GuiMusicArtist {
    projection
        .collection_artists
        .first()
        .and_then(|collection| collection.artists.first())
        .expect("the projection lists an artist")
}

/// The page pick a press on that first artist row stores (change
/// `tree-accordion-library-roots` design D5): the collection that paints the
/// row and the artist's stable identity inside it.
fn first_artist_pick(projection: &GuiMusicProjection) -> GuiMusicArtistPagePick {
    let collection = projection
        .collection_artists
        .first()
        .expect("the projection lists a collection");
    GuiMusicArtistPagePick {
        collection: collection.key.clone(),
        artist_key: first_artist(projection).artist_key.clone(),
    }
}

/// A stub `App` with Hip-Hop and Soul selected and both groups' album lists
/// already in the store, so a projection test reads the projection alone.
fn app_with_stored_groups(hiphop: Vec<MusicAlbum>, soul: Vec<MusicAlbum>) -> App {
    let http = MockHttp::new();
    let app = app_with_music_groups(&http);
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_groups.insert(
            MusicDestination::emby(0),
            GuiCollectionSelection {
                set: GuiCollectionSet::Checked(vec![HIPHOP.to_string()]),
            },
        );
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(HIPHOP.to_string(), GuiGroupAlbums::Loaded(hiphop));
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(SOUL.to_string(), GuiGroupAlbums::Loaded(soul));
    });
    app
}

/// A stub `App` whose two collections hold the same artist with one album each
/// (change `tree-accordion-library-roots` design D5): Hip-Hop's row for Beastie
/// Boys holds `alb-ill`, and Soul's row holds `alb-soul`, so a collection-scoped
/// act names one album where the union names both.
fn app_with_one_artist_per_collection() -> App {
    app_with_stored_groups(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        vec![stored_album("alb-soul", "Soul Album", "Beastie Boys", 1989)],
    )
}

/// Drain one started group's fetch completion, the GUI tick's Client-event
/// drain over the mocked transport's answer (design D5, task 8.3): the result
/// rides the channel `GuiCore` owns, and its mark installs in the GUI state
/// the tests keep beside the `App`.
fn land_one_group(app: &mut App) {
    crate::gui_core::test_support::wait_for_client_event(app);
}

/// The saved identity of the stub's Grouped Music library, as the launch file
/// carries it.
fn saved_music_identity() -> mbv_config::TabIdentity {
    mbv_config::TabIdentity::ServiceLibrary {
        kind: mbv_queue::ServiceKind::Emby,
        library_id: LIB_ID.to_string(),
    }
}
