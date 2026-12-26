//! Tests of the destinations the GUI Library presents and the window-facing
//! seams it routes (add-gui-library-panel design D2 and D3 rule 3; row 8.1
//! presents the plain Emby libraries beside Music): the frame's tabs name
//! every Emby library in catalog order and mark the active one current, a
//! Music item's row menu leaves out the played toggle, the openUrl command
//! opens an http or https url through the shared opener and no other scheme,
//! and an interrupted art fetch's retry is due in the window that holds its
//! retry time. The tests sit in their own child module of `gui_library` so
//! that file stays within its line ceiling.

use super::*;
use crate::gui_core::gui_library::{
    GuiEmbyDestination, collections_for_test, destination_of, destination_service,
    emby_destinations, members,
};
use mbv_config::{LibraryAggregation, TabIdentity};
use mbv_subsonic::{MusicFolder, SubsonicAuth, SubsonicClient};
use mbv_ui_model::music_grouping::ArtistKey;
use rstest::rstest;

/// A stub `App` whose catalog holds `libraries` in order, each as a
/// collection folder of the given collection type (`""` for a typeless one).
fn app_with_libraries(libraries: &[(&str, &str)]) -> App {
    let mut app = make_app_stub();
    for (name, collection_type) in libraries {
        let mut library = make_item(name, "CollectionFolder");
        library.collection_type = collection_type.to_string();
        library.is_folder = true;
        app.push_library_for_test(LibraryTab::new(library));
    }
    app
}

/// Two visible libraries of one type aggregate into one destination at the
/// first member's position, labelled with the collection type when no name is
/// configured (design D1, D2).
#[test]
fn two_visible_members_aggregate_under_the_collection_type_name() {
    let app = app_with_libraries(&[
        ("Music A", "music"),
        ("Movies", "movies"),
        ("Music B", "music"),
    ]);

    assert_eq!(
        emby_destinations(&app),
        vec![
            GuiEmbyDestination {
                lead: 0,
                label: "music".to_string(),
                members: vec![0, 2],
            },
            GuiEmbyDestination {
                lead: 1,
                label: "Movies".to_string(),
                members: vec![1],
            },
        ]
    );
    assert_eq!(destination_of(&app, 2), Some(0));
    assert_eq!(members(&app, 0), vec![0, 2]);
}

/// A configured aggregate name labels the destination instead of the
/// collection type (design D2).
#[test]
fn an_aggregate_takes_its_configured_name() {
    let mut app = app_with_libraries(&[("Music A", "music"), ("Music B", "music")]);
    app.config_for_test(|config| {
        config.library_aggregation.insert(
            "music".to_string(),
            LibraryAggregation {
                aggregate_libraries: true,
                aggregate_name: Some("Music".to_string()),
            },
        );
    });

    assert_eq!(emby_destinations(&app)[0].label, "Music");
}

/// One visible member of a type is a no-op: it keeps its own destination and
/// its own name (design D2).
#[test]
fn one_visible_member_keeps_its_own_name() {
    let app = app_with_libraries(&[("Movies", "movies")]);

    assert_eq!(
        emby_destinations(&app),
        vec![GuiEmbyDestination {
            lead: 0,
            label: "Movies".to_string(),
            members: vec![0],
        }]
    );
}

/// A hidden library is not a member and has no destination of its own (design
/// D2).
#[test]
fn a_hidden_library_is_not_a_member() {
    let mut app = app_with_libraries(&[("Music A", "music"), ("Music B", "music")]);
    app.config_for_test(|config| config.hidden_libraries.push("music a".to_string()));

    assert_eq!(destination_of(&app, 0), None);
    assert_eq!(destination_of(&app, 1), Some(1));
    assert_eq!(members(&app, 1), vec![1]);
}

/// A library named in `feed_view_libraries` is not eligible and keeps its own
/// destination (design D2).
#[test]
fn a_feed_view_library_keeps_its_own_destination() {
    let mut app = app_with_libraries(&[("Music A", "music"), ("Music B", "music")]);
    app.config_for_test(|config| config.feed_view_libraries.push("music b".to_string()));

    let destinations = emby_destinations(&app);
    assert_eq!(destinations.len(), 2);
    assert_eq!(destinations[0].members, vec![0]);
    assert_eq!(destinations[1].label, "Music B");
    assert_eq!(destinations[1].members, vec![1]);
}

