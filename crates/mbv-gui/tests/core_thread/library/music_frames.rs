//! The Music destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the artist tree's four row roles, its letter
//! rail, the album Hero's Workspace tracklist, and the artist page's one
//! `Heading` row per album. Each test reads the section a tick sent, so the
//! frames are the ones the window paints. The Emby answers are seeded on the
//! App's Client-only fetch channel and no request leaves the process (design
//! D13).

use mbv_client_core::{ClientTickHost, LibraryFetchEvent, stub_app_with_queue_and_cmd_rx};
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_gui::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame};
use mbv_gui::bridge::frame::library::GuiLibrarySection;
use mbv_gui::bridge::frame::list::{
    GuiLettersFrame, GuiListFrame, GuiListHeadingFrame, GuiListRowFrame, GuiListShape,
    GuiMetaKindFrame, GuiRowKey, GuiRowRole,
};
use mbv_gui::core_thread::CoreInput;
use mbv_gui::gui_core::GuiLibraryCommand;
use mbv_gui::gui_core::test_support::GuiStateSeams;
use mbv_net::mock_http::MockHttp;
use mbv_ui_model::music_grouping::ArtistKey;

use crate::{TestCore, test_core_with, test_emby_client};

/// The checked group the fixtures load, as the Music library seeds it.
const HIPHOP: &str = "grp-hiphop";

/// One cached album tracklist: the album's id and its `(id, name, number,
/// seconds)` tracks.
type TrackSeed<'a> = (&'a str, &'a [(&'a str, &'a str, i64, i64)]);

/// One album as the union reads it, with the display artist and release year
/// its row facts come from.
fn album(id: &str, name: &str, artist: &str, year: u32) -> EmbyItem {
    let mut item = make_item(name, "MusicAlbum");
    item.id = id.to_string();
    item.artist = artist.to_string();
    item.production_year = year;
    item
}

