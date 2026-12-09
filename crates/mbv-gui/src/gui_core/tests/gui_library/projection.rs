//! Tests of the GUI Music projection's Hero, per-group picks, and neighbour
//! warm window (add-gui-library-panel design D13 and D5; gui-collection-dropdown
//! "Each Music group keeps its last picked album"): a group with no pick
//! heroes its first album, each pill reopens on its own pick, the pick's
//! neighbours warm once navigation is idle, the Hero carries the album's
//! facts and tracklist, and a widening selection carries no album the Hero
//! never showed. The tests sit in their own child module of `gui_library` so
//! that file stays within its line ceiling.

use super::*;
use crate::bridge::frame::hero::{GuiHeroFrame, GuiHeroMetaFrame};
use mbv_ui_model::music_grouping::ArtistKey;
use rstest::rstest;

/// The Hero frame the window paints for the active destination.
fn painted_hero(app: &mut App) -> GuiHeroFrame {
    with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the presented destination paints a section")
        .hero
        .expect("the Music Hero paints")
}

/// The text of each Hero meta entry, in paint order: the entry's segments
/// joined.
fn meta_text(meta: &[GuiHeroMetaFrame]) -> Vec<String> {
    meta.iter()
        .map(|entry| {
            entry
                .segments
                .iter()
                .map(|segment| segment.text.as_str())
                .collect()
        })
        .collect()
}

/// The album the Hero shows, by Service id (add-gui-library-panel design D13):
/// the `Album` subject's id. The artist page picks no album, so a page
/// subject reads as no album.
fn hero_album_id(app: &mut App) -> Option<String> {
    gui_music_projection(app, 0)
        .hero
        .and_then(|hero| match hero.subject {
            GuiMusicHeroSubject::Album(album) => Some(album.album_id),
            GuiMusicHeroSubject::Artist(_) => None,
        })
}

/// The Hero's picked album: the `Album` subject, which every test that seeds
/// no artist page pick reads (gui-music-artist-page design D1).
fn hero_album(hero: &GuiMusicHero) -> &GuiMusicAlbum {
    match &hero.subject {
        GuiMusicHeroSubject::Album(album) => album,
        GuiMusicHeroSubject::Artist(_) => panic!("the test seeds no artist page pick"),
    }
}

/// A group with no pick heroes its first album in list order, so the Hero is
/// never blank while the group's albums are loaded (design D13).
#[test]
fn a_group_with_no_pick_heroes_its_first_album() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
        ],
        Vec::new(),
    );
    let first = first_artist(&gui_music_projection(&mut app, 0)).albums[0]
        .album_id
        .clone();

    assert_eq!(hero_album_id(&mut app), Some(first));
}

/// Each pill keeps its own last picked album: a pick on one group survives a
/// switch to another, and reselecting the group reopens on the pick, while the
/// other group with no pick heroes its first album (design D13).
#[test]
fn each_pill_reopens_on_its_own_last_pick() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
        ],
        vec![stored_album(
            "alb-3ft",
            "3 Feet High and Rising",
            "De La Soul",
            1989,
        )],
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowDetail {
            item_id: "alb-paul".into(),
        },
    );

    select_group(&mut app, SOUL);
    assert_eq!(hero_album_id(&mut app), Some("alb-3ft".to_string()));

    select_group(&mut app, HIPHOP);
    assert_eq!(hero_album_id(&mut app), Some("alb-paul".to_string()));
}

/// A stub `App` whose Music store holds `albums` and whose Emby runtime holds
/// no client: a warm's fetch reservation stays visible, and no fetch leaves
/// the process.
fn app_with_warm_albums(albums: Vec<MusicAlbum>) -> App {
    let mut app = app_with_stored_groups(albums, Vec::new());
    app.clear_emby_runtime_for_test();
    app.configure_image_protocol_for_test(Some("kitty".to_string()), true);
    app
}

/// Six albums of one artist, named so the projection's sort order is the
/// declared `alb-0` .. `alb-5` order.
fn six_warm_albums() -> Vec<MusicAlbum> {
    (0..6)
        .map(|index| {
            stored_album(
                &format!("alb-{index}"),
                &format!("Album {index}"),
                "Beastie Boys",
                1986,
            )
        })
        .collect()
}