/// Libraries without a collection type never aggregate; each keeps its own
/// destination (design D2).
#[test]
fn typeless_libraries_keep_their_own_destinations() {
    let app = app_with_libraries(&[("Mixed A", ""), ("Mixed B", "")]);

    assert_eq!(destination_of(&app, 0), Some(0));
    assert_eq!(destination_of(&app, 1), Some(1));
}

/// A stub `App` whose catalog holds `libraries` in order, each with its own
/// stable id, name, and collection type.
fn app_with_member_libraries(libraries: &[(&str, &str, &str)]) -> App {
    let mut app = make_app_stub();
    for (id, name, collection_type) in libraries {
        let mut library = make_item(name, "CollectionFolder");
        library.id = (*id).to_string();
        library.collection_type = (*collection_type).to_string();
        library.is_folder = true;
        app.push_library_for_test(LibraryTab::new(library));
    }
    app
}

/// A non-Music aggregate's dropdown lists its member libraries and starts on
/// All (change `aggregate-libraries` "Member libraries are the selector",
/// "Other collection types combine member libraries").
#[test]
fn a_member_aggregate_dropdown_lists_its_member_libraries() {
    let app =
        app_with_member_libraries(&[("lib-a", "First", "movies"), ("lib-b", "Second", "movies")]);

    let selector = stub_gui_state(|gui| {
        collections_for_test(&app, gui, GuiCollectionTarget::EmbyLibraries(0))
    });

    let entries: Vec<(&str, &str)> = selector
        .entries
        .iter()
        .map(|entry| (entry.key.as_str(), entry.name.as_str()))
        .collect();
    assert_eq!(
        entries,
        [("lib-a", "First"), ("lib-b", "Second")],
        "the members are the dropdown's entries"
    );
    assert!(selector.all, "the aggregate starts on All");
}

/// Checking one aggregate member stores that library under the lead's index
/// and narrows the effective set to it (change `aggregate-libraries` "A
/// checked set narrows the list").
#[test]
fn checking_an_aggregate_member_stores_the_member_library() {
    let mut app =
        app_with_member_libraries(&[("lib-a", "First", "movies"), ("lib-b", "Second", "movies")]);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::EmbyLibraries(0),
            key: "lib-b".to_string(),
        },
    );

    assert_eq!(
        stub_gui_state(|state| {
            state
                .emby_library_sets
                .get(&0)
                .map(|stored| stored.set.clone())
        }),
        Some(GuiCollectionSet::Checked(vec!["lib-b".to_string()])),
        "the checked member is the stored selection, keyed by the lead"
    );
    let selector = stub_gui_state(|gui| {
        collections_for_test(&app, gui, GuiCollectionTarget::EmbyLibraries(0))
    });
    let checked: Vec<&str> = selector
        .entries
        .iter()
        .filter(|entry| entry.checked)
        .map(|entry| entry.key.as_str())
        .collect();
    assert_eq!(
        checked,
        ["lib-b"],
        "the effective set checks only the member the user chose"
    );
    assert!(!selector.all, "a checked member is not All");
}

/// Aggregation off keeps one destination per library, as before the change
/// (design D2).
#[test]
fn aggregation_off_keeps_one_destination_per_library() {
    let mut app = app_with_libraries(&[("Music A", "music"), ("Music B", "music")]);
    app.config_for_test(|config| {
        config.library_aggregation.insert(
            "music".to_string(),
            LibraryAggregation {
                aggregate_libraries: false,
                aggregate_name: None,
            },
        );
    });

    let destinations = emby_destinations(&app);
    assert_eq!(destinations.len(), 2);
    assert_eq!(destinations[0].label, "Music A");
    assert_eq!(destinations[1].label, "Music B");
}

/// The identity an Emby fixture library carries: `make_item` gives every
/// library the same id, so one helper names the identity the tabs of this
/// file's fixtures present.
fn emby_identity() -> TabIdentity {
    TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: "id".to_string(),
    }
}

