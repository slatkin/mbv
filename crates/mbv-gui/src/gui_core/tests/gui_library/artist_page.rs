//! Tests of the artist page's commands and its Music ensure step
//! (gui-music-artist-page design D2, D3, D4, D8): `ShowArtist` stores the
//! page pick and starts the album track loads, `PlayArtistTrack` builds the
//! sequence that spans the page's albums in order and starts at the track,
//! and the destination's ensure pass requests the page's uncached albums
//! only while a page shows. The queue replacement is observed on the Owner's
//! command channel, so no test reads an optimistic Client write.

use super::*;
use crate::bridge::frame::hero::GuiHeroBodyFrame;
use crate::bridge::frame::list::GuiRowRole;
use mbv_ui_msg::QueueInsertAt;
use rstest::rstest;

/// The first slot id the seeded queue holds: `emby_unified_state` numbers the
/// slots from 100, so the drop's anchor names the queue's first slot.
const ANCHOR_SLOT: u64 = 100;

/// Two albums' tracks, each album's list in an order the fan-out's own natural
/// track sort must restore, so the append shows both the album order and the
/// within-album order.
const ILL_TRACKS: &str = r#"{"Items":[
    {"Id":"ill-2","Name":"Ill Two","Type":"Audio","MediaType":"Audio"},
    {"Id":"ill-1","Name":"Ill One","Type":"Audio","MediaType":"Audio"}
]}"#;
const PAUL_TRACKS: &str = r#"{"Items":[
    {"Id":"paul-1","Name":"Paul One","Type":"Audio","MediaType":"Audio"}
]}"#;

/// A stub `App` whose Owner records the queue ops it receives and whose Emby
/// runtime holds a client over `http`, with one Music library tab at index 0:
/// `MusicDestination::emby(0)` names it, so a Music intent resolves a library
/// and plays (add-subsonic-service design D3).
fn music_app_with_owner(http: &MockHttp) -> (App, std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>) {
    let (mut app, cmd_rx) = make_local_daemon_app_stub_with_cmd_rx(Vec::new());
    let mut config = app.config_for_test(|config| config.clone());
    config.server_url = "http://127.0.0.1:1".into();
    install_test_emby(&mut app, config);
    let client = app
        .cached_emby_client_for_test()
        .expect("the installed setup holds a client")
        .with_test_agent(http.agent());
    app.adopt_ready_emby_client_for_test(client);
    app.take_libraries_for_test();
    let mut library = make_item("Music", "CollectionFolder");
    library.id = LIB_ID.into();
    library.collection_type = "music".into();
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    (app, cmd_rx)
}

/// The item ids and `start_idx` of the most recent `UnifiedQueueReplace`
/// sent to the Owner. Drains the command channel; call once per assertion
/// point.
fn sent_replacement(
    cmd_rx: &std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>,
) -> Option<(Vec<String>, Option<usize>)> {
    let mut sent = None;
    for command in cmd_rx.try_iter() {
        if let mbv_ctrl::CtrlCmd::UnifiedQueueReplace {
            items, start_idx, ..
        } = command
        {
            sent = Some((
                items.iter().map(|item| item.id().to_string()).collect(),
                start_idx,
            ));
        }
    }
    sent
}

