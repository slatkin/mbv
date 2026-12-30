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
#[case::aggregated(true, &[(0, "Filesystem", &[0, 1][..])][..])]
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