/// Two artists under two letters: Beastie Boys (`B`) with one album, and De La
/// Soul (`D`) with two.
fn two_artists() -> Vec<EmbyItem> {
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

/// A core thread over a Music library whose checked group holds `albums` and
/// the cached `tracks`, and the Library section the first tick sent: the
/// albums land on the App's Client-only fetch channel and that tick drains
/// them, so the section carries the union the frames are minted from.
fn music_frames_core(
    albums: Vec<EmbyItem>,
    tracks: &[TrackSeed<'_>],
) -> (TestCore, GuiLibrarySection) {
    let http = MockHttp::new();
    let (app, _cmd_rx) = stub_app_with_queue_and_cmd_rx(0);
    let mut test = test_core_with(app);
    let core = test.core.app_mut();
    core.seed_gui_music_library_for_test(test_emby_client(&http));
    core.seed_gui_library_groups_for_test(0, HIPHOP);
    core.seed_gui_music_albums_for_test(0, HIPHOP, &[]);
    for (album_id, album_tracks) in tracks {
        core.seed_gui_album_tracks_for_test(album_id, album_tracks);
    }
    core.send_library_fetch_event_for_test(LibraryFetchEvent::GroupAlbums {
        lib_idx: 0,
        group_id: HIPHOP.to_owned(),
        result: Ok(albums),
    });
    assert!(test.core.step());
    let section = next_section(&mut test);
    (test, section)
}

/// Send one artist page pick, as the artist row's press sends it, and return
/// the Library section the tick it runs sends.
fn show_artist(test: &mut TestCore, artist_key: ArtistKey) -> GuiLibrarySection {
    test.tx
        .send(CoreInput::Library(GuiLibraryCommand::ShowArtist {
            lib_idx: 0,
            artist_key,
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

/// One list's row roles in paint order.
fn roles(list: &GuiListFrame) -> Vec<GuiRowRole> {
    list.rows.iter().map(|row| row.role).collect()
}

/// One list's row keys in paint order.
fn keys(list: &GuiListFrame) -> Vec<&str> {
    list.rows.iter().map(|row| row.key.as_str()).collect()
}

/// One list's row titles in paint order.
fn titles(list: &GuiListFrame) -> Vec<&str> {
    list.rows
        .iter()
        .map(|row| row.cells.title.as_str())
        .collect()
}

/// One list's rows that play `role`, in paint order.
fn rows_with_role(list: &GuiListFrame, role: GuiRowRole) -> Vec<&GuiListRowFrame> {
    list.rows.iter().filter(|row| row.role == role).collect()
}

/// The rail letter's first row key, `None` while no painted row carries it.
fn letter_first(letters: &GuiLettersFrame, letter: char) -> Option<&str> {
    letters
        .letters
        .iter()
        .find(|entry| entry.letter == letter)
        .and_then(|entry| entry.first.as_ref())
        .map(GuiRowKey::as_str)
}

/// The Hero's Workspace body.
fn workspace_body(hero: &GuiHeroFrame) -> &GuiListFrame {
    match &hero.body {
        GuiHeroBodyFrame::Workspace(body) => body,
        GuiHeroBodyFrame::None => panic!("the Music Hero paints a Workspace body"),
    }
}

/// The tree paints one `Heading` row above the first artist of each letter
/// (design D6): the row's key is `letter:{letter}` and its title the letter.
#[test]
fn the_tree_paints_a_letter_heading_row_above_each_letters_first_artist() {
    let (_test, section) = music_frames_core(two_artists(), &[]);
    let headings = rows_with_role(&section.list, GuiRowRole::Heading);

    assert_eq!(
        roles(&section.list),
        [
            GuiRowRole::Heading,
            GuiRowRole::Root,
            GuiRowRole::Branch,
            GuiRowRole::Heading,
            GuiRowRole::Root,
            GuiRowRole::Branch,
            GuiRowRole::Branch,
        ]
    );
    assert_eq!(
        headings
            .iter()
            .map(|row| row.key.as_str())
            .collect::<Vec<_>>(),
        ["letter:B", "letter:D"]
    );
    assert_eq!(
        headings
            .iter()
            .map(|row| row.cells.title.as_str())
            .collect::<Vec<_>>(),
        ["B", "D"]
    );
}

/// The tree paints each artist as an expandable `Root` row at depth zero
/// (design D6): its key is the shared artist encoding and its title the
/// artist's name.
#[test]
fn the_tree_paints_each_artist_as_an_expandable_root_row() {
    let (_test, section) = music_frames_core(two_artists(), &[]);
    let roots = rows_with_role(&section.list, GuiRowRole::Root);

    assert_eq!(
        roots.iter().map(|row| row.key.as_str()).collect::<Vec<_>>(),
        ["artist:fallback:Beastie Boys", "artist:fallback:De La Soul",]
    );
    assert_eq!(
        roots
            .iter()
            .map(|row| row.cells.title.as_str())
            .collect::<Vec<_>>(),
        ["Beastie Boys", "De La Soul"]
    );
    assert!(roots.iter().all(|row| row.depth == 0 && row.expandable));
    assert!(roots.iter().all(|row| row.art.is_some()));
}

/// The tree paints each album as an expandable `Branch` row at depth one,
/// with its release year in the typed trailing cell (design D6).
#[test]
fn the_tree_paints_each_album_as_an_expandable_branch_row_with_its_year() {
    let (_test, section) = music_frames_core(two_artists(), &[]);
    let branches = rows_with_role(&section.list, GuiRowRole::Branch);

    assert_eq!(
        branches
            .iter()
            .map(|row| row.key.as_str())
            .collect::<Vec<_>>(),
        ["album:alb-ill", "album:alb-3ft", "album:alb-dead"]
    );
    assert_eq!(
        branches
            .iter()
            .map(|row| row.cells.title.as_str())
            .collect::<Vec<_>>(),
        [
            "Licensed to Ill",
            "3 Feet High and Rising",
            "De La Soul Is Dead"
        ]
    );
    assert!(branches.iter().all(|row| row.depth == 1 && row.expandable));
    assert!(branches.iter().all(|row| {
        row.cells
            .trailing
            .as_ref()
            .is_some_and(|year| year.kind == GuiMetaKindFrame::Date)
    }));
}

/// The tree paints each cached track as a `Leaf` row at depth two, with its
/// number cell and its duration typed as a time (design D6).
#[test]
fn the_tree_paints_each_cached_track_as_a_leaf_row_at_depth_two() {
    let (_test, section) = music_frames_core(two_artists(), &[("alb-ill", &ILL_TRACKS)]);
    let leaves = rows_with_role(&section.list, GuiRowRole::Leaf);

    assert_eq!(
        leaves
            .iter()
            .map(|row| row.key.as_str())
            .collect::<Vec<_>>(),
        ["track:trk-rhymin", "track:trk-slow"]
    );
    assert_eq!(
        leaves
            .iter()
            .map(|row| row.cells.number.as_deref())
            .collect::<Vec<_>>(),
        [Some("1"), Some("2")]
    );
    assert!(leaves.iter().all(|row| row.depth == 2 && !row.expandable));
    assert!(leaves.iter().all(|row| {
        row.cells
            .trailing
            .as_ref()
            .is_some_and(|duration| duration.kind == GuiMetaKindFrame::Time)
    }));
}

/// The rail carries A to Z, each letter anchored on the first artist row under
/// it and `None` while no artist carries the letter (design D6).
#[test]
fn the_rail_anchors_each_letter_on_its_first_artist_row() {
    let (_test, section) = music_frames_core(two_artists(), &[]);
    let letters = section.list.letters.as_ref().expect("the tree has a rail");

    assert_eq!(
        letters
            .letters
            .iter()
            .map(|entry| entry.letter)
            .collect::<String>(),
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
    );
    assert_eq!(
        letter_first(letters, 'B'),
        Some("artist:fallback:Beastie Boys")
    );
    assert_eq!(
        letter_first(letters, 'D'),
        Some("artist:fallback:De La Soul")
    );
    assert_eq!(letter_first(letters, 'A'), None);
}

/// The album Hero's body is one flat Workspace list holding the album's cached
/// tracklist in order, under the body's `Tracklist` heading (design D5, D4).
#[test]
fn the_album_hero_body_is_a_flat_workspace_list_of_the_albums_tracks() {
    let (_test, section) = music_frames_core(two_artists(), &[("alb-ill", &ILL_TRACKS)]);
    let hero = section.hero.expect("the union picks an album");
    let body = workspace_body(&hero);

    assert_eq!(body.id.to_string(), "music-hero:album:alb-ill");
    assert_eq!(body.shape, GuiListShape::Flat);
    assert_eq!(
        body.header.heading,
        GuiListHeadingFrame::Title("Tracklist".to_owned())
    );
    assert_eq!(keys(body), ["trk-rhymin", "trk-slow"]);
    assert_eq!(roles(body), [GuiRowRole::Leaf, GuiRowRole::Leaf]);
    assert!(body.rows.iter().all(|row| row.depth == 0));
}

/// The artist page's body paints one `Heading` row per album, over the
/// album's track rows (design D5): the label is the album's name and year.
#[test]
fn the_artist_page_body_paints_one_heading_row_per_album_over_its_tracks() {
    let (mut test, _) = music_frames_core(
        two_artists(),
        &[("alb-3ft", &SOUL_TRACKS), ("alb-dead", &DEAD_TRACKS)],
    );
    let section = show_artist(&mut test, ArtistKey::Fallback("De La Soul".to_owned()));
    let hero = section.hero.expect("the page pick shows the artist page");
    assert_eq!(hero.header.title, "De La Soul");
    let body = workspace_body(&hero);

    assert_eq!(body.id.to_string(), "music-hero:artist:fallback:De La Soul");
    assert_eq!(
        roles(body),
        [
            GuiRowRole::Heading,
            GuiRowRole::Leaf,
            GuiRowRole::Heading,
            GuiRowRole::Leaf,
        ]
    );
    assert_eq!(
        keys(body),
        [
            "album-label:alb-3ft",
            "trk-me",
            "album-label:alb-dead",
            "trk-talkin",
        ]
    );
    assert_eq!(
        titles(body),
        [
            "3 Feet High and Rising · 1989",
            "Me Myself and I",
            "De La Soul Is Dead · 1991",
            "Talkin' Bout Hey Love",
        ]
    );
}
