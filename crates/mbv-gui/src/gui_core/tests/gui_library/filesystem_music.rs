//! Tests of the Filesystem Music destination mapping (change
//! `add-filesystem-service`, design D4, task 8.3): two readable folders
//! aggregate into one destination under the configured name, aggregation off
//! keeps one destination per folder, and a Filesystem folder never joins a
//! Subsonic library. The folder list is the core's own seeded runtime, so no
//! path is read.

use super::*;
use crate::gui_core::gui_library::{
    filesystem_destinations, music_destination_of, music_members, presented_destinations,
};
use rstest::rstest;

const FOLDER_A: &str = "/library/music-a";
const FOLDER_B: &str = "/library/music-b";

/// A stub `App` whose Filesystem Service is Ready with `folders`, each readable
/// as its own flag says.
fn app_with_filesystem_folders(folders: &[(&str, bool)]) -> App {
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(folders);
    app
}

/// Contract (spec `filesystem-music-library`, *Filesystem folders aggregate on
/// their own*, scenarios *Two folders aggregate* and *Aggregation is off*): with
/// aggregation on two readable folders form one destination labelled with
/// `aggregate_name`; with it off each folder keeps its own destination under its
/// own name.
#[rstest]
#[case::aggregated(true, &[(0, "Files", &[0, 1][..])][..])]
#[case::separate(
    false,
    &[(0, "music-a", &[0][..]), (1, "music-b", &[1][..])][..]
)]
fn filesystem_folders_aggregate_on_their_own(
    #[case] aggregate: bool,
    #[case] expected: &[(usize, &str, &[usize])],
) {
    let mut app = app_with_filesystem_folders(&[(FOLDER_A, true), (FOLDER_B, true)]);
    app.config_for_test(|config| config.filesystem.music.aggregate_libraries = aggregate);

    assert_eq!(
        filesystem_destinations(&app)
            .into_iter()
            .map(|destination| (destination.lead, destination.label, destination.members))
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(|(lead, label, members)| (*lead, (*label).to_owned(), members.to_vec()))
            .collect::<Vec<_>>(),
        "the destination mapping follows the aggregation setting"
    );
    assert_eq!(
        presented_destinations(&app),
        expected
            .iter()
            .map(|(lead, ..)| GuiDestinationKind::Music {
                dest: MusicDestination::filesystem(*lead),
            })
            .collect::<Vec<_>>(),
        "every destination presents one tab, and no other Service's library joins it"
    );
}

/// Contract (spec `filesystem-music-library`, *Filesystem folders aggregate on
/// their own*, scenario *A Subsonic and a Filesystem Music library*): the
/// Filesystem mapping reads the added folders alone, so one Subsonic music
/// folder and one Filesystem folder stay two destinations, and neither
/// destination's members hold the other Service's library.
#[test]
fn a_subsonic_and_a_filesystem_library_stay_separate() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_filesystem_folders(&[(FOLDER_A, true)]);
    app.install_subsonic_music_for_test(
        vec![mbv_subsonic::MusicFolder {
            id: "folder-a".to_string(),
            name: Some("Music folder-a".to_string()),
        }],
        subsonic_client(&http),
    );

    assert_eq!(
        presented_destinations(&app),
        vec![
            GuiDestinationKind::Music {
                dest: MusicDestination::subsonic(0),
            },
            GuiDestinationKind::Music {
                dest: MusicDestination::filesystem(0),
            },
        ],
        "the two Services present their own destination"
    );
    let subsonic = MusicDestination::subsonic(0);
    let filesystem = MusicDestination::filesystem(0);
    assert_eq!(
        music_members(&app, subsonic),
        vec![subsonic],
        "the Subsonic destination holds no Filesystem folder"
    );
    assert_eq!(
        music_members(&app, filesystem),
        vec![filesystem],
        "the Filesystem destination holds no Subsonic folder"
    );
    assert_eq!(
        music_destination_of(&app, filesystem),
        filesystem,
        "a single folder is its own destination"
    );
}

/// Contract (change `add-filesystem-service`, design D4): a member folder of a
/// Filesystem aggregate resolves to its destination's lead, so the active tab
/// names the aggregate and the top bar marks the one tab it paints instead of a
/// position no tab holds. With aggregation off each folder keeps its own
/// destination, so the second folder's own position is current.
#[rstest]
#[case::aggregated(true, MusicDestination::filesystem(0), Some(1))]
#[case::separate(false, MusicDestination::filesystem(1), Some(2))]
fn a_member_folder_tab_names_the_destination_that_holds_it(
    #[case] aggregate: bool,
    #[case] expected: MusicDestination,
    #[case] current: Option<usize>,
) {
    let mut app = app_with_filesystem_folders(&[(FOLDER_A, true), (FOLDER_B, true)]);
    app.config_for_test(|config| config.filesystem.music.aggregate_libraries = aggregate);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Filesystem, 1));

    assert_eq!(
        gui_active_destination(&app),
        Some(GuiDestinationKind::Music { dest: expected }),
        "the active tab names the destination that holds the folder"
    );
    assert_eq!(
        gui_library_tabs(&app).current,
        current,
        "the current mark names the position of a painted tab"
    );
}