/// A stub `App` whose catalog holds two Grouped Music libraries around a
/// Movies library, so the tabs present every Emby library in catalog order
/// (row 8.1 presents the plain Emby libraries beside Music). No Service
/// client: the tab projection reads the catalog alone.
fn app_with_two_music_libraries() -> App {
    let mut app = make_app_stub();
    app.seed_music_levels_for_test(&["group", "album"]);
    for (name, collection_type) in [
        ("Music A", "music"),
        ("Movies", "movies"),
        ("Music B", "music"),
    ] {
        let mut library = make_item(name, "CollectionFolder");
        library.collection_type = collection_type.to_string();
        library.is_folder = true;
        app.push_library_for_test(LibraryTab::new(library));
    }
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app
}

/// An aggregate destination presents one frame labelled with its name at its
/// first member's position, and its non-lead members present no frame (design
/// D1, D2; the spec's "One tab per aggregate destination").
#[test]
fn an_aggregate_presents_one_frame_with_its_name_at_its_first_members_position() {
    let app = app_with_two_music_libraries();

    let tabs = gui_library_tabs(&app).tabs;

    assert_eq!(
        tabs,
        vec![
            GuiLibraryTab {
                position: 1,
                label: "music".to_string(),
                service: "Emby".to_string(),
                icon: GuiLibraryIcon::Music,
                identity: emby_identity(),
            },
            GuiLibraryTab {
                position: 2,
                label: "Movies".to_string(),
                service: "Emby".to_string(),
                icon: GuiLibraryIcon::Movies,
                identity: emby_identity(),
            },
        ],
        "one aggregate frame named by the type at the first member's position"
    );
}

/// The frame's destination tabs (row 4.3, design D2; row 8.1 presents the
/// plain Emby libraries beside Music): with aggregation off, one tab per Emby
/// library in catalog order, each naming the position the open-destination
/// command takes.
#[test]
fn the_tabs_present_every_emby_library_in_catalog_order() {
    let mut app = app_with_two_music_libraries();
    app.config_for_test(|config| {
        config.library_aggregation.insert(
            "music".to_string(),
            LibraryAggregation {
                aggregate_libraries: false,
                aggregate_name: None,
            },
        );
    });

    let tabs = gui_library_tabs(&app).tabs;

    assert_eq!(
        tabs,
        vec![
            GuiLibraryTab {
                position: 1,
                label: "Music A".to_string(),
                service: "Emby".to_string(),
                icon: GuiLibraryIcon::Music,
                identity: emby_identity(),
            },
            GuiLibraryTab {
                position: 2,
                label: "Movies".to_string(),
                service: "Emby".to_string(),
                icon: GuiLibraryIcon::Movies,
                identity: emby_identity(),
            },
            GuiLibraryTab {
                position: 3,
                label: "Music B".to_string(),
                service: "Emby".to_string(),
                icon: GuiLibraryIcon::Music,
                identity: emby_identity(),
            },
        ],
        "every Emby library presents a tab, and the positions are the open command's"
    );
}

/// Contract (change `gui-library-navigation-sidebar` design D2): every
/// presented destination kind resolves the Service group label its tab
/// carries, so the Library sidebar groups destinations by Service without a
/// window file naming a Service or a destination of its own. Home presents no
/// tab and so names no group.
#[rstest]
#[case::an_emby_music_destination(
    GuiDestinationKind::Music {
        dest: MusicDestination::emby(0),
    },
    Some("Emby")
)]
#[case::a_subsonic_music_destination(
    GuiDestinationKind::Music {
        dest: MusicDestination::subsonic(0),
    },
    Some("Subsonic")
)]
#[case::a_shows_destination(GuiDestinationKind::Shows { lib_idx: 0 }, Some("Emby"))]
#[case::a_plain_emby_library(GuiDestinationKind::Library { lib_idx: 0 }, Some("Emby"))]
#[case::an_audiobooks_destination(
    GuiDestinationKind::Audiobooks { lib_idx: 0 },
    Some("Audiobookshelf")
)]
#[case::a_podcasts_destination(
    GuiDestinationKind::Podcasts { lib_idx: 0 },
    Some("Audiobookshelf")
)]
#[case::the_books_destination(GuiDestinationKind::Books, Some("OPDS"))]
#[case::the_feeds_destination(GuiDestinationKind::Feeds, Some("Feeds"))]
#[case::home(GuiDestinationKind::Home, None)]
fn a_destination_kind_resolves_its_service_group_label(
    #[case] kind: GuiDestinationKind,
    #[case] expected: Option<&'static str>,
) {
    assert_eq!(destination_service(kind), expected);
}

