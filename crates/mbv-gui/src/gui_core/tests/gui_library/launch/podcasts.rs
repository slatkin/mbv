//! A Podcasts library's launch entry (change `podcasts-grouped-tree-view` design
//! D5; change `library-summary-panel` design D6; change
//! `unify-tree-group-state-and-podcast-keys` design D3): the tree's one open
//! show band saves under the launch file's `Podcasts` collection target and the
//! summary panel's rolling window in `incoming_windows`, a saved show waits for
//! the show catalog, and a restore reads only the keys the current build writes.
//! An entry an earlier build wrote restores nothing: its raw show id opens no
//! band, and its raw or doubled-show episode pick picks no episode. The fixtures
//! hold no Audiobookshelf client, so a restore's lazy load starts no request:
//! that load is the data path's contract, and the restore runs the tree's own
//! open.

use super::*;
use crate::gui_core::gui_library::podcasts::podcast_window;
use crate::gui_core::gui_library::tree_group::saved_key;
use crate::gui_core::gui_library::{PodcastGroupKey, PodcastRowKey, PodcastTree};
use mbv_ui_model::feed::IncomingWindow;
use rstest::rstest;

/// The stub's podcast library id, the second Audiobookshelf library.
const PODCASTS: &str = "lib-abs-podcasts";

/// The saved identity of the stub's podcast library.
fn podcasts_identity() -> mbv_config::TabIdentity {
    mbv_config::TabIdentity::ServiceLibrary {
        kind: ServiceKind::Audiobookshelf,
        library_id: PODCASTS.to_string(),
    }
}

/// A stub `App` whose podcast library holds a landed show catalog.
fn podcasts_launch_app() -> App {
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    app.seed_gui_podcast_shows_for_test(1, &[("show-a", "Show A"), ("show-b", "Show B")]);
    app
}

/// The open show band the GUI holds for the stub's podcast library.
fn open_podcast_group() -> Option<String> {
    stub_gui_state(|gui| {
        gui.podcast_open_groups
            .open(1)
            .map(|band| band.show_id().to_owned())
    })
}

/// The `Recent` window the GUI holds for the stub's podcast library.
fn held_podcast_window(app: &mut App) -> IncomingWindow {
    with_stub_gui(app, |core| podcast_window(&core.app, &core.gui, 1))
}

/// A saved location whose podcast destination holds `keys` as its open band and
/// `days` as its `Recent` window.
fn podcasts_location(
    keys: &[&str],
    days: mbv_config::GuiLaunchIncomingDays,
) -> mbv_config::GuiLaunchState {
    let destination = podcasts_identity();
    mbv_config::GuiLaunchState {
        version: mbv_config::GUI_LAUNCH_STATE_VERSION,
        destination: destination.clone(),
        collections: vec![mbv_config::GuiDestinationCollections {
            destination: destination.clone(),
            target: mbv_config::GuiLaunchCollectionTarget::Podcasts,
            group_ids: keys.iter().map(ToString::to_string).collect(),
            order: None,
            picks: Vec::new(),
        }],
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        incoming_windows: vec![mbv_config::GuiLaunchIncomingWindow { destination, days }],
        summary_prefs: Vec::new(),
        view_modes: Vec::new(),
        rail_pins: Vec::new(),
    }
}

/// Restore `state` over `app`: the two launch phases a start runs, as a client
/// runs them.
fn restore_location(app: &mut App, state: &mbv_config::GuiLaunchState) -> bool {
    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(app, state),
        GuiLaunchOpen::Opened(_)
    ));
    crate::gui_core::test_support::restore_launch_collections(
        app,
        state,
        &mbv_config::TabIdentity::Home,
    )
}

/// Contract (design D5): the show band the tree has open survives a save and a
/// restart under the launch file's `Podcasts` target.
#[test]
fn a_saved_podcast_open_group_restores() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut source = podcasts_launch_app();
    source.seed_active_tab_for_test(TabSelection::library(ServiceKind::Audiobookshelf, 1));
    stub_gui_state(|gui| {
        gui.podcast_open_groups
            .set(1, Some(PodcastGroupKey::new("show-b".to_owned())));
    });

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut source, |core| core.gui_launch_state());
    let entry = saved.collections.first().expect("the open band saves");
    assert_eq!(entry.destination, podcasts_identity());
    assert_eq!(
        entry.target,
        mbv_config::GuiLaunchCollectionTarget::Podcasts
    );
    assert_eq!(
        entry.group_ids,
        [saved_key::<PodcastTree>(&PodcastGroupKey::new(
            "show-b".to_owned()
        ))]
    );

    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");

    // The Client state belongs to one Client, so the fresh start begins with a
    // fresh one: the group must come from the file.
    stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    let mut restored = podcasts_launch_app();
    assert!(restore_location(&mut restored, &loaded));

    assert_eq!(
        open_podcast_group(),
        Some("show-b".to_owned()),
        "the saved band reopens through the tree's own open"
    );
}

