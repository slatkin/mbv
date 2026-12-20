//! The user-play epoch moves on an accepted user play (design D7 of
//! `add-gui-pin-window`), and only on a play: the window that reads it shows
//! the Queue for a play and never for an Enqueue.

use std::sync::mpsc::Receiver;

use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::{
    App, install_test_emby, make_app_stub, make_local_daemon_app_stub_with_cmd_rx,
};
use mbv_emby_model::test_support::make_item;
use mbv_net::mock_http::MockHttp;
use mbv_ui_model::context_menu::ContextAction;
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::settings::PanelFocus;

/// The `BoxSet` row's folder id, and its listing as the mock transport returns
/// it: two playable movies, so the folder fetch resolves to a replacement.
const FOLDER_ID: &str = "fold-1";
const FOLDER_MOVIES: &str = r#"{"Items":[{"Id":"m-1","Name":"First","Type":"Movie","MediaType":"Video"},{"Id":"m-2","Name":"Second","Type":"Movie","MediaType":"Video"}],"TotalRecordCount":2}"#;

/// The `App` a row menu's folder action runs over: attached to a local daemon
/// Owner, whose Emby client answers from `http`, holding one `BoxSets` library
/// and no active library tab — the Home screen the row was painted on, which
/// is no library, so no tab names the row's library.
fn row_menu_app(http: &MockHttp) -> (App, Receiver<mbv_ctrl::CtrlCmd>) {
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
    let mut library = make_item("Box Sets", "CollectionFolder");
    library.id = "lib-boxsets".into();
    library.collection_type = "boxsets".into();
    app.push_library_for_test(LibraryTab::new(library));
    app.set_panel_focus(PanelFocus::Library);
    (app, cmd_rx)
}

/// Contract (spec `gui-pin-window`, "A play shows the Queue"): a row menu's
/// Shuffle starts playback, so the epoch the pinned window reads moves exactly
/// as the row's Play moves it — even when no library tab names the row's
/// library; the row menu's Enqueue appends and moves nothing.
#[test]
fn a_row_menus_shuffle_moves_the_user_play_epoch_and_its_enqueue_does_not() {
    let _guard = TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond_when(&format!("ParentId={FOLDER_ID}"), 200, FOLDER_MOVIES);
    let (mut app, cmd_rx) = row_menu_app(&http);

    let played = app.user_play_epoch();
    app.execute_context_action(Some(ContextAction::ShuffleFolder(FOLDER_ID.into())), None);
    assert_eq!(
        app.user_play_epoch(),
        played + 1,
        "the shuffle plays, so an accepted user play moves the epoch"
    );
    assert!(
        cmd_rx
            .try_iter()
            .any(|command| matches!(command, mbv_ctrl::CtrlCmd::UnifiedQueueReplace { .. })),
        "the shuffle replaced the Owner queue"
    );

    let enqueued = app.user_play_epoch();
    let mut folder = make_item("A Box Set", "BoxSet");
    folder.id = FOLDER_ID.into();
    folder.is_folder = true;
    app.execute_context_action(Some(ContextAction::EnqueueFolder(Box::new(folder))), None);
    assert_eq!(
        app.user_play_epoch(),
        enqueued,
        "an enqueue appends, so the epoch stays"
    );
}

#[test]
fn collapse_after_play_moves_the_user_play_epoch_when_unpinned() {
    let mut app = make_app_stub();
    let before = app.user_play_epoch();
    app.advance_user_play_epoch_for_test();
    assert_eq!(app.user_play_epoch(), before + 1);
}