/// The current tab (row 4.3, design D2): the active tab's position while the
/// active destination is one of the presented ones. A non-lead member's tab
/// marks its aggregate destination's frame (design D1).
#[test]
fn the_current_tab_names_the_active_presented_destination() {
    let mut app = app_with_two_music_libraries();
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 2));

    assert_eq!(
        gui_library_tabs(&app).current,
        Some(1),
        "the member's tab marks its aggregate destination"
    );
}

/// Tab positions stay count-aware (the spec's "One tab per aggregate
/// destination"): the Audiobookshelf and Feeds positions follow the Emby
/// library count, not the presented frame count, so an aggregate's fewer
/// frames never make another Service's position collide.
#[test]
fn count_aware_positions_keep_aggregates_audiobookshelf_and_feeds_apart() {
    let mut app = app_with_two_music_libraries();
    app.seed_gui_abs_libraries_for_test();
    app.seed_gui_feeds_for_test(&[("Feed", "http://feed")]);

    let tabs = gui_library_tabs(&app).tabs;

    assert_eq!(
        tabs.iter()
            .map(|tab| (tab.position, tab.label.as_str()))
            .collect::<Vec<_>>(),
        [
            (1, "music"),
            (2, "Movies"),
            (4, "Audiobooks"),
            (5, "Podcasts"),
            (6, "Feeds"),
        ],
        "the positions follow the Emby count, so no two destinations collide"
    );
}

/// A stub `App` presenting one destination per Service and kind: two Music
/// libraries that aggregate, a Movies library, an Audiobookshelf book and
/// podcast library, one Subsonic music folder, and a feed subscription.
fn app_with_one_destination_per_service() -> App {
    let http = MockHttp::new();
    let mut app = app_with_two_music_libraries();
    app.seed_gui_abs_libraries_for_test();
    app.seed_gui_feeds_for_test(&[("Feed", "http://feed")]);
    app.install_subsonic_music_for_test(
        vec![MusicFolder {
            id: "folder-a".to_string(),
            name: Some("Music folder-a".to_string()),
        }],
        SubsonicClient::new(
            "http://127.0.0.1:1",
            "reader",
            &SubsonicAuth::Password("secret".into()),
        )
        .expect("the client builds")
        .with_test_agent(http.agent()),
    );
    app
}

/// Contract (design D1 of `add-miniview-navigation-rail`; spec *Each library
/// type has one icon*): every tab carries the icon of the destination it names
/// — the Emby library's collection type, the Audiobookshelf library's kind, the
/// Subsonic folder's music icon, and the Feeds section's icon — and an aggregate
/// carries its members' type's icon.
#[test]
fn every_tab_carries_its_destinations_icon() {
    let app = app_with_one_destination_per_service();

    assert_eq!(
        gui_library_tabs(&app)
            .tabs
            .iter()
            .map(|tab| (tab.label.as_str(), tab.icon))
            .collect::<Vec<_>>(),
        [
            ("music", GuiLibraryIcon::Music),
            ("Movies", GuiLibraryIcon::Movies),
            ("Audiobooks", GuiLibraryIcon::Audiobooks),
            ("Podcasts", GuiLibraryIcon::Podcasts),
            ("Music folder-a", GuiLibraryIcon::Music),
            ("Feeds", GuiLibraryIcon::Feeds),
        ],
        "every tab paints the icon of the destination it names"
    );
}