/// The albums neighbouring the pick are warmed, one behind and three ahead:
/// the TUI's grouped-Music neighbour window
/// (`openspec/specs/music-library-hero/spec.md`) over this Client's
/// projection. The pick itself is the Hero's own fetch.
#[test]
fn the_picked_albums_neighbours_are_warmed() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_warm_albums(six_warm_albums());
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowDetail {
            item_id: "alb-3".into(),
        },
    );
    // The pick's own move closed the warm gate; the next idle pass opens it.
    app.backdate_navigation_for_test(std::time::Duration::from_secs(1));

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        projection
            .hero
            .as_ref()
            .map(|hero| hero_album(hero).album_id.as_str()),
        Some("alb-3"),
        "alb-3 is the picked album"
    );
    let warmed: Vec<String> = (0..6)
        .map(|index| format!("alb-{index}:P"))
        .filter(|key| app.card_image_loading_for_test(key))
        .collect();
    assert_eq!(
        warmed,
        ["alb-2:P", "alb-4:P", "alb-5:P"],
        "one behind and three ahead warm; the pick and the two behind do not"
    );
}

/// A pick move warms nothing: it stamps navigation, so the neighbours wait for
/// the idle window and fast arrow traffic issues no fetch (the TUI's idle
/// gate).
#[test]
fn a_pick_move_warms_no_neighbour_until_navigation_is_idle() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_warm_albums(six_warm_albums());
    app.backdate_navigation_for_test(std::time::Duration::from_secs(1));

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowDetail {
            item_id: "alb-3".into(),
        },
    );
    let projection = gui_music_projection(&mut app, 0);

    assert!(projection.hero.is_some(), "the pick still heroes its album");
    let warmed: Vec<String> = (0..6)
        .map(|index| format!("alb-{index}:P"))
        .filter(|key| app.card_image_loading_for_test(key))
        .collect();
    assert!(
        warmed.is_empty(),
        "a pick move closes the gate, so no neighbour art warms: {warmed:?}"
    );
}

/// The Hero's facts for the picked album: the artist header, the album block,
/// and the tracklist from the cached tracks (add-gui-library-panel design D5),
/// and the painted Hero's own name as its title with the artist leading its
/// meta line (design D3 of `gui-library-first-layout`).
#[test]
fn a_picked_album_with_cached_tracks_yields_the_hero_facts_and_tracklist() {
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
        vec![
            cached_track("trk-1", "Rhymin & Stealin", 1, 248),
            cached_track("trk-2", "The New Style", 2, 275),
        ],
    );
    app.seed_album_track_items_for_test(
        "alb-paul",
        vec![cached_track("trk-3", "Shake Your Rump", 1, 195)],
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowDetail {
            item_id: "alb-ill".into(),
        },
    );

    let hero = gui_music_projection(&mut app, 0)
        .hero
        .expect("the picked album has a Hero");

    assert_eq!(hero.artist, "Beastie Boys");
    assert_eq!(hero.collections, ["Hip-Hop"]);
    assert_eq!(hero.album_count, 2, "the artist's albums in the union");
    let album = hero_album(&hero);
    assert_eq!(album.year, "1986");
    assert_eq!(album.name, "Licensed to Ill");
    assert_eq!(
        album.total,
        Some(GuiMusicTrackTotal {
            count: 2,
            duration: "8:43".to_string(),
        })
    );
    let tracklist: Vec<(i64, &str, &str)> = album
        .tracks
        .iter()
        .flatten()
        .map(|track| (track.number, track.name.as_str(), track.duration.as_str()))
        .collect();
    assert_eq!(
        tracklist,
        [
            (1, "Rhymin & Stealin", "4:08"),
            (2, "The New Style", "4:35")
        ]
    );
    assert_eq!(
        hero.artist_tracks,
        Some(GuiMusicTrackTotal {
            count: 3,
            duration: "11:58".to_string(),
        }),
        "the artist header counts every loaded album's tracks"
    );

    let frame = painted_hero(&mut app);
    assert_eq!(
        frame.title, "Licensed to Ill",
        "the album's own name is the Hero's title"
    );
    assert!(
        !frame.title_link,
        "an album sits inside its artist, so its title opens nothing"
    );
    assert_eq!(
        meta_text(&frame.meta),
        ["Beastie Boys", "1986", "2 tracks", "8:43"],
        "the artist leads, then the album's year, track count, and time: no selected collections"
    );
}

