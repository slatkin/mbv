//! The shown owner's mute reconcile. Its contract: the Client's `mute_on` wins
//! over the owner's own report, once per run generation — the post-play
//! `SetMute` is lost when a queue replacement cold-starts the owner, and the
//! user-reported symptom was a GUI showing muted with audible playback.

use crate::app::QueueLink;
use crate::app::tests::make_app_stub;
use mbv_ctrl::player::PlayerStatus;

fn reported(muted: bool, generation: u64) -> PlayerStatus {
    PlayerStatus {
        active: true,
        muted,
        sequence_generation: generation,
        ..PlayerStatus::default()
    }
}

#[test]
fn a_lost_mute_push_is_repeated_once_per_run_generation() {
    let mut app = make_app_stub();
    app.mute_on = true;

    assert!(
        app.reconcile_owner_mute(QueueLink::Local, &reported(false, 7)),
        "the owner reports unmuted while the GUI shows muted"
    );
    assert!(
        !app.reconcile_owner_mute(QueueLink::Local, &reported(false, 7)),
        "one push per generation, never one per snapshot"
    );
    assert!(
        !app.reconcile_owner_mute(QueueLink::Local, &reported(true, 7)),
        "an agreeing report pushes nothing"
    );
    assert!(
        app.reconcile_owner_mute(QueueLink::Local, &reported(false, 8)),
        "the next run's first report is corrected again"
    );
}

#[test]
fn an_unmuted_gui_leaves_an_unmuted_owner_alone() {
    let mut app = make_app_stub();
    app.mute_on = false;

    assert!(!app.reconcile_owner_mute(QueueLink::Local, &reported(false, 9)));
    assert!(
        app.reconcile_owner_mute(QueueLink::Local, &reported(true, 9)),
        "the owner reports muted while the GUI shows unmuted"
    );
}