/// Contract (design D5 of `add-miniview-navigation-rail`): each tab carries the
/// destination's stable identity — the value the launch file saves for that
/// destination — so a right press on an unpinned tab pins the destination the
/// next launch restores. Every presented kind is one case, because the core
/// mints the identity per Service: an Emby aggregate, a plain Emby library, an
/// Audiobookshelf book and podcast library, a Subsonic folder, and Feeds.
#[rstest]
#[case::music(TabSelection::library(ServiceKind::Emby, 0), "music")]
#[case::movies(TabSelection::library(ServiceKind::Emby, 1), "Movies")]
#[case::audiobooks(TabSelection::library(ServiceKind::Audiobookshelf, 0), "Audiobooks")]
#[case::podcasts(TabSelection::library(ServiceKind::Audiobookshelf, 1), "Podcasts")]
#[case::subsonic(TabSelection::library(ServiceKind::Subsonic, 0), "Music folder-a")]
#[case::feeds(TabSelection::Feeds, "Feeds")]
fn a_tab_carries_the_identity_the_launch_file_saves(
    #[case] active: TabSelection,
    #[case] label: &str,
) {
    let mut app = app_with_one_destination_per_service();
    app.seed_active_tab_for_test(active);

    let saved = with_stub_gui(&mut app, |core| core.gui_launch_state()).destination;
    let tab = gui_library_tabs(&app)
        .tabs
        .into_iter()
        .find(|tab| tab.label == label)
        .expect("the destination presents its tab");

    assert_eq!(
        tab.identity, saved,
        "the tab carries the identity the launch file saves for its destination"
    );
}

/// The current tab names the plain Emby-library destination the row 8.1
/// presented set added (row 4.3, design D2): the Movies library's tab is
/// current while it is active.
#[test]
fn the_current_tab_names_the_movies_destination() {
    let mut app = app_with_two_music_libraries();
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 1));

    assert_eq!(gui_library_tabs(&app).current, Some(2));
}

/// A runtime membership change clears the aggregate's per-destination state
/// (design D2; the spec's "Membership changes at runtime"): hiding one of two
/// members reverts the destination to the remaining library's own tab, and the
/// lead-keyed kept album and artist page do not leak into it. The first pass observes the aggregate, so the change is the second
/// pass's, as a settings edit or a catalog rebuild makes it while mbv runs.
#[test]
fn hiding_a_member_reverts_the_destination_and_clears_its_state() {
    let mut app = app_with_two_music_libraries();
    stub_gui_state(|gui| {
        gui.music_kept_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .set("alb-a".to_string());
        gui.music_artist_pages
            .entry(MusicDestination::emby(0))
            .or_default()
            .set(GuiMusicArtistPagePick {
                collection: "lib-a".to_string(),
                artist_key: ArtistKey::Fallback("An Artist".to_string()),
            });
        gui.emby_library_sets.insert(
            0,
            GuiCollectionSelection {
                set: GuiCollectionSet::Checked(vec!["lib-a".to_string()]),
            },
        );
    });

    let aggregate = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the aggregate destination paints its section");
    assert_eq!(aggregate.tabs[0].label, "music");

    app.config_for_test(|config| config.hidden_libraries.push("music b".to_string()));
    let reverted = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the remaining destination paints its section");

    assert_eq!(
        reverted
            .tabs
            .iter()
            .map(|tab| (tab.position, tab.label.as_str()))
            .collect::<Vec<_>>(),
        [(1, "Music A"), (2, "Movies")],
        "the destination reverts to the remaining library's own tab"
    );
    stub_gui_state(|gui| {
        assert!(
            !gui.music_kept_albums
                .contains_key(&MusicDestination::emby(0)),
            "the kept album cleared"
        );
        assert!(
            !gui.music_artist_pages
                .contains_key(&MusicDestination::emby(0)),
            "the artist page cleared"
        );
        assert!(
            !gui.emby_library_sets.contains_key(&0),
            "the aggregate's member selection cleared"
        );
    });
}

/// Hiding the library the active destination maps to lands the tab on a
/// presented destination (change `aggregate-libraries` design D2): the hidden
/// library's own tab names no destination, so the tab moves to the next
/// presented one and the Library section keeps painting a destination instead
/// of unpresenting itself.
#[test]
fn hiding_the_active_library_lands_on_a_presented_destination() {
    let mut app = app_with_two_music_libraries();
    app.config_for_test(|config| config.hidden_libraries.push("music a".to_string()));

    with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("a presented destination paints its section");

    assert_eq!(
        app.active_tab(),
        TabSelection::library(ServiceKind::Emby, 1),
        "the tab lands on the next presented destination"
    );
}