/// `ShowArtist` stores the library's page pick and starts the track loads of
/// the artist's albums once, and none for a cached album
/// (gui-music-artist-page design D1, D3): the loads are the core's bounded,
/// deduplicated fan-out, so a repeat of the command starts nothing the first
/// one already armed, and an album the cache holds never enters it.
#[test]
fn show_artist_stores_the_page_pick_and_starts_the_uncached_album_loads() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
        ],
        Vec::new(),
    );
    app.seed_album_track_items_for_test(
        "alb-ill",
        vec![cached_track("trk-1", "Rhymin & Stealin", 1, 248)],
    );
    let pick = first_artist_pick(&gui_music_projection(&mut app, 0));

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowArtist {
            dest: MusicDestination::emby(0),
            pick: pick.clone(),
        },
    );
    // The repeat proves the loads start once: every album the first command
    // armed is loading or cached, so the second command arms nothing again.
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowArtist {
            dest: MusicDestination::emby(0),
            pick: pick.clone(),
        },
    );

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .music_artist_pages
            .get(&MusicDestination::emby(0))
            .and_then(|pick| pick.saved())
            .cloned()),
        Some(pick),
        "the library's page pick is the pressed artist"
    );
    assert!(
        app.album_tracks_loading("alb-paul"),
        "the uncached album's track load started"
    );
    assert!(
        !app.album_tracks_loading("alb-ill"),
        "the cached album starts no load"
    );
}

/// `PlayArtistTrack` builds the sequence that spans the page's albums in
/// order and starts at the track (gui-music-artist-page design D4, D8; the
/// spec scenario "A track is played from the artist page"): the queue
/// replacement holds every album's cached tracks concatenated in the albums'
/// order — the picked track, the rest of its album, and the next album's
/// tracks in order behind it — and playback starts at the picked track's
/// position.
#[test]
fn play_artist_track_queues_the_spanning_sequence_from_the_picked_track() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let (mut app, cmd_rx) = music_app_with_owner(&MockHttp::new());
    app.seed_album_track_items_for_test(
        "alb-ill",
        vec![cached_track("trk-1", "Rhymin & Stealin", 1, 248)],
    );
    app.seed_album_track_items_for_test(
        "alb-paul",
        vec![
            cached_track("trk-2", "Shake Your Rump", 1, 195),
            cached_track("trk-3", "Egg Man", 2, 178),
        ],
    );
    app.seed_album_track_items_for_test(
        "alb-check",
        vec![
            cached_track("trk-4", "The Sounds of Science", 1, 240),
            cached_track("trk-5", "3-Minute Rule", 2, 210),
        ],
    );

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::PlayArtistTrack {
            dest: MusicDestination::emby(0),
            album_ids: vec![
                "alb-ill".to_string(),
                "alb-paul".to_string(),
                "alb-check".to_string(),
            ],
            track_id: "trk-2".to_string(),
        },
    );

    let (ids, start) = sent_replacement(&cmd_rx).expect("the play replaced the queue");
    assert_eq!(
        ids,
        ["trk-1", "trk-2", "trk-3", "trk-4", "trk-5"],
        "the sequence spans the albums in the page's order"
    );
    assert_eq!(start, Some(1), "playback starts at the picked track");
    assert_eq!(
        ids[1..],
        ["trk-2", "trk-3", "trk-4", "trk-5"],
        "the picked track, the rest of its album, and the next album's tracks, in order"
    );
}

/// `PlayArtistTrack` skips an album the cache does not hold and still plays
/// (gui-music-artist-page design D4; correction of the P1 early-return):
/// the not-yet-loaded album adds nothing to the sequence, and playback
/// starts at the picked track among the cached albums' tracks.
#[test]
fn play_artist_track_skips_an_uncached_album_and_still_plays() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let (mut app, cmd_rx) = music_app_with_owner(&MockHttp::new());
    app.seed_album_track_items_for_test(
        "alb-ill",
        vec![cached_track("trk-1", "Rhymin & Stealin", 1, 248)],
    );
    app.seed_album_track_items_for_test(
        "alb-check",
        vec![cached_track("trk-4", "The Sounds of Science", 1, 240)],
    );

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::PlayArtistTrack {
            dest: MusicDestination::emby(0),
            album_ids: vec![
                "alb-ill".to_string(),
                "alb-paul".to_string(),
                "alb-check".to_string(),
            ],
            track_id: "trk-4".to_string(),
        },
    );

    let (ids, start) = sent_replacement(&cmd_rx).expect("the play replaced the queue");
    assert_eq!(
        ids,
        ["trk-1", "trk-4"],
        "the uncached album adds nothing to the sequence"
    );
    assert_eq!(start, Some(1), "playback starts at the picked track");
}