/// Regression: adding a readable Filesystem folder must advance the Feeds tab's
/// position past the folder rather than leaving both tabs on the same position
/// (which gave both tabs the active style when the folder was selected).
#[test]
fn feeds_tab_position_follows_readable_filesystem_folders() {
    let mut app = app_with_filesystem_folders(&[(FOLDER_A, true)]);
    app.push_feed_subscription_for_test(mbv_config::FeedSubscription {
        name: "News".into(),
        url: "https://example.invalid/feed.xml".into(),
        kind: mbv_queue::FeedKind::Audio,
    });
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Filesystem, 0));

    let tabs = gui_library_tabs(&app);
    let positions: Vec<(&str, usize)> = tabs
        .tabs
        .iter()
        .map(|tab| (tab.label.as_str(), tab.position))
        .collect();
    assert_eq!(positions, vec![("music-a", 1), ("Feeds", 2)]);
    assert_eq!(tabs.current, Some(1));
}

/// Contract (spec `filesystem-music-library`, *Each readable Filesystem folder
/// is a Music destination* & *Filesystem folders aggregate on their own*):
/// `[filesystem] name` overrides the destination label for both a single folder
/// and an aggregated multi-folder destination.
#[rstest]
#[case::single(&[(FOLDER_A, true)][..])]
#[case::aggregated(&[(FOLDER_A, true), (FOLDER_B, true)][..])]
fn filesystem_name_override_labels_single_and_aggregated_destinations(
    #[case] folders: &[(&str, bool)],
) {
    let mut app = app_with_filesystem_folders(folders);
    app.config_for_test(|config| config.filesystem.name = Some("Local Audio".to_owned()));

    let labels: Vec<String> = filesystem_destinations(&app)
        .into_iter()
        .map(|destination| destination.label)
        .collect();
    assert_eq!(labels, vec!["Local Audio".to_owned()]);
}

/// Contract (spec `filesystem-music-library`, *A Filesystem destination toggles
/// between plain folder view and grouped view* & *Plain folder view shows
/// folders as top-level branches in the tree*): Folders view is the default,
/// lists immediate sub-folders at depth 0 (and each added folder at depth 0
/// when aggregated), and toggling to Grouped and back preserves
/// `[filesystem.music] levels`.
#[test]
fn filesystem_defaults_to_folders_view_and_toggles_to_grouped() {
    use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowRole};
    use crate::bridge::intent::GuiListAct;
    use crate::gui_core::gui_library::filesystem_folders::{
        FilesystemViewMode, VIEW_CHOICE_ID, VIEW_FOLDERS_KEY, VIEW_GROUPED_KEY,
    };

    let mut core = crate::gui_core::GuiCore::new(app_with_filesystem_folders(&[(FOLDER_A, true)]));
    let ambient = format!("{FOLDER_A}/Ambient");
    let soundtracks = format!("{FOLDER_A}/Soundtracks");
    core.app_mut().seed_filesystem_folder_listing_for_test(
        FOLDER_A,
        &[(&ambient, "Ambient"), (&soundtracks, "Soundtracks")],
        vec![mbv_music_model::MusicTrack {
            id: format!("{FOLDER_A}/intro.flac"),
            title: "intro".to_owned(),
            album_id: FOLDER_A.to_owned(),
            disc: 0,
            number: 0,
            duration_secs: 90,
            artist: String::new(),
        }],
    );
    core.app_mut()
        .seed_active_tab_for_test(TabSelection::library(ServiceKind::Filesystem, 0));
    let dest = MusicDestination::filesystem(0);

    assert_eq!(
        core.gui.filesystem_view_mode(dest),
        FilesystemViewMode::Folders
    );
    let section = core.gui_library_section().expect("section renders");
    let titles: Vec<(&str, GuiRowRole, usize)> = section
        .list
        .rows
        .iter()
        .map(|row| (row.cells.title.as_str(), row.role, row.depth))
        .collect();
    assert_eq!(
        titles,
        vec![
            ("Ambient", GuiRowRole::Root, 0),
            ("Soundtracks", GuiRowRole::Root, 0),
            ("intro", GuiRowRole::Leaf, 0),
        ]
    );
    assert_eq!(section.list.header.choices.len(), 1);
    assert_eq!(section.list.header.choices[0].label, "Folders");

    let levels_before = core
        .app()
        .with_config(|config| config.filesystem.music.levels.clone());
    let _ = core.resolve_library_list(&GuiListAct::Choose(
        GuiChoiceId::new(VIEW_CHOICE_ID),
        GuiChoiceKey::new(VIEW_GROUPED_KEY),
    ));
    assert_eq!(
        core.gui.filesystem_view_mode(dest),
        FilesystemViewMode::Grouped
    );
    assert_eq!(
        core.app()
            .with_config(|config| config.filesystem.music.levels.clone()),
        levels_before
    );
    let grouped = core.gui_library_section().expect("grouped section renders");
    assert_eq!(grouped.list.header.choices[0].label, "Grouped");

    let _ = core.resolve_library_list(&GuiListAct::Choose(
        GuiChoiceId::new(VIEW_CHOICE_ID),
        GuiChoiceKey::new(VIEW_FOLDERS_KEY),
    ));
    assert_eq!(
        core.gui.filesystem_view_mode(dest),
        FilesystemViewMode::Folders
    );
}