/// A Music row's right-click item menu offers the played-state entries no
/// item kind (the context-menu spec's music rule, through the Music seam): the
/// destination is excluded from favourites everywhere, and a neutral album row
/// carries no played state, so the row's menu is the seam's own Play, Shuffle,
/// and Enqueue and nothing else (add-subsonic-service design D3, D12).
#[test]
fn a_music_items_row_menu_leaves_out_the_played_toggle() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let app = app_with_stored_groups(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        Vec::new(),
    );
    let mut app = app;
    app.set_panel_focus(PanelFocus::Library);
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Music {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Album("alb-ill".into()),
        }),
    );

    let menu = gui_library_row_menu(&mut app).expect("the album has a menu");
    let labels: Vec<&str> = menu
        .entries
        .iter()
        .map(|entry| entry.label.as_str())
        .collect();
    assert!(!labels.iter().any(|label| label.contains("Mark")));
    // A Grouped Music library's rows offer no favourites entry either
    // (emby-favourites design D11): the destination is excluded from
    // favourites everywhere. Shuffle sits between Play and Enqueue, and the
    // album's Play keeps the label the pre-seam album menu carried (change
    // `add-subsonic-service` design D3): Play All, Shuffle, Enqueue.
    assert_eq!(labels, ["Play All", "Shuffle", "Enqueue"]);
}

/// A destination row's menu resolves through the provider that painted the
/// row, never the active destination (design D2): an Audiobooks row's menu is
/// the Audiobookshelf builder's while an Emby library is the active
/// destination, so a destination that changed under a stale frame cannot
/// redirect the menu to another provider's store.
#[test]
fn an_audiobookshelf_row_menu_resolves_its_own_provider_under_an_emby_destination() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_two_music_libraries();
    app.seed_gui_abs_libraries_for_test();
    app.seed_gui_abs_books_for_test(
        0,
        &[("book-a", "A Book", Some("An Author"), "Author", 60.0, None)],
    );
    app.set_panel_focus(PanelFocus::Library);
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Audiobookshelf("book-a".into())),
    );

    let menu = gui_library_row_menu(&mut app).expect("the book has a menu");
    let expected = app.build_audiobookshelf_menu_entries(&[
        mbv_ui_model::context_menu::AudiobookshelfMenuTarget::Book {
            library_item_id: "book-a".to_string(),
        },
    ]);
    assert_eq!(
        menu.entries
            .iter()
            .map(|entry| entry.label.as_str())
            .collect::<Vec<_>>(),
        expected.iter().map(|entry| entry.label).collect::<Vec<_>>(),
    );
}

/// The opener the openUrl seam stages: it records the url the core handed
/// the opener, so the test observes the open without a real browser spawn.
static OPENED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn record_open(url: &str) {
    OPENED.lock().unwrap().push(url.to_string());
}

/// The `openUrl` command's trust boundary: the core opens an http or https
/// url through the shared opener, and any other scheme — the url comes from
/// the window — reaches no opener.
#[test]
fn open_url_opens_an_http_url_and_drops_any_other_scheme() {
    let _guard = mbv_client_core::test_seams::OPEN_URL_TEST_LOCK
        .lock()
        .unwrap();
    *mbv_client_core::test_seams::OPEN_URL_OVERRIDE
        .lock()
        .unwrap() = Some(record_open);
    let mut app = make_app_stub();
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::OpenUrl {
            url: "https://www.imdb.com/title/tt0088763/".to_string(),
        },
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::OpenUrl {
            url: "javascript:alert(1)".to_string(),
        },
    );
    *mbv_client_core::test_seams::OPEN_URL_OVERRIDE
        .lock()
        .unwrap() = None;

    assert_eq!(
        *OPENED.lock().unwrap(),
        vec!["https://www.imdb.com/title/tt0088763/".to_string()],
        "the https url opened and the javascript url dropped"
    );
}

/// An interrupted art fetch's retry is reported by the window that holds its
/// retry time (design D3 rule 3, invariant 27): the core keeps each window's
/// start, so the next window does not report it again.
#[test]
fn an_interrupted_art_retry_comes_due_in_the_window_that_holds_it() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    let start = std::time::Instant::now();
    app.interrupt_card_image_fetch_for_test("alb-1:P");
    let hour = std::time::Duration::from_secs(3600);
    let later = start + hour;

    assert!(
        gui_art_retry_due(&app, start, later),
        "the window holds the retry time"
    );
    assert!(
        !gui_art_retry_due(&app, later, later + hour),
        "the next window starts after the retry time"
    );
}
