//! Tests of the Music destination's neutral list acts (gui-component-architecture
//! design D7, task 13.11): the core resolves an act keyed by a row's stable
//! identity to the command the destination's own press, hover, and menu paths
//! send. A row key carries its collection's prefix, so an artist row acts on its
//! own collection's albums (change `tree-accordion-library-roots` design D5). The
//! Emby boundary is the in-memory mock transport, so no request leaves the
//! process.

use super::*;
use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::GuiListAct;
use mbv_ui_model::music_grouping::ArtistKey;
use rstest::rstest;

/// The command the active Music destination resolves `act` to, over a stub
/// `App` whose store holds two albums of one artist and the second album's
/// cached tracklist: the first album is the Hero's pick, and the second
/// carries the track row.
fn resolved(act: &GuiListAct) -> Option<GuiLibraryCommand> {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
        ],
        Vec::new(),
    );
    app.seed_album_track_items_for_test(
        "alb-paul",
        vec![cached_track("trk-2", "Shake Your Rump", 1, 195)],
    );
    with_stub_gui(&mut app, |core| core.resolve_library_list(act))
}

/// The command the active Music destination resolves `act` to, over a stub
/// `App` whose two collections hold the same artist with one album each.
fn resolved_across_collections(act: &GuiListAct) -> Option<GuiLibraryCommand> {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_one_artist_per_collection();
    with_stub_gui(&mut app, |core| core.resolve_library_list(act))
}

/// Contract (design D7; change `add-subsonic-service` design D3): a press on a
/// track leaf selects that track of its album, a double-click on a track row
/// plays that track; an open press on an album
/// whose tracklist the projection does not hold loads the album's tracks; and a
/// right press on an album row opens the menu keyed by the album's stable id.
/// An artist row groups albums, so its menu, Play, Enqueue, and Shuffle all
/// name the artist's albums in the union's order. The tree's in-view reports
/// read the row inside the collection its key carries, so a prefixed artist row
/// reports its art id and a prefixed album row its album id.
#[rstest]
#[case::press_track(
    GuiListAct::Press(GuiRowKey::new("collection:grp-hiphop/track:trk-2")),
    Some(GuiLibraryCommand::ShowTrack {
        dest: MusicDestination::emby(0),
        album_id: "alb-paul".to_string(),
        track_id: "trk-2".to_string(),
    }),
)]
#[case::activate_track(
    GuiListAct::Activate(GuiRowKey::new("collection:grp-hiphop/track:trk-2")),
    Some(GuiLibraryCommand::PlayMusic {
        dest: MusicDestination::emby(0),
        target: MusicRowTarget::Track {
            album_id: "alb-paul".to_string(),
            track_id: "trk-2".to_string(),
        },
    }),
)]
#[case::toggle_album(
    GuiListAct::Toggle(GuiRowKey::new("collection:grp-hiphop/album:alb-ill"), true),
    Some(GuiLibraryCommand::OpenAlbum {
        dest: MusicDestination::emby(0),
        album_id: "alb-ill".to_string(),
    }),
)]
#[case::menu_album(
    GuiListAct::Menu(GuiRowKey::new("collection:grp-hiphop/album:alb-paul")),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Music {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Album("alb-paul".to_string()),
        },
    }),
)]
#[case::menu_artist(
    GuiListAct::Menu(GuiRowKey::new(
        "collection:grp-hiphop/artist:fallback:Beastie Boys",
    )),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Music {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Artist(vec![
                "alb-ill".to_string(),
                "alb-paul".to_string(),
            ]),
        },
    }),
)]
#[case::play_artist(
    GuiListAct::RowAction(
        GuiRowKey::new("collection:grp-hiphop/artist:fallback:Beastie Boys"),
        GuiRowActionId::Play,
    ),
    Some(GuiLibraryCommand::PlayMusic {
        dest: MusicDestination::emby(0),
        target: MusicRowTarget::Artist(vec![
            "alb-ill".to_string(),
            "alb-paul".to_string(),
        ]),
    }),
)]
#[case::shuffle_artist(
    GuiListAct::RowAction(
        GuiRowKey::new("collection:grp-hiphop/artist:fallback:Beastie Boys"),
        GuiRowActionId::Shuffle,
    ),
    Some(GuiLibraryCommand::Shuffle {
        row: GuiLibraryMenuRow::Music {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Artist(vec![
                "alb-ill".to_string(),
                "alb-paul".to_string(),
            ]),
        },
    }),
)]
#[case::rows_in_view_artist(
    GuiListAct::RowsInView(vec![GuiRowKey::new(
        "collection:grp-hiphop/artist:fallback:Beastie Boys",
    )]),
    Some(GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Music,
        ids: vec!["artist-name:Beastie Boys".to_string()],
    }),
)]
#[case::open_rows_in_view_album(
    GuiListAct::OpenRowsInView(vec![GuiRowKey::new(
        "collection:grp-hiphop/album:alb-paul",
    )]),
    Some(GuiLibraryCommand::MusicOpenInView {
        album_ids: vec!["alb-paul".to_string()],
    }),
)]
#[case::toggle_multi_album_artist(
    GuiListAct::Toggle(
        GuiRowKey::new("collection:grp-hiphop/artist:fallback:Beastie Boys"),
        true,
    ),
    None
)]
#[case::open_rows_in_view_multi_album_artist(
    GuiListAct::OpenRowsInView(vec![GuiRowKey::new(
        "collection:grp-hiphop/artist:fallback:Beastie Boys",
    )]),
    Some(GuiLibraryCommand::MusicOpenInView {
        album_ids: Vec::new(),
    }),
)]
fn music_list_acts_resolve_to_the_commands_their_rows_run(
    #[case] act: GuiListAct,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    assert_eq!(resolved(&act), expected);
}