/// `AddArtistToQueue` of two albums at `Before(s)` sends one append of both
/// albums' tracks, in album order, ahead of `s` (`gui-native-drag-and-drop`
/// design D12): the anchor resolves once in the command apply, the Music
/// seam's album fan-out keeps the caller's album order, and the Owner sees one
/// edit rather than one per album.
#[test]
fn add_artist_to_queue_appends_both_albums_before_the_anchor() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when("alb-ill", 200, ILL_TRACKS);
    http.respond_when("alb-paul", 200, PAUL_TRACKS);
    let (mut app, cmd_rx) = music_app_with_owner(&http);
    app.seed_local_queue_snapshot_for_test(&emby_unified_state(&make_items(2), 0));
    while cmd_rx.try_recv().is_ok() {}

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::AddArtistToQueue {
            dest: MusicDestination::emby(0),
            album_ids: vec!["alb-ill".to_string(), "alb-paul".to_string()],
            at: QueueInsertAt::Before(mbv_queue::QueueSlotId::from_raw(ANCHOR_SLOT)),
        },
    );

    let appends: Vec<(Vec<String>, Option<u64>)> = cmd_rx
        .try_iter()
        .filter_map(|command| match command {
            mbv_ctrl::CtrlCmd::UnifiedQueueAppend { items, before, .. } => Some((
                items.iter().map(|item| item.id().to_string()).collect(),
                before,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        appends,
        vec![(
            vec![
                "ill-1".to_string(),
                "ill-2".to_string(),
                "paul-1".to_string()
            ],
            Some(ANCHOR_SLOT)
        )],
        "one append holds both albums in album order, ahead of the drop's slot"
    );
}

/// The Music destination's ensure pass requests the shown artist page's
/// uncached albums, and nothing while no page shows (gui-music-artist-page
/// design D3): the dependents step is the page's loader, so a page a
/// collection change widened picks up its new albums, and an album the cache
/// already holds enters no load.
#[rstest]
#[case::with_a_page(true)]
#[case::without_a_page(false)]
fn the_ensure_pass_loads_the_pages_uncached_albums_only_while_a_page_shows(
    #[case] with_page: bool,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
        ],
        Vec::new(),
    );
    app.seed_album_track_items_for_test(
        "alb-ill",
        vec![cached_track("trk-1", "Rhymin & Stealin", 1, 248)],
    );
    if with_page {
        let pick = first_artist_pick(&gui_music_projection(&mut app, 0));
        crate::gui_core::test_support::stub_gui_state(|gui| {
            gui.music_artist_pages
                .entry(MusicDestination::emby(0))
                .or_default()
                .set(pick);
        });
    }

    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(0),
        },
    );

    assert_eq!(
        app.album_tracks_loading("alb-paul"),
        with_page,
        "the page's uncached album loads exactly while a page shows"
    );
    assert!(
        !app.album_tracks_loading("alb-ill"),
        "the cached album enters no load"
    );
}