/// The artist header's track count and total time wait for every one of the
/// artist's album tracklists (add-gui-library-panel design D5).
#[test]
fn the_artist_total_waits_for_every_albums_tracklist() {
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
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowDetail {
            item_id: "alb-ill".into(),
        },
    );

    let hero = gui_music_projection(&mut app, 0)
        .hero
        .expect("the picked album has a Hero");

    assert!(
        hero_album(&hero).total.is_some(),
        "the picked album's tracks are cached"
    );
    assert_eq!(
        hero.artist_tracks, None,
        "the artist's second album holds no tracklist yet"
    );
}

/// A second checked group keeps the Hero (gui-collection-dropdown "Each Music
/// group keeps its last picked album"): the pick the one checked group kept
/// carries into the session's union pick on the selection change, so the Hero
/// still shows Paul's Boutique while the union holds it.
#[test]
fn a_second_group_keeps_the_hero() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![stored_album(
            "alb-paul",
            "Paul's Boutique",
            "Beastie Boys",
            1989,
        )],
        vec![stored_album(
            "alb-3ft",
            "3 Feet High and Rising",
            "De La Soul",
            1989,
        )],
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowDetail {
            item_id: "alb-paul".into(),
        },
    );

    crate::gui_core::test_support::stub_gui_state(|gui| {
        install_library_collection(
            &mut app,
            gui,
            MusicDestination::emby(0),
            GuiCollectionSet::Checked(vec![HIPHOP.to_string(), SOUL.to_string()]),
        );
    });

    assert_eq!(
        hero_album_id(&mut app),
        Some("alb-paul".to_string()),
        "the Hero keeps its album while the union holds it"
    );
}

/// A pick under the one effectively-checked group is the kept per-group pick
/// (gui-collection-dropdown "Each Music group keeps its last picked album",
/// review P2): the pick rule reads the effective set the projection paints,
/// so a stored set the catalog trimmed to one group still saves the pick to
/// `library_picks`, which the launch file persists — never to the
/// session-only union pick.
#[test]
fn a_pick_under_the_effectively_single_group_is_kept() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![stored_album(
            "alb-paul",
            "Paul's Boutique",
            "Beastie Boys",
            1989,
        )],
        Vec::new(),
    );
    // The catalog refresh dropped Soul while the stored set still checks
    // both groups: the effective selection is one group.
    app.edit_library_for_test(0, |library| {
        library.nav_stack[0]
            .items
            .retain(|group| group.id == HIPHOP);
    });
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.library_groups.insert(
            MusicDestination::emby(0),
            GuiCollectionSelection {
                set: GuiCollectionSet::Checked(vec![HIPHOP.to_string(), SOUL.to_string()]),
            },
        );
    });

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowDetail {
            item_id: "alb-paul".into(),
        },
    );

    assert_eq!(
        app.gui_library_pick_for_test(0, HIPHOP),
        Some("alb-paul".to_string()),
        "the pick lands in the kept per-group pick"
    );
    assert!(
        !crate::gui_core::test_support::stub_gui_state(|gui| gui
            .music_union_picks
            .contains_key(&MusicDestination::emby(0))),
        "the session-only union pick stays empty"
    );
}

