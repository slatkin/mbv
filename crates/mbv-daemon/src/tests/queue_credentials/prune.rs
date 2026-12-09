//! The credential a queue mutation drops (change `mbvd-queue-credentials`,
//! design D3): a kind whose last slot leaves the queue loses its credential and
//! its runtime, and every other kind keeps both.

use super::*;

/// A packaged loop whose queue and credential set hold one Audiobookshelf and
/// one Subsonic item, with both runtimes installed.
fn audiobookshelf_and_subsonic_loop() -> (TestLoop, u64, mpsc::Receiver<CtrlOutbound>) {
    let (mut t, client_id, client_rx) = packaged_loop(Vec::new(), 0);
    let _reply = send_edit(
        &mut t,
        client_id,
        replace_cmd(
            vec![abs_qi("li_1", "ep_1"), subsonic_qi("track")],
            vec![
                abs_credential("https://abs.test", "held-key"),
                subsonic_credential("https://music.test", "alice", "held-token"),
            ],
        ),
    );
    (t, client_id, client_rx)
}

/// Contract: spec `packaged-queue-credentials` — *A credential is dropped with
/// the last slot of its kind* (scenario *Last Subsonic slot is removed*).
#[test]
fn removing_the_last_subsonic_slot_drops_the_subsonic_credential_and_runtime() {
    let (mut t, client_id, _client_rx) = packaged_loop(Vec::new(), 0);
    let _reply = send_edit(
        &mut t,
        client_id,
        replace_cmd(
            vec![subsonic_qi("track"), video_feed_qi("guid-1")],
            vec![subsonic_credential(
                "https://music.test",
                "alice",
                "held-token",
            )],
        ),
    );
    let subsonic_slot = mbv_ctrl::slot_id_to_u64(t.event_loop.owner.core.queue.slots()[0].slot_id);

    let _reply = send_edit(
        &mut t,
        client_id,
        CtrlCmd::UnifiedQueueRemoveSlot {
            slot_id: subsonic_slot,
            op: None,
            queue: None,
        },
    );

    assert!(
        !t.event_loop
            .owner
            .queue_credentials
            .holds(mbv_queue::ServiceKind::Subsonic),
        "the Subsonic credential goes with its last slot"
    );
    assert!(
        t.event_loop.subsonic_runtime.is_none(),
        "the Subsonic runtime goes with its last slot"
    );
    assert_eq!(
        t.event_loop.owner.core.queue.len(),
        1,
        "the Feed slot the queue still holds stays"
    );
}

/// Contract: spec `packaged-queue-credentials` — *A credential is dropped with
/// the last slot of its kind*: a cleared queue holds no slot of any kind.
#[test]
fn clearing_a_mixed_queue_drops_every_credential() {
    let (mut t, client_id, _client_rx) = packaged_loop(Vec::new(), 0);
    let _reply = send_edit(
        &mut t,
        client_id,
        replace_cmd(
            vec![abs_qi("li_1", "ep_1"), subsonic_qi("track")],
            vec![
                abs_credential("https://abs.test", "held-key"),
                subsonic_credential("https://music.test", "alice", "held-token"),
            ],
        ),
    );

    let _reply = send_edit(
        &mut t,
        client_id,
        CtrlCmd::UnifiedQueueClearOp {
            queue: None,
            op: mbv_ctrl::QueueOpId(1),
        },
    );

    assert!(
        !t.event_loop
            .owner
            .queue_credentials
            .holds(mbv_queue::ServiceKind::Audiobookshelf)
            && !t
                .event_loop
                .owner
                .queue_credentials
                .holds(mbv_queue::ServiceKind::Subsonic),
        "a cleared queue holds no credential"
    );
    assert!(
        t.event_loop.audiobookshelf_runtime.is_none() && t.event_loop.subsonic_runtime.is_none(),
        "a cleared queue leaves no Service runtime"
    );
}

/// Contract: spec `packaged-queue-credentials` — *A credential is dropped with
/// the last slot of its kind*: consumption removes the slot, so the credential
/// and its runtime go too.
#[test]
fn consuming_the_last_subsonic_slot_drops_the_subsonic_credential_and_runtime() {
    let (mut t, _client_id, _client_rx) = audiobookshelf_and_subsonic_loop();
    t.settings.lock().unwrap().consume.audio = true;
    let slot = t.event_loop.owner.core.queue.slots()[1].slot_id;
    let run_identity = t
        .event_loop
        .player
        .status
        .lock()
        .unwrap()
        .sequence_generation;

    t.event_loop
        .handle_event(DaemonEvent::Player(PlayerEvent::TrackCompleted {
            slot_id: slot,
            run_identity,
            position_ticks: 0,
            played: true,
            consume: true,
        }));

    assert!(
        !t.event_loop
            .owner
            .queue_credentials
            .holds(mbv_queue::ServiceKind::Subsonic),
        "the Subsonic credential goes with its consumed slot"
    );
    assert!(
        t.event_loop.subsonic_runtime.is_none(),
        "the Subsonic runtime goes with its last slot"
    );
    assert!(
        t.event_loop
            .owner
            .queue_credentials
            .holds(mbv_queue::ServiceKind::Audiobookshelf)
            && t.event_loop.audiobookshelf_runtime.is_some(),
        "another kind keeps its credential and runtime"
    );
}
