//! The shown owner's mute reconcile. Its contract: the Client's `mute_on` wins
//! over the owner's own report, once per run generation — the post-play
//! `SetMute` is lost when a queue replacement cold-starts the owner, and the
//! user-reported symptom was a GUI showing muted with audible playback.

use crate::app::PendingQueueAction;
use crate::app::QueueLink;
use crate::app::tests::{live_owner_channel, make_app_stub, make_items};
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

/// Invariant 42, commit `9edcedb6d`: a replacement that cold-starts the owner
/// drops the post-play push, so the fresh run's own first report is what
/// carries the GUI's mute — once per run, and never at a silent owner.
#[test]
fn a_cold_start_play_pushes_the_mute_again_on_the_new_runs_first_report() {
    let mut app = make_app_stub();
    let owner_commands = live_owner_channel(&mut app);
    app.mute_on = true;

    app.execute_pending_queue_action(PendingQueueAction::PlayItems {
        items: make_items(2),
        start_idx: 0,
        source: mbv_queue::QueueSource::Unknown,
    });
    let sent: Vec<mbv_ctrl::CtrlCmd> = owner_commands.try_iter().collect();
    assert!(
        matches!(
            sent.last(),
            Some(mbv_ctrl::CtrlCmd::PlayerCmd(
                mbv_ctrl::WireCommand::SetMute(true)
            ))
        ),
        "the play pushes the GUI's mute at the owner it starts"
    );

    let silent = PlayerStatus {
        active: false,
        ..reported(false, 4)
    };
    assert!(
        !app.reconcile_owner_mute(QueueLink::Local, &silent),
        "an owner that reports no playback asks for no mute"
    );
    assert!(
        owner_commands.try_recv().is_err(),
        "and takes no command for it"
    );
    assert!(
        app.reconcile_owner_mute(QueueLink::Local, &reported(false, 4)),
        "the cold-started run reports unmuted while the GUI shows muted"
    );
    assert!(
        matches!(
            owner_commands.try_recv(),
            Ok(mbv_ctrl::CtrlCmd::PlayerCmd(
                mbv_ctrl::WireCommand::SetMute(true)
            ))
        ),
        "exactly one push reaches the owner"
    );
    assert!(
        !app.reconcile_owner_mute(QueueLink::Local, &reported(false, 4)),
        "a second report of the same run sends nothing"
    );
    assert!(
        owner_commands.try_recv().is_err(),
        "the run's mute is pushed once, never per snapshot"
    );
}