/// A widening carry seeds no album the Hero never showed (design D11,
/// review P2): with All selected and no union pick, checking more groups
/// carries nothing, so resolution falls through to the first collection's
/// first album in catalog order (change `tree-accordion-library-roots` design
/// D6) — never to an album the carry picked out of one collection.
#[test]
fn a_widening_carry_seeds_no_album_the_hero_never_showed() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![stored_album("alb-zeb", "Zebra Album", "Zebra", 1990)],
        vec![stored_album("alb-aar", "Aardvark Album", "Aardvark", 1989)],
    );
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.library_groups.remove(&MusicDestination::emby(0));
    });

    crate::gui_core::test_support::stub_gui_state(|gui| {
        install_library_collection(
            &mut app,
            gui,
            MusicDestination::emby(0),
            GuiCollectionSet::Checked(vec![HIPHOP.to_string(), SOUL.to_string()]),
        );
    });

    assert!(
        !crate::gui_core::test_support::stub_gui_state(|gui| gui
            .music_union_picks
            .contains_key(&MusicDestination::emby(0))),
        "no union pick is seeded from a list-order first album"
    );
    assert_eq!(
        hero_album_id(&mut app),
        Some("alb-zeb".to_string()),
        "the first collection's first album is the Hero"
    );
}

/// A folder-based artist row, grouped by name, takes the Service artist item id
/// its level fill's tracks named for that name: the row requests that artist's
/// image instead of painting the media kind with no source.
#[test]
fn a_fallback_artist_row_requests_the_artist_item_its_tracks_named() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(Vec::new(), Vec::new());
    app.record_artist_name_for_test("Beastie Boys", "artist-7");

    assert_eq!(
        music_artist_row_art(&app, None, &ArtistKey::Fallback("Beastie Boys".into())),
        GuiRowArt::Loading
    );
}

/// A Music artist row's art is the artist's own image when the Service names
/// the artist (gui-delineated-rows design D5), read from the row cache alone,
/// and the fallback identity — a name the Service never named — has no source.
/// The Music Hero shows albums, so the artist's own `Primary` is the row's
/// image; the projection's own rows carry that art beside their media kind.
#[test]
fn an_artist_row_shows_a_services_image_only_when_the_service_names_it() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        Vec::new(),
    );
    let key = mbv_images::row::emby_row_request_for(
        "artist-1",
        "",
        &mbv_emby_model::EmbyImageTags::default(),
        true,
        mbv_images::RowSize::Compact,
    )
    .cache_key;
    let cover = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        72,
        72,
        image::Rgba([20, 40, 60, 255]),
    ));
    app.seed_card_image_for_test(key.clone(), cover);

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        first_artist(&projection).art,
        GuiRowArt::NoSource,
        "an artist row the Service names no artist id for has no source"
    );
    assert_eq!(first_artist(&projection).media, GuiRowMediaKind::Audio);
    assert_eq!(
        music_artist_row_art(&app, None, &ArtistKey::Service("artist-1".into())),
        GuiRowArt::Image {
            key: key.clone(),
            square: true
        },
        "a Service-named artist shows its own cached image"
    );
    assert_eq!(
        music_artist_row_art(&app, None, &ArtistKey::Fallback("Beastie Boys".into())),
        GuiRowArt::NoSource
    );
}

/// What a Hero-subject case seeds as the library's artist page pick
/// (gui-music-artist-page design D8).
#[derive(Clone, Copy)]
enum PagePick {
    /// No pick: `music_artist_pages` stays empty.
    None,
    /// The union artist's own key, read from the projection so the case never
    /// names the key kind the grouping rule derives.
    UnionArtist,
    /// A key the union does not hold.
    OutsideUnion,
}

/// The Hero subject a case expects, with the facts the resolution rule owns.
#[derive(Clone, Copy, Debug)]
enum Subject {
    /// The `Album` subject, by the album's Service id.
    Album(&'static str),
    /// The `Artist` page: its albums in the union's order, and its year span.
    ArtistPage {
        albums: &'static [&'static str],
        years: Option<(&'static str, &'static str)>,
    },
}

/// Seed the case's page pick in the GUI state the projection reads.
fn seed_page_pick(app: &mut App, page_pick: PagePick) {
    let projection = gui_music_projection(app, 0);
    let pick = match page_pick {
        PagePick::None => return,
        PagePick::UnionArtist => first_artist_pick(&projection),
        PagePick::OutsideUnion => GuiMusicArtistPagePick {
            collection: first_artist_pick(&projection).collection,
            artist_key: ArtistKey::Fallback("No Such Artist".into()),
        },
    };
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.music_artist_pages
            .insert(MusicDestination::emby(0), pick);
    });
}

