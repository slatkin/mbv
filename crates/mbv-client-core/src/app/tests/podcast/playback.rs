use super::*;
use crate::app::state::link_events::LinkEvents;
use mbv_audiobookshelf::socket::AudiobookshelfProgress;
use mbv_audiobookshelf::socket::SocketEvent;
use mbv_emby_model::TICKS_PER_SECOND;
use mbv_queue::QueueItem;
use rstest::{fixture, rstest};

// Task 3.1(a)(b)(c): daemon route via PlayerEvent::AudiobookshelfProgress
// updates queue slots, browse progress map, and Unplayed filter.
// Task 3.4: Socket-merge tests — matching inactive/browsed, skipped
// active slot, unmatched episode, superseded generation.
//
// These test `handle_audiobookshelf_socket_event` with `SocketEvent::ProgressUpdated`
// directly, bypassing the network-connected socket thread.

/// Set up the app with a known socket generation and a matching
/// browse progress entry so the merge will recognise the episode.
#[fixture]
fn make_socket_merge_ready_app() -> (App, std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>) {
    let mut app = super::podcast::audiobookshelf_app();
    let (remote, player_rx, cmd_rx) =
        mbv_remote_player::RemotePlayer::stub_answered_queue_ops_with_command_rx(Vec::new(), 0);
    app.player = mbv_player::PlayerProxy::from_remote(remote, false);
    app.player_rx = LinkEvents::new(player_rx);
    app.audiobookshelf_socket_generation = Some(app.audiobookshelf_runtime.generation());
    app.audiobookshelf_browse[0].set_episode_progress(
        "show-a".into(),
        "episode-a".into(),
        mbv_audiobookshelf::AudiobookshelfProgress {
            library_item_id: "show-a".into(),
            episode_id: "episode-a".into(),
            current_time_seconds: 0.0,
            is_finished: false,
        },
    );
    (app, cmd_rx)
}

#[rstest]
fn clients_hold_no_editable_queue_socket_progress_relays_and_updates_browse_state(
    make_socket_merge_ready_app: (App, std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>),
) {
    let (mut app, cmd_rx) = make_socket_merge_ready_app;
    // The adopted owner snapshot keeps episode-a inactive; this test owns
    // the socket merge, not the enqueue (row 5.3 made the enqueue an owner
    // op whose result only reaches the view through the owner's answer).
    let episode_a = QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Episode(
        mbv_queue::AudiobookshelfQueueItem {
            library_item_id: "show-a".into(),
            episode_id: "episode-a".into(),
            title: "Episode A".into(),
            show_title: None,
            author: None,
            description: None,
            duration_ticks: None,
            position_ticks: 0,
            played: false,
            pub_date_secs: None,
            is_finished: false,
            cover_path: None,
        },
    ));
    let other = QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Episode(
        mbv_queue::AudiobookshelfQueueItem {
            library_item_id: "show-b".into(),
            episode_id: "ep-b".into(),
            title: "Other".into(),
            show_title: None,
            author: None,
            description: None,
            duration_ticks: None,
            position_ticks: 0,
            played: false,
            pub_date_secs: None,
            is_finished: false,
            cover_path: None,
        },
    ));
    app.local_view
        .adopt_queue_items_with_active(vec![episode_a, other], 0, 1);
    app.player.update_status(|status| {
        status.active = true;
        status.current_idx = 1;
    });
    assert_eq!(
        app.local_view.slots()[1]
            .item
            .as_audiobookshelf()
            .unwrap()
            .episode_id,
        "ep-b"
    );

    // Fire the socket progress event.
    app.handle_audiobookshelf_socket_event(SocketEvent::ProgressUpdated(AudiobookshelfProgress {
        library_item_id: "show-a".into(),
        episode_id: "episode-a".into(),
        current_time_seconds: 42.5,
        is_finished: true,
    }));

    let slot = app
        .local_view
        .slots()
        .iter()
        .find(|s| {
            s.item
                .as_audiobookshelf()
                .is_some_and(|e| e.episode_id == "episode-a")
        })
        .expect("episode-a slot");
    let episode = slot.item.as_audiobookshelf().unwrap();
    assert_eq!(episode.position_ticks, 0);
    assert!(!episode.is_finished);

    assert!(
        matches!(cmd_rx.try_recv(), Ok(mbv_ctrl::CtrlCmd::UnifiedQueueApplyProgress { updates, .. })
        if updates == vec![mbv_ctrl::ProgressUpdate {
            content_id: mbv_queue::QueueItemContentId::Audiobookshelf {
                library_item_id: "show-a".into(),
                episode_id: "episode-a".into(),
            },
            position_ticks: 85 * TICKS_PER_SECOND / 2,
            finished: true,
        }])
    );

    // Browse map updated directly while the queue awaits its owner's snapshot.
    let progress = app.audiobookshelf_browse[0]
        .episode_progress("show-a", "episode-a")
        .expect("the episode's progress is cached");
    assert!((progress.current_time_seconds - 42.5).abs() < f64::EPSILON);
    assert!(progress.is_finished);
}

// Task 3.1(d): a no-match daemon-route event leaves the queue unchanged but
// still writes the browse progress map for the episode.
