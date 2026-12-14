//! The Music destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`), tested for identity and act only: each tree
//! row is keyed by its item, the album Hero's tracklist body is keyed by the
//! album and its tracks, and an artist pick shows the artist page keyed by that
//! artist. Each test reads the section a tick sent, so the frames are the ones
//! the window paints. The Emby answers are seeded on the App's Client-only
//! fetch channel and no request leaves the process (design D13).

use mbv_client_core::{ClientTickHost, LibraryFetchEvent, stub_app_with_queue_and_cmd_rx};
use mbv_gui::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame};
use mbv_gui::bridge::frame::library::GuiLibrarySection;
use mbv_gui::bridge::frame::list::GuiListFrame;
use mbv_gui::core_thread::CoreInput;
use mbv_gui::gui_core::GuiLibraryCommand;
use mbv_gui::gui_core::GuiMusicArtistPagePick;
use mbv_gui::gui_core::MusicDestination;
use mbv_gui::gui_core::test_support::GuiStateSeams;
use mbv_music_model::{MusicAlbum, MusicLibraryRef};
use mbv_net::mock_http::MockHttp;
use mbv_queue::ServiceKind;
use mbv_ui_model::music_grouping::ArtistKey;

use crate::{TestCore, test_core_with, test_emby_client};

/// The collection the fixtures load, as the Music library seeds it.
const HIPHOP: &str = "grp-hiphop";

/// The Music library the fixtures seed (`seed_gui_music_library_for_test`).
const MUSIC_LIB: &str = "lib-music";

/// One cached album tracklist: the album's id and its `(id, name, number,
/// seconds)` tracks.
type TrackSeed<'a> = (&'a str, &'a [(&'a str, &'a str, i64, i64)]);