/// Contract (design D9): a one-album artist is flattened into that album, so the
/// open control on its row loads the album's tracks — the album row that used to
/// carry that open is no longer painted. The row's two collections name their
/// own album.
#[test]
fn opening_a_one_album_artist_row_loads_that_albums_tracks() {
    assert_eq!(
        resolved_across_collections(&GuiListAct::Toggle(
            GuiRowKey::new("collection:grp-soul/artist:fallback:Beastie Boys"),
            true,
        )),
        Some(GuiLibraryCommand::OpenAlbum {
            dest: MusicDestination::emby(0),
            album_id: "alb-soul".to_string(),
        })
    );
}

/// Contract (design D9): the open report names the album a flattened artist row
/// stands for, so a Music refresh reloads its tracks. The row is the only one
/// that can report it: the album row the tree no longer paints named it before.
#[test]
fn a_one_album_artist_row_reports_its_album_as_open() {
    assert_eq!(
        resolved_across_collections(&GuiListAct::OpenRowsInView(vec![GuiRowKey::new(
            "collection:grp-soul/artist:fallback:Beastie Boys",
        )])),
        Some(GuiLibraryCommand::MusicOpenInView {
            album_ids: vec!["alb-soul".to_string()],
        })
    );
}

/// Contract (change `tree-accordion-library-roots` design D5): one artist shows
/// under both collections, so the same press names different albums depending on
/// the collection the row's key carries. An artist row under Hip-Hop queues
/// only Hip-Hop's album, and one under Soul only Soul's.
#[rstest]
#[case::play_under_hiphop("collection:grp-hiphop/artist:fallback:Beastie Boys", "alb-ill")]
#[case::play_under_soul("collection:grp-soul/artist:fallback:Beastie Boys", "alb-soul")]
fn an_artist_rows_play_queues_only_its_own_collections_albums(
    #[case] row_key: &str,
    #[case] album_id: &str,
) {
    assert_eq!(
        resolved_across_collections(&GuiListAct::RowAction(
            GuiRowKey::new(row_key),
            GuiRowActionId::Play,
        )),
        Some(GuiLibraryCommand::PlayMusic {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Artist(vec![album_id.to_string()]),
        })
    );
}