/// Assert the Hero's subject against the case's expectation: the album by id,
/// or the artist page with its albums in the union's order and its year span.
fn assert_subject(hero: &GuiMusicHero, expected: Subject) {
    match (&expected, &hero.subject) {
        (Subject::Album(album_id), GuiMusicHeroSubject::Album(album)) => {
            assert_eq!(album.album_id, *album_id);
        }
        (Subject::ArtistPage { albums, years }, GuiMusicHeroSubject::Artist(page)) => {
            let ids: Vec<&str> = page
                .albums
                .iter()
                .map(|album| album.album_id.as_str())
                .collect();
            assert_eq!(
                ids, *albums,
                "the page holds the artist's albums in the union's order"
            );
            let years = years.map(|(first, last)| (first.to_string(), last.to_string()));
            assert_eq!(page.years, years, "the first and last release year");
        }
        _ => panic!("the subject {expected:?} does not match {:?}", hero.subject),
    }
}

/// The title the case's subject paints (design D3): the album's own name, or
/// the artist's name for the artist page.
fn subject_title(subject: Subject) -> &'static str {
    match subject {
        Subject::Album("alb-ill") => "Licensed to Ill",
        Subject::Album("alb-paul") => "Paul's Boutique",
        Subject::Album(other) => panic!("the table seeds no album {other}"),
        Subject::ArtistPage { .. } => "Beastie Boys",
    }
}

/// The case's first meta entry (design D3): the album's artist, or the artist
/// page's album count — never the selected collections.
fn subject_meta_lead(subject: Subject) -> &'static str {
    match subject {
        Subject::Album(_) => "Beastie Boys",
        Subject::ArtistPage { .. } => "2 albums",
    }
}

/// The Hero subject's resolution rule (gui-music-artist-page design D1, D8):
/// no page pick heroes the album; a page pick for an artist the union holds
/// heroes the artist page with the artist's albums in the union's order and
/// the year span; a page pick for an artist the union does not hold heroes
/// the album — the union test is the one rule that drops the page, the spec's
/// "A selection that drops the artist"; and an album pick after a page pick
/// heroes that album with the page entry gone, the spec's "An album row ends
/// the artist page".
#[rstest]
#[case::no_page_pick(PagePick::None, None, Subject::Album("alb-ill"))]
#[case::page_pick_the_union_holds(
    PagePick::UnionArtist,
    None,
    Subject::ArtistPage {
        albums: &["alb-ill", "alb-paul"],
        years: Some(("1986", "1989")),
    },
)]
#[case::page_pick_the_union_drops(PagePick::OutsideUnion, None, Subject::Album("alb-ill"))]
#[case::an_album_pick_ends_the_page(
    PagePick::UnionArtist,
    Some("alb-paul"),
    Subject::Album("alb-paul")
)]
fn the_hero_subject_resolves_the_page_pick_against_the_union(
    #[case] page_pick: PagePick,
    #[case] then_pick: Option<&str>,
    #[case] expected: Subject,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
        ],
        Vec::new(),
    );
    seed_page_pick(&mut app, page_pick);
    if let Some(album_id) = then_pick {
        apply_gui_library_command(
            &mut app,
            GuiLibraryCommand::ShowDetail {
                item_id: album_id.to_string(),
            },
        );
    }

    let hero = gui_music_projection(&mut app, 0)
        .hero
        .expect("the Hero is never blank while the albums are loaded");

    assert_subject(&hero, expected);
    let frame = painted_hero(&mut app);
    assert_eq!(
        frame.title,
        subject_title(expected),
        "the picked item's own name titles the Hero"
    );
    assert_eq!(
        meta_text(&frame.meta).first().cloned(),
        Some(subject_meta_lead(expected).to_owned()),
        "the meta line leads with the larger unit's name, or the page's album count"
    );
    if then_pick.is_some() {
        assert!(
            crate::gui_core::test_support::stub_gui_state(|gui| !gui
                .music_artist_pages
                .contains_key(&MusicDestination::emby(0))),
            "the album pick removes the library's page entry"
        );
    }
}