/// One album as the projection reads it, with the display artist and release
/// year its row facts come from.
fn album(id: &str, name: &str, artist: &str, year: u32) -> MusicAlbum {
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

/// Two artists under two letters: Beastie Boys (`B`) with one album, and De La
/// Soul (`D`) with two.
fn two_artists() -> Vec<MusicAlbum> {
    vec![
        album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
        album("alb-3ft", "3 Feet High and Rising", "De La Soul", 1989),
        album("alb-dead", "De La Soul Is Dead", "De La Soul", 1991),
    ]
}

/// The first album's two tracks, in disc and track order.
const ILL_TRACKS: [(&str, &str, i64, i64); 2] = [
    ("trk-rhymin", "Rhymin & Stealin", 1, 248),
    ("trk-slow", "Slow Ride", 2, 200),
];

/// The first De La Soul album's one track.
const SOUL_TRACKS: [(&str, &str, i64, i64); 1] = [("trk-me", "Me Myself and I", 1, 230)];

/// The second De La Soul album's one track.
const DEAD_TRACKS: [(&str, &str, i64, i64); 1] = [("trk-talkin", "Talkin' Bout Hey Love", 1, 240)];

/// A core thread over a Music library whose collection holds `albums` and
/// the cached `tracks`, and the Library section the first tick sent: the
/// albums land on the App's Client-only fetch channel and that tick drains
/// them, so the section carries the lists the frames are minted from.
fn music_frames_core(
    albums: Vec<MusicAlbum>,
    tracks: &[TrackSeed<'_>],
) -> (TestCore, GuiLibrarySection) {
    let http = MockHttp::new();
    let (app, _cmd_rx) = stub_app_with_queue_and_cmd_rx(0);
    let mut test = test_core_with(app);
    let core = test.core.app_mut();
    core.seed_gui_music_library_for_test(test_emby_client(&http));
    core.seed_gui_music_albums_for_test(0, HIPHOP, &[]);
    for (album_id, album_tracks) in tracks {
        core.seed_gui_album_tracks_for_test(album_id, album_tracks);
    }
    core.send_library_fetch_event_for_test(LibraryFetchEvent::GroupAlbums {
        lib_idx: 0,
        library: MusicLibraryRef {
            service: ServiceKind::Emby,
            library_id: MUSIC_LIB.to_string(),
        },
        group_id: HIPHOP.to_owned(),
        result: Ok(albums),
    });
    assert!(test.core.step());
    let section = next_section(&mut test);
    (test, section)
}

/// Send one album pick, as the album row's press sends it, and return the
/// Library section the tick it runs sends: no album is picked on open, so the
/// Hero paints only after it.
fn show_album(test: &mut TestCore, album_id: &str) -> GuiLibrarySection {
    test.tx
        .send(CoreInput::Library(GuiLibraryCommand::ShowDetail {
            item_id: album_id.to_owned(),
        }))
        .unwrap();
    assert!(test.core.step());
    next_section(test)
}

/// Send one artist page pick, as the artist row's press sends it, and return
/// the Library section the tick it runs sends.
fn show_artist(test: &mut TestCore, artist_key: ArtistKey) -> GuiLibrarySection {
    test.tx
        .send(CoreInput::Library(GuiLibraryCommand::ShowArtist {
            dest: MusicDestination::emby(0),
            pick: GuiMusicArtistPagePick {
                collection: HIPHOP.to_owned(),
                artist_key,
            },
        }))
        .unwrap();
    assert!(test.core.step());
    next_section(test)
}

/// The Library section the tick just sent.
fn next_section(test: &mut TestCore) -> GuiLibrarySection {
    test.next_batch()
        .library
        .expect("the tick sends the Library section")
        .value
        .expect("Music presents a Library section")
}

/// One list's row keys in paint order.
fn keys(list: &GuiListFrame) -> Vec<&str> {
    list.rows.iter().map(|row| row.key.as_str()).collect()
}

/// The Hero's tracklist body.
fn tracklist_body(hero: &GuiHeroFrame) -> &GuiListFrame {
    match &hero.body {
        GuiHeroBodyFrame::Tracklist { list, .. } => list,
        GuiHeroBodyFrame::Workspace(_) | GuiHeroBodyFrame::None => {
            panic!("the Music Hero paints a tracklist body")
        }
    }
}

/// The collection prefix every row of the loaded collection carries (change
/// `tree-accordion-library-roots` design D5).
const HIPHOP_PREFIX: &str = "collection:grp-hiphop/";

/// Every tree row that stands for an item is keyed by that item's id inside its
/// collection, never by its position: the seeded artists, albums, and tracks
/// each appear once under their own encoding, in tree order, and the group's
/// collection row heads them. Beastie Boys holds one album, so its row is
/// flattened into that album and the album paints no row of its own (design
/// D9); De La Soul holds two and keeps its album rows.
#[test]
fn the_music_tree_keys_every_row_by_its_item() {
    let (_test, section) = music_frames_core(two_artists(), &[("alb-ill", &ILL_TRACKS)]);
    let item_keys: Vec<&str> = keys(&section.list)
        .into_iter()
        .filter_map(|key| key.strip_prefix(HIPHOP_PREFIX))
        .filter(|key| !key.starts_with("letter:"))
        .collect();

    assert_eq!(
        keys(&section.list).first().copied(),
        Some("collection:grp-hiphop"),
        "the group's collection row heads its tree"
    );
    assert_eq!(
        item_keys,
        [
            "artist:fallback:Beastie Boys",
            "track:trk-rhymin",
            "track:trk-slow",
            "artist:fallback:De La Soul",
            "album:alb-3ft",
            "album:alb-dead",
        ]
    );
}

/// The album Hero's tracklist body is keyed by the picked album and holds the
/// album's cached tracks under their own ids.
#[test]
fn the_album_hero_body_is_keyed_by_the_album_and_its_tracks() {
    let (mut test, _) = music_frames_core(two_artists(), &[("alb-ill", &ILL_TRACKS)]);
    let section = show_album(&mut test, "alb-ill");
    let hero = section.hero.expect("the Hero shows an album");
    let body = tracklist_body(&hero);

    assert_eq!(body.id.to_string(), "music-hero:album:alb-ill");
    assert_eq!(keys(body), ["trk-rhymin", "trk-slow"]);
}

/// An artist pick shows that artist's page: the tracklist body is keyed by the
/// picked artist, and each album label and track is keyed by its own id.
#[test]
fn picking_an_artist_shows_the_artist_page_keyed_by_that_artist() {
    let (mut test, _) = music_frames_core(
        two_artists(),
        &[("alb-3ft", &SOUL_TRACKS), ("alb-dead", &DEAD_TRACKS)],
    );
    let section = show_artist(&mut test, ArtistKey::Fallback("De La Soul".to_owned()));
    let hero = section.hero.expect("the page pick shows the artist page");
    let body = tracklist_body(&hero);

    assert_eq!(body.id.to_string(), "music-hero:artist:fallback:De La Soul");
    assert_eq!(
        keys(body),
        [
            "album-label:alb-3ft",
            "trk-me",
            "album-label:alb-dead",
            "trk-talkin",
        ]
    );
}
