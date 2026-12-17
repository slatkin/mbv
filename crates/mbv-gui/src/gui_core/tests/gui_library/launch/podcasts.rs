//! A Podcasts library's launch entry (change `podcasts-grouped-tree-view` design
//! D5; change `library-summary-panel` design D6): the tree's one open show band
//! saves under the launch file's `Podcasts` collection target and the summary
//! panel's rolling window in `incoming_windows`, an entry an older build wrote
//! migrates to the show it checked, the retired `incoming` band opens nothing, a
//! saved show waits for the show catalog, and a legacy raw episode pick
//! normalizes to the branch-scoped row it names. The fixtures hold no
//! Audiobookshelf client, so a restore's lazy load starts no request: that load
//! is the data path's contract, and the restore runs the tree's own open.

use super::*;
use crate::gui_core::gui_library::podcasts::podcast_window;
use mbv_ui_model::feed::IncomingWindow;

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
    stub_gui_state(|gui| gui.podcast_open_groups.get(&1).cloned().flatten())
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
        movies_view_modes: Vec::new(),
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
        gui.podcast_open_groups.insert(1, Some("show-b".to_owned()));
    });

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut source, |core| core.gui_launch_state());
    let entry = saved.collections.first().expect("the open band saves");
    assert_eq!(entry.destination, podcasts_identity());
    assert_eq!(
        entry.target,
        mbv_config::GuiLaunchCollectionTarget::Podcasts
    );
    assert_eq!(entry.group_ids, ["show:show-b".to_string()].as_slice());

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

/// Contract (design D5): the single raw show id an older build saved — the
/// collection dropdown's one checked show — restores as that show open.
#[test]
fn a_legacy_checked_show_restores_as_that_show_open() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcasts_launch_app();

    assert!(restore_location(
        &mut app,
        &podcasts_location(&["show-b"], mbv_config::GuiLaunchIncomingDays::Days7)
    ));

    assert_eq!(
        open_podcast_group(),
        Some("show-b".to_owned()),
        "the legacy checked show opens as its own band"
    );
}

/// Contract (design D6): the retired `incoming` key names the library-wide band
/// the summary panel paints now, so it opens no band and the tree restores
/// all-closed — the panel paints that stream above the tree whatever the entry
/// says.
#[test]
fn a_saved_incoming_band_restores_all_closed() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcasts_launch_app();

    assert!(restore_location(
        &mut app,
        &podcasts_location(&["incoming"], mbv_config::GuiLaunchIncomingDays::Days7)
    ));

    assert_eq!(
        open_podcast_group(),
        None,
        "the retired library-wide band opens no band"
    );
}

/// Contract (design D5): the old `All` and an old several-show check restore
/// every band closed, so a stale multi-show set never opens a show the user did
/// not pick.
#[test]
fn an_old_all_or_multi_show_set_restores_all_closed() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut all = podcasts_launch_app();

    assert!(restore_location(
        &mut all,
        &podcasts_location(&[], mbv_config::GuiLaunchIncomingDays::Days7)
    ));
    assert_eq!(open_podcast_group(), None, "the old All opens no band");

    stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    let mut several = podcasts_launch_app();
    assert!(restore_location(
        &mut several,
        &podcasts_location(
            &["show-a", "show-b"],
            mbv_config::GuiLaunchIncomingDays::Days7
        )
    ));
    assert_eq!(
        open_podcast_group(),
        None,
        "several checked shows open no band"
    );
}

/// Contract (design D5, Risks): a saved show id waits while the show catalog can
/// still land, and opens its band once the catalog lists the show.
#[test]
fn a_saved_show_waits_for_the_show_catalog() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    let state = podcasts_location(&["show:show-b"], mbv_config::GuiLaunchIncomingDays::Days7);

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

/// Contract (design D5): a legacy raw episode pick normalizes to the
/// branch-scoped row under its show's band, so a pick from before the tree keeps
/// resolving.
#[test]
fn a_legacy_raw_episode_pick_normalizes_to_its_show_row() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let encoded =
        crate::gui_core::GuiPodcastEpisodeId::new("show-a".into(), "ep-1".into()).encode();
    let mut app = podcasts_launch_app();
    let mut state = podcasts_location(&[], mbv_config::GuiLaunchIncomingDays::Days7);
    state.picks = vec![mbv_config::GuiLaunchListPick {
        destination: podcasts_identity(),
        scope: mbv_config::GuiLaunchPickScope::Primary,
        item_key: encoded.clone(),
    }];

    assert!(restore_location(&mut app, &state));

    assert_eq!(
        stub_gui_state(|gui| gui
            .podcast_libs
            .get(&1)
            .and_then(|selection| selection.picked_row.saved())
            .cloned()),
        Some(format!("podcast-show:show-a:{encoded}")),
        "the legacy raw pick installs as its show's row key"
    );
}