/// Contract (spec `filesystem-music-library`, *Filesystem folders aggregate on
/// their own*): in Folders view with aggregation on and two readable folders,
/// each added folder is a top-level branch at depth 0.
#[test]
fn aggregated_folders_view_lists_each_added_folder_at_depth_zero() {
    use crate::bridge::frame::list::GuiRowRole;

    let mut core = crate::gui_core::GuiCore::new(app_with_filesystem_folders(&[
        (FOLDER_A, true),
        (FOLDER_B, true),
    ]));
    core.app_mut()
        .seed_active_tab_for_test(TabSelection::library(ServiceKind::Filesystem, 0));

    let section = core.gui_library_section().expect("section renders");
    let roots: Vec<(&str, GuiRowRole, usize)> = section
        .list
        .rows
        .iter()
        .map(|row| (row.cells.title.as_str(), row.role, row.depth))
        .collect();
    assert_eq!(
        roots,
        vec![
            ("music-a", GuiRowRole::Root, 0),
            ("music-b", GuiRowRole::Root, 0),
        ]
    );
}

/// Contract (spec `item-library-navigation`, *A Filesystem queue item navigates
/// to its album*, scenario *Find in Library on a Filesystem track in plain
/// folder view*): settling Find in Library in Folders view loads the ancestor
/// chain and reveals the track row in the tree.
#[test]
fn find_in_library_in_folders_view_reveals_nested_track() {
    use crate::gui_core::gui_library::filesystem_folders::track_row_key;

    let mut core = crate::gui_core::GuiCore::new(app_with_filesystem_folders(&[(FOLDER_A, true)]));
    let sub = format!("{FOLDER_A}/Ambient");
    let track_id = format!("{sub}/track1.flac");
    core.app_mut().seed_filesystem_folder_listing_for_test(
        FOLDER_A,
        &[(&sub, "Ambient")],
        Vec::new(),
    );
    core.app_mut().seed_filesystem_folder_listing_for_test(
        &sub,
        &[],
        vec![mbv_music_model::MusicTrack {
            id: track_id.clone(),
            title: "track1".to_owned(),
            album_id: sub.clone(),
            disc: 0,
            number: 1,
            duration_secs: 120,
            artist: String::new(),
        }],
    );
    core.app_mut()
        .seed_active_tab_for_test(TabSelection::library(ServiceKind::Filesystem, 0));
    core.app_mut().seed_pending_library_find_for_test(
        mbv_client_core::state::events::LibraryFindTarget::Music {
            service: mbv_music_model::MusicService::Filesystem,
            lib_idx: 0,
            group_id: None,
            artist_id: None,
            artist_name: None,
            album_id: Some(sub.clone()),
            track_id: Some(track_id.clone()),
        },
    );

    core.adopt_pending_library_find();
    core.settle_pending_find(GuiDestinationKind::Music {
        dest: MusicDestination::filesystem(0),
    });
    let section = core.gui_library_section().expect("section renders");
    assert_eq!(
        section.list.reveal.as_ref().map(|reveal| &reveal.key),
        Some(&track_row_key(0, &sub, &track_id))
    );
}

/// A client over `http`, as the committed Subsonic setup carries one.
fn subsonic_client(http: &MockHttp) -> mbv_subsonic::SubsonicClient {
    mbv_subsonic::SubsonicClient::new(
        "http://127.0.0.1:1",
        "reader",
        &mbv_subsonic::SubsonicAuth::Password("secret".into()),
    )
    .expect("the client builds")
    .with_test_agent(http.agent())
}