/// Contract (change `tree-accordion-library-roots` design D5; the spec's "An
/// artist row's page covers its own collection's albums"): a press on the artist
/// under Soul picks the Soul page, and the Hero then holds Soul's albums alone
/// and fills that Soul row.
#[test]
fn a_press_on_an_artist_under_soul_shows_only_its_soul_albums_and_marks_that_row() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_one_artist_per_collection();
    let artist_key = ArtistKey::Fallback("Beastie Boys".to_string());
    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_list(&GuiListAct::Press(GuiRowKey::new(
            "collection:grp-soul/artist:fallback:Beastie Boys",
        )))
    });
    assert_eq!(
        command,
        Some(GuiLibraryCommand::ShowArtist {
            dest: MusicDestination::emby(0),
            pick: GuiMusicArtistPagePick {
                collection: "grp-soul".to_string(),
                artist_key: artist_key.clone(),
            },
        }),
        "the press names the collection that paints the row"
    );

    apply_gui_library_command(&mut app, command.expect("the press picks the artist page"));
    let projection = gui_music_projection(&mut app, 0);

    let page = projection
        .hero
        .and_then(|hero| match hero.subject {
            GuiMusicHeroSubject::Artist(page) => Some(page),
            GuiMusicHeroSubject::Album(_) => None,
        })
        .expect("the press shows the artist page");
    assert_eq!(
        page.albums
            .iter()
            .map(|album| album.album_id.as_str())
            .collect::<Vec<_>>(),
        ["alb-soul"],
        "the page holds the Soul artist's albums alone"
    );
    assert_eq!(
        projection.selected,
        Some("collection:grp-soul/artist:fallback:Beastie Boys".to_string()),
        "the list fills the Soul row the press picked"
    );
}

/// Contract (change `tree-accordion-library-roots` design D5, task 5.6): a
/// collection row opens and closes its artist tree and picks nothing, so it
/// never changes the Hero.
#[test]
fn a_press_on_a_collection_row_picks_no_row() {
    assert_eq!(
        resolved_across_collections(&GuiListAct::Press(GuiRowKey::new("collection:grp-soul"))),
        None
    );
}

/// A stub `App` over `http` whose Hip-Hop collection is loaded and whose Soul
/// collection's album load failed: the open-collection report's one retry case.
fn app_with_a_failed_collection(http: &MockHttp) -> App {
    let app = app_with_music_groups(http);
    crate::gui_core::test_support::stub_gui_state(|state| {
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(
                HIPHOP.to_string(),
                GuiGroupAlbums::Loaded(vec![stored_album(
                    "alb-ill",
                    "Licensed to Ill",
                    "Beastie Boys",
                    1986,
                )]),
            );
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(SOUL.to_string(), GuiGroupAlbums::Failed);
    });
    app
}

/// Contract (change `tree-accordion-library-roots` design D6, D10, task 5.7): a
/// collection whose album load failed asks for them again when its row opens,
/// once. The core keeps the opened collection for the launch entry, and the
/// report clears the failed mark and starts the fetch — so an open by Enter asks
/// again the way a press does, and a second report of the same row asks nothing
/// more.
#[test]
fn opening_a_failed_collection_asks_again_once() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, SOUL_ALBUMS);
    let mut app = app_with_a_failed_collection(&http);
    let open = GuiListAct::OpenCollection(Some(GuiRowKey::new("collection:grp-soul")));

    with_stub_gui(&mut app, |core| {
        assert_eq!(
            core.resolve_library_list(&open),
            None,
            "the report runs no command of the projection's"
        );
        core.resolve_library_list(&open);
    });

    assert!(
        http.wait_for_requests(1, std::time::Duration::from_secs(2)),
        "opening the failed collection asked for its albums again"
    );
    assert_eq!(
        http.request_count(),
        1,
        "the second open of the same collection asked again"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|state| {
            state
                .music_open_collections
                .get(&MusicDestination::emby(0))
                .cloned()
        }),
        Some(SOUL.to_string()),
        "the core kept no open collection for the destination"
    );
}
