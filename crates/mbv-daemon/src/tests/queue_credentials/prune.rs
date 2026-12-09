//! The credential a queue mutation drops (change `mbvd-queue-credentials`,
//! design D3): a kind whose last slot leaves the queue loses its credential and
//! its runtime, and every other kind keeps both.

use super::*;

/// A packaged loop whose queue and credential set hold one Emby and one
/// Subsonic item, with both runtimes installed.
fn emby_and_subsonic_loop() -> (TestLoop, u64, mpsc::Receiver<CtrlOutbound>) {
    let (mut t, client_id, client_rx) = packaged_loop(Vec::new(), 0);
    let _reply = send_edit(
        &mut t,
        client_id,
        replace_cmd(
            vec![emby_qi("movie", "Video", "Movie"), subsonic_qi("track")],
            vec![
                emby_credential("https://emby.test", "u1", "held-token"),
                subsonic_credential("https://music.test", "alice", "held-token"),
            ],
        ),
    );
    (t, client_id, client_rx)
}

/// Contract: spec `packaged-queue-credentials` — *A credential is dropped with
/// the last slot of its kind* (scenario *Last Emby slot is removed*).
#[test]
fn removing_the_last_emby_slot_drops_the_emby_credential_and_runtime() {
    let (mut t, client_id, _client_rx) = emby_and_subsonic_loop();
    let emby_slot = mbv_ctrl::slot_id_to_u64(t.event_loop.owner.core.queue.slots()[0].slot_id);

    let _reply = send_edit(
        &mut t,
        client_id,
        CtrlCmd::UnifiedQueueRemoveSlot {
            slot_id: emby_slot,
            op: None,
            queue: None,
        },
    );

    assert!(
        !t.event_loop
            .owner
            .queue_credentials
            .holds(mbv_queue::ServiceKind::Emby),
        "the Emby credential goes with its last slot"
    );
    assert!(
        t.event_loop.emby_runtime.is_none() && t.event_loop.client.lock().unwrap().token.is_empty(),
        "the owner is no longer an Emby device"
    );
    assert!(
        t.event_loop
            .owner
            .queue_credentials
            .holds(mbv_queue::ServiceKind::Subsonic),
        "another kind keeps its credential"
    );
    assert!(
        t.event_loop.subsonic_runtime.is_some(),
        "another kind keeps its runtime"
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
            vec![
                emby_qi("movie", "Video", "Movie"),
                abs_qi("li_1", "ep_1"),
                subsonic_qi("track"),
            ],
            vec![
                emby_credential("https://emby.test", "u1", "held-token"),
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
            .holds(mbv_queue::ServiceKind::Emby)
            && !t
                .event_loop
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
        t.event_loop.emby_runtime.is_none()
            && t.event_loop.audiobookshelf_runtime.is_none()
            && t.event_loop.subsonic_runtime.is_none(),
        "a cleared queue leaves no Service runtime"
    );
}

/// Contract: spec `packaged-queue-credentials` — *A credential is dropped with
/// the last slot of its kind*: consumption removes the slot, so the credential
/// and its runtime go too.
#[test]
fn consuming_the_last_subsonic_slot_drops_the_subsonic_credential_and_runtime() {
    let (mut t, _client_id, _client_rx) = emby_and_subsonic_loop();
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
            .holds(mbv_queue::ServiceKind::Emby)
            && t.event_loop.emby_runtime.is_some(),
        "another kind keeps its credential and runtime"
    );
}
