use super::{make_app_stub, make_item};
use crate::app::ContextAction;
use crate::app::dispatch::library::stores::{ClientLibraryEffect, ClientLibraryStores};
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::state::link_events::LinkEvents;
use crate::app::state::service_runtime::EmbyRuntime;
use mbv_emby::EmbyClient;
use mbv_net::mock_http::MockHttp;
use std::sync::{Arc, Mutex};

/// The recorded played effects of the mock stores a played-mark test passes:
/// what the write landing raised, in raise order.
#[derive(Default)]
struct RecordedPlayedEffects(Vec<(String, bool)>);

impl ClientLibraryStores for RecordedPlayedEffects {
    fn wants_feed_target(
        &self,
        _app: &crate::app::App,
        _lib_idx: usize,
        _target: &crate::app::FeedHomeVideoSelection,
    ) -> bool {
        false
    }

    fn apply(&mut self, _app: &mut crate::app::App, effect: ClientLibraryEffect) {
        if let ClientLibraryEffect::PlayedChanged { item_id, played } = effect {
            self.0.push((item_id, played));
        }
    }
}

/// The mock-Emby app plus its owner command receiver: an answered local
/// owner must hold the channel open, because the played-state propagation
/// every accepted mark sends otherwise fails and its warning toast pollutes
/// the severity assertions.
fn app_with_mock_emby(
    http: &MockHttp,
) -> (
    crate::app::App,
    std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>,
) {
    let mut app = make_app_stub();
    app.config.lock().unwrap().server_url = "http://127.0.0.1:1".into();
    let mut client =
        EmbyClient::new(app.config.lock().unwrap().clone()).with_test_agent(http.agent());
    client.user_id = "user".into();
    app.emby_runtime = EmbyRuntime::ready(Arc::new(Mutex::new(client)));
    let (remote, player_rx, cmd_rx) =
        mbv_remote_player::RemotePlayer::stub_answered_queue_ops_with_command_rx(Vec::new(), 0);
    app.player = mbv_player::PlayerProxy::from_remote(remote, false);
    app.player_rx = LinkEvents::new(player_rx);
    (app, cmd_rx)
}

#[test]
fn context_played_mark_uses_the_requested_remote_mutation() {
    let http = MockHttp::new();
    http.respond(200, "");
    let (mut app, _cmd_rx) = app_with_mock_emby(&http);
    app.tab = mbv_ui_model::tab_selection::TabSelection::Feeds;

    app.execute_context_action(Some(ContextAction::MarkPlayed("movie".into())), None);

    assert!(http.requests()[0].contains("POST /Users/user/PlayedItems/movie"));
    assert_ne!(app.newest_toast_severity(), ToastSeverity::Error);
}

/// An accepted Emby mark propagates the new played pair into the Player
/// owner's queue through `UnifiedQueueApplyProgress` (the same propagation
/// the Audiobookshelf accepted-mark apply uses), so a queued occurrence's row
/// repaints from the owner's broadcast. The server clears the resume position
/// on either mark, so the pair is `(0, played)`.
#[test]
fn context_played_mark_propagates_the_new_state_to_the_owner_queue() {
    let http = MockHttp::new();
    http.respond(200, "");
    let (mut app, cmd_rx) = app_with_mock_emby(&http);
    app.tab = mbv_ui_model::tab_selection::TabSelection::Feeds;

    app.execute_context_action(Some(ContextAction::MarkPlayed("movie".into())), None);

    assert!(
        matches!(cmd_rx.try_recv(), Ok(mbv_ctrl::CtrlCmd::UnifiedQueueApplyProgress { updates, .. })
        if updates == vec![mbv_ctrl::ProgressUpdate {
            content_id: mbv_queue::QueueItemContentId::Emby("movie".into()),
            position_ticks: 0,
            finished: true,
        }]),
        "the mark must reach the owner queue as one apply-progress update"
    );
}

/// An accepted Emby mark flips the App-held browse copy in place and raises
/// [`ClientLibraryEffect::PlayedChanged`] through the Client's own stores
/// (the favourites design D4 model), so a row the mark just changed repaints
/// without waiting for the refetch the mark also starts. The server clears
/// the resume position on either mark, so the held pair is `(played, 0)` —
/// a row's derivation shows `Played`, never a stale `Active` resume state.
#[test]
fn context_played_mark_flips_the_held_copy_and_raises_the_store_effect() {
    let http = MockHttp::new();
    http.respond(200, "");
    let (mut app, _cmd_rx) = app_with_mock_emby(&http);
    crate::push_movies_library_for_test(&mut app);
    app.libs[0].nav_stack[0].items[0].id = "movie".into();
    app.libs[0].nav_stack[0].items[0].playback_position_ticks =
        30 * mbv_emby_model::TICKS_PER_SECOND;
    let mut stores = RecordedPlayedEffects::default();
    app.tab = mbv_ui_model::tab_selection::TabSelection::Feeds;

    app.execute_context_action_with_stores(
        Some(ContextAction::MarkPlayed("movie".into())),
        None,
        Some(&mut stores),
    );

    let held = &app.libs[0].nav_stack[0].items[0];
    assert!(held.played, "the held copy takes the mark");
    assert_eq!(
        held.playback_position_ticks, 0,
        "the server cleared the resume position"
    );
    assert_eq!(stores.0, vec![("movie".to_string(), true)]);
}

#[test]
fn watched_toggle_unmarks_a_played_item_through_emby() {
    let http = MockHttp::new();
    http.respond(200, "");
    let (mut app, _cmd_rx) = app_with_mock_emby(&http);
    let mut movie = make_item("movie", "Movie");
    movie.id = "movie".into();
    movie.played = true;
    let severity = app.newest_toast_severity();

    app.toggle_watched_item(0, &movie);

    assert!(
        http.requests()[0].contains("DELETE /Users/user/PlayedItems/movie"),
        "request: {:?}",
        http.requests()
    );
    assert_eq!(app.newest_toast_severity(), severity);
}

/// The Queue multi-selection menu resolves each selected slot in the queue the
/// Queue panel shows (spec `media-list-multi-select`, "Played state is set in
/// bulk"; spec `gui-queue-chooser`, "Queue edits name their queue"). While a
/// resting Named queue is shown, the mark names that queue's rows: resolving
/// the current queue's view instead marked the playing queue's items at the
/// same slot numbers, so no selected row changed — the reported bug this
/// guards.
#[test]
fn queue_selection_mark_played_names_the_shown_queues_rows() {
    let (mut app, _cmd_rx) = crate::app::app_stub::app_with_adopted_named_queues();
    let mut shown_items = crate::app::app_stub::make_items(2);
    shown_items[0].id = "shown-a".into();
    shown_items[1].id = "shown-b".into();
    app.show_named_queue(crate::app::app_stub::resting());
    app.adopt_named_queue_snapshot(
        crate::app::app_stub::resting(),
        &crate::app::app_stub::resting_snapshot(&shown_items),
    );
    let slots: Vec<_> = app
        .displayed_queue()
        .slots()
        .iter()
        .map(|slot| slot.slot_id)
        .collect();

    let entry = app
        .build_queue_selection_menu(&slots)
        .expect("the selection menu lists an entry")
        .entries
        .into_iter()
        .find(|entry| matches!(entry.action, Some(ContextAction::MarkPlayedSelection(_))))
        .expect("the mark played entry lists");
    let Some(ContextAction::MarkPlayedSelection(ids)) = entry.action else {
        panic!("the mark played entry carries its ids");
    };

    assert_eq!(ids, vec!["shown-a".to_string(), "shown-b".to_string()]);
}