/// Contract (design D5): the `Recent` window survives a save and a restart in
/// `incoming_windows`, the table a feed-view library's window shares.
#[test]
fn a_saved_podcast_incoming_window_restores() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut source = podcasts_launch_app();
    stub_gui_state(|gui| {
        gui.incoming_windows
            .push((podcasts_identity(), IncomingWindow::Days14));
    });

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut source, |core| core.gui_launch_state());
    assert_eq!(
        saved.incoming_windows,
        vec![mbv_config::GuiLaunchIncomingWindow {
            destination: podcasts_identity(),
            days: mbv_config::GuiLaunchIncomingDays::Days14,
        }],
        "the window saves under the destination's stable identity"
    );

    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");

    stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    let mut restored = podcasts_launch_app();
    assert!(restore_location(&mut restored, &loaded));

    assert_eq!(
        held_podcast_window(&mut restored),
        IncomingWindow::Days14,
        "the saved window installs on the destination it names"
    );
}

/// Contract (design D5, D6; change `unify-tree-group-state-and-podcast-keys`
/// design D3): a restore opens the band only the saved key this build writes
/// names, and every other shape opens none — an older build's raw show id, the
/// retired library-wide `incoming` band the summary panel's `Recent` tab paints
/// now, a several-show set, and no key at all, which is how the tree opens. A
/// stale set therefore never opens a show the user did not pick.
#[rstest]
#[case::the_saved_show_key(&["show:show-b"], Some("show-b"))]
#[case::an_earlier_builds_raw_show_id(&["show-b"], None)]
#[case::the_retired_incoming_band(&["incoming"], None)]
#[case::several_shows(&["show:show-a", "show:show-b"], None)]
#[case::no_key(&[], None)]
fn a_restore_opens_the_band_the_saved_key_names(
    #[case] keys: &[&str],
    #[case] expected: Option<&str>,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcasts_launch_app();

    assert!(restore_location(
        &mut app,
        &podcasts_location(keys, mbv_config::GuiLaunchIncomingDays::Days7)
    ));

    assert_eq!(
        open_podcast_group(),
        expected.map(ToOwned::to_owned),
        "the saved key opens its own band and no other shape opens one"
    );
}

/// Contract (design D5, Risks): a saved show id waits while the show catalog can
/// still land, and opens its band once the catalog lists the show.
#[test]
fn a_saved_show_waits_for_the_show_catalog() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    let saved = saved_key::<PodcastTree>(&PodcastGroupKey::new("show-b".to_owned()));
    let state = podcasts_location(&[saved.as_str()], mbv_config::GuiLaunchIncomingDays::Days7);

    assert!(
        !restore_location(&mut app, &state),
        "the entry retries while the show catalog has not landed"
    );
    assert_eq!(open_podcast_group(), None, "a waiting entry opens no band");

    app.seed_gui_podcast_shows_for_test(1, &[("show-b", "Show B")]);
    assert!(
        restore_location(&mut app, &state),
        "the landed catalog settles the saved show"
    );
    assert_eq!(
        open_podcast_group(),
        Some("show-b".to_owned()),
        "the saved show opens once the catalog lists it"
    );
}

/// The episode pick a launch file holds for the stub's podcast library.
fn podcast_pick(item_key: String) -> mbv_config::GuiLaunchListPick {
    mbv_config::GuiLaunchListPick {
        destination: podcasts_identity(),
        scope: mbv_config::GuiLaunchPickScope::Primary,
        item_key,
    }
}

/// The row the stub `App`'s GUI holds picked for its podcast library.
fn picked_podcast_row() -> Option<String> {
    stub_gui_state(|gui| {
        gui.podcast_libs
            .get(&1)
            .and_then(|selection| selection.picked_row.saved())
            .cloned()
    })
}

/// The episode both dropped-form picks name.
fn episode() -> GuiPodcastEpisodeId {
    GuiPodcastEpisodeId::new("show-a".into(), "ep-1".into())
}

/// The pick key an earlier build wrote for `episode` under `show`: the episode
/// row's branch prefix, then the show id a second time, then the episode's
/// encoding. This build writes no such key, so a saved pick holding one is a
/// dropped form.
fn an_earlier_builds_key(show: &str, episode: &GuiPodcastEpisodeId) -> String {
    format!("podcast-show:{show}:{}", episode.encode())
}

/// Contract (change `unify-tree-group-state-and-podcast-keys` design D3): a
/// Podcasts library restores only the episode pick the current build writes, its
/// branch-scoped row key, so that pick restores and neither form an earlier
/// build wrote does — the bare encoded identity and the key that doubled the
/// show id before it. A dropped pick leaves the library as one with no saved
/// pick, so the Hero shows no episode.
#[rstest]
#[case::the_current_row_key(PodcastRowKey::Show(episode()).to_string(), true)]
#[case::an_earlier_builds_raw_identity(episode().encode(), false)]
#[case::an_earlier_builds_doubled_show_key(an_earlier_builds_key("show-a", &episode()), false)]
fn a_restore_installs_the_episode_pick_only_in_the_current_form(
    #[case] item_key: String,
    #[case] restored: bool,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcasts_launch_app();
    let mut state = podcasts_location(&[], mbv_config::GuiLaunchIncomingDays::Days7);
    state.picks = vec![podcast_pick(item_key.clone())];

    assert!(restore_location(&mut app, &state));

    assert_eq!(
        picked_podcast_row(),
        restored.then_some(item_key),
        "only the row key this build writes restores as the pick"
    );
}