/// Contract (change `artist-page-album-sections` task 2.2): the Music Hero's
/// body is a `Tracklist`, and each album of the artist page heads its tracks
/// with one expandable `Heading` row — the album's name as its title and its
/// release year as the subtitle, absent for a yearless album.
#[test]
fn the_artist_page_body_is_a_tracklist_of_album_headers() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 0),
        ],
        Vec::new(),
    );
    let pick = first_artist_pick(&gui_music_projection(&mut app, 0));
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.music_artist_pages
            .entry(MusicDestination::emby(0))
            .or_default()
            .set(pick);
    });

    let section = crate::gui_core::test_support::with_stub_gui(
        &mut app,
        crate::gui_core::GuiCore::gui_library_section,
    )
    .expect("the Music destination paints its section");
    let hero = section.hero.expect("the artist pick shows the artist page");
    assert!(
        hero.title_caps,
        "the artist page's Hero alone paints its title in capitals (user request 2026-12-10)"
    );
    assert_eq!(
        hero.title, "Beastie Boys",
        "the title string keeps the artist's own case: the capitals are the paint's"
    );
    let GuiHeroBodyFrame::Tracklist { list: body, .. } = &hero.body else {
        panic!("the Music Hero paints a tracklist body");
    };
    let headings: Vec<(&str, GuiRowRole, &str, Option<&str>, bool)> = body
        .rows
        .iter()
        .filter(|row| row.role == GuiRowRole::Heading)
        .map(|row| {
            (
                row.key.as_str(),
                row.role,
                row.cells.title.as_str(),
                row.cells.subtitle.as_deref(),
                row.expandable,
            )
        })
        .collect();

    assert_eq!(
        headings,
        [
            (
                "album-label:alb-ill",
                GuiRowRole::Heading,
                "Licensed to Ill",
                Some("1986"),
                true
            ),
            (
                "album-label:alb-paul",
                GuiRowRole::Heading,
                "Paul's Boutique",
                None,
                true
            ),
        ],
        "each album heads its tracks with an expandable row, titled by its name, its year as the subtitle and none when the Service names none"
    );
}

/// The `sections_landed` fact of the artist page's Hero body, with each album in
/// `landed` cached as landed. An empty cached list is a landed list with no
/// track, so it reads as landed (change `artist-page-album-sections` design D4).
fn artist_body_sections_landed(app: &mut App, landed: &[&str]) -> bool {
    for album in landed {
        app.seed_gui_album_tracks_for_test(album, &[]);
    }
    let pick = first_artist_pick(&gui_music_projection(app, 0));
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.music_artist_pages
            .entry(MusicDestination::emby(0))
            .or_default()
            .set(pick);
    });
    let section = crate::gui_core::test_support::with_stub_gui(
        app,
        crate::gui_core::GuiCore::gui_library_section,
    )
    .expect("the Music destination paints its section");
    let hero = section.hero.expect("the artist pick shows the artist page");
    let GuiHeroBodyFrame::Tracklist {
        sections_landed, ..
    } = hero.body
    else {
        panic!("the Music Hero paints a tracklist body");
    };
    sections_landed
}

/// Contract (change `artist-page-album-sections` design D4, defect 2): the
/// body reports every track list landed only once each album's list has landed,
/// and an album that landed with no track counts as landed.
#[rstest]
#[case::every_album_landed_one_with_no_track(&["alb-ill", "alb-paul"], true)]
#[case::one_album_still_loading(&["alb-ill"], false)]
fn the_artist_page_reports_whether_every_track_list_landed(
    #[case] landed: &[&str],
    #[case] expected: bool,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 0),
        ],
        Vec::new(),
    );
    assert_eq!(artist_body_sections_landed(&mut app, landed), expected);
}

/// Contract: the Music artist page's Hero body carries per-album Hero art keyed
/// by each album's section heading key so expanding an album switches the Hero
/// image.
#[test]
fn the_artist_page_carries_section_art_for_each_album() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
        ],
        Vec::new(),
    );
    let pick = first_artist_pick(&gui_music_projection(&mut app, 0));
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.music_artist_pages
            .entry(MusicDestination::emby(0))
            .or_default()
            .set(pick);
    });
    let section = crate::gui_core::test_support::with_stub_gui(
        &mut app,
        crate::gui_core::GuiCore::gui_library_section,
    )
    .expect("the Music destination paints its section");
    let hero = section.hero.expect("the artist pick shows the artist page");
    let GuiHeroBodyFrame::Tracklist { section_art, .. } = hero.body else {
        panic!("the Music Hero paints a tracklist body");
    };
    let keys: Vec<&str> = section_art.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(keys, ["album-label:alb-ill", "album-label:alb-paul"]);
}
