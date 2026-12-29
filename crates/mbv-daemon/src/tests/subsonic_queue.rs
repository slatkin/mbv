// The `subsonic-queue` transport gates (add-subsonic-service task 6.4, spec
// `ctrl-protocol` *Subsonic item transport is additively negotiated*): which
// peers receive a Subsonic slot, which peers may submit one, and the daemon
// Hello a Client reads the capability off. The owner-service reconciliation
// tests (task 7.1, spec *Subsonic owner-service reconciliation is
// capability-gated* and *Packaged owner-service reconciliation is local-only*)
// follow the transport ones.

use super::r#loop::{TestLoop, test_loop_with_queue};
use super::*;

/// One unified-queue projection of `queue` for a peer with `queue_transport`.
fn projection(
    queue: &PlaybackQueue,
    queue_transport: QueueTransport,
) -> mbv_ctrl::UnifiedQueueStateData {
    let status = PlayerStatus::default();
    let CtrlEvent::UnifiedQueueState(data) = unified_queue_state_for_peer(
        None,
        &status,
        queue,
        &QueueSource::Unknown,
        mbv_queue::QueueLineage::default(),
        None,
        None,
        None,
        None,
        queue_transport,
    ) else {
        panic!("expected UnifiedQueueState");
    };
    data
}

/// A queue of a Subsonic, an Emby, and a Feed slot, started at the Emby one.
fn mixed_queue() -> PlaybackQueue {
    PlaybackQueue::from_queue_items(
        vec![
            subsonic_qi("track-1"),
            emby_qi("movie1", "Video", "Movie"),
            video_feed_qi("feed-1"),
        ],
        Some(1),
        revision_mint(),
    )
}

/// Contract: spec *Subsonic item transport is additively negotiated*,
/// "Capable peers exchange a Subsonic slot" — a peer that advertised
/// `subsonic-queue` receives the Subsonic slot in queue state.
#[test]
fn a_subsonic_slot_reaches_a_peer_that_negotiated_the_capability() {
    let queue = mixed_queue();
    let data = projection(
        &queue,
        QueueTransport {
            subsonic: SubsonicQueueTransport::Supported,
            ..Default::default()
        },
    );

    assert_eq!(data.slots.len(), queue.len(), "no slot is dropped");
    assert!(
        data.slots
            .iter()
            .any(|slot| matches!(&slot.item, QueueItem::Subsonic(_))),
        "a capable peer receives the Subsonic slot"
    );
}

/// Contract: spec *Subsonic item transport is additively negotiated*, "Older
/// peer receives queue state" — the Subsonic slot is omitted for a peer
/// without the capability and every other slot arrives unchanged.
#[test]
fn a_subsonic_slot_is_omitted_for_a_peer_without_the_capability() {
    let queue = mixed_queue();
    let data = projection(&queue, QueueTransport::default());

    let expected: Vec<u64> = queue
        .slots()
        .iter()
        .filter(|slot| !matches!(&slot.item, QueueItem::Subsonic(_)))
        .map(|slot| mbv_ctrl::slot_id_to_u64(slot.slot_id))
        .collect();
    assert_eq!(
        data.slots
            .iter()
            .map(|slot| slot.slot_id)
            .collect::<Vec<_>>(),
        expected,
        "an incapable peer loses only the Subsonic slot"
    );
}

/// Contract: the gate reads the peer's capability, not the item kind — a
/// capable peer's Subsonic item passes, an incapable peer's is refused with a
/// reason (spec *Subsonic item transport is additively negotiated*, "Peer
/// without the capability submits a Subsonic item": never dropped silently).
#[rstest]
#[case::capable(true, None)]
#[case::incapable(false, Some("peer did not negotiate Subsonic queue transport"))]
fn the_subsonic_transport_gate_follows_the_peer_capability(
    #[case] advertised: bool,
    #[case] expected: Option<&str>,
) {
    let items = vec![subsonic_qi("track-1"), emby_qi("movie1", "Video", "Movie")];

    let rejection = crate::control_queue::subsonic_queue_transport_rejection(
        &items,
        QueueTransport {
            subsonic: SubsonicQueueTransport::of(advertised),
            ..Default::default()
        },
    );

    assert_eq!(rejection.as_deref(), expected);
}

/// Contract: spec *Subsonic item transport is additively negotiated*, "Peer
/// without the capability submits a Subsonic item" — the Owner rejects the
/// operation with a reason and the queue does not change.
#[test]
fn an_incapable_peer_submitting_a_subsonic_item_is_transport_rejected() {
    let player = cold_player();
    let client = Arc::new(Mutex::new(mbv_emby::EmbyClient::new(Config::default())));
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (old_id, old_rx) =
        super::abs_queue::connect_old_unified_peer(&mut registry.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();
    let (dummy_merged_tx, _dummy_rx) = mpsc::channel::<DaemonEvent>();

    let mut owner = DaemonPlayerOwner {
        core: PlayerOwnerState::new(empty_queue(), QueueSource::Unknown),
        ..Default::default()
    };
    handle_ctrl_for_role(
        CtrlCmd::UnifiedAdoptQueue {
            items: vec![subsonic_qi("track-1")],
            cursor: 0,
            source: QueueSource::Remote,
        },
        CtrlContext {
            reply_tx: &reply_tx,
            client_id: old_id,
            client: &client,
            player: &player,
            audio_only: false,
            owner: &mut owner,
            shared_queue: &shared_queue_state(),
            ctrl_clients: &registry,
            audiobookshelf: None,
            subsonic: None,
            snapclient: None,
            merged_tx: &dummy_merged_tx,
            owner_settings: crate::owner_settings::fixed_reader(false),
            role: crate::DaemonRole::Packaged,
            op: std::cell::Cell::new(None),
            filesystem_share: None,
        },
    );

    assert!(
        owner.core.queue.is_empty(),
        "queue must not be mutated by transport-rejected submission"
    );

    match recv_event(&reply_rx) {
        CtrlEvent::CommandRejected(reason) => assert!(
            reason.contains("did not negotiate Subsonic queue transport"),
            "rejection must name the missing capability, got: {reason}"
        ),
        _ => panic!("expected CommandRejected"),
    }

    assert!(
        old_rx.try_recv().is_err(),
        "old peer must not receive a broadcast when transport rejection fires"
    );
}

/// Dispatches one `CtrlCmd::ApplyServiceSetup` through the event loop as the
/// client `client_id`, where the loop's own `ApplyServiceSetup` arm runs.
fn apply_service_setup(
    t: &mut TestLoop,
    client_id: u64,
    kind: mbv_queue::ServiceKind,
    revision: u64,
    reply_tx: CtrlSender,
) {
    t.event_loop.handle_event(DaemonEvent::Ctrl(
        CtrlCmd::ApplyServiceSetup { kind, revision },
        client_id,
        reply_tx,
    ));
}

/// Submits one Subsonic track through the append path, whose admission is the
/// owner's. The append is admitted on the same terms as any other queue
/// entry, so the queue holds the slot only when the owner admits it.
fn append_subsonic_track(t: &mut TestLoop, client_id: u64) {
    t.event_loop.handle_event(DaemonEvent::Ctrl(
        CtrlCmd::UnifiedQueueAppend {
            items: vec![subsonic_qi("track-1")],
            before: None,
            op: None,
            queue: None,
            credentials: Vec::new(),
        },
        client_id,
        mpsc::channel().0,
    ));
}

/// Contract: add-subsonic-service task 7.1 and spec *Packaged owner-service
/// reconciliation is local-only* — an `ApplyServiceSetup` for the Subsonic
/// kind rereads owner storage, answers applied, and installs the context that
/// then admits a Subsonic item.
#[test]
fn a_subsonic_setup_applies_and_admits_the_item() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let revision = mbv_config::persist_subsonic_setup_and_secret(
        &mbv_config::SubsonicSetup::new("https://music.example.test", "alice"),
        "owner-secret",
    )
    .expect("the Subsonic setup saves");
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    let (client_id, _client_rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();

    apply_service_setup(
        &mut t,
        client_id,
        mbv_queue::ServiceKind::Subsonic,
        revision,
        reply_tx,
    );

    match recv_event(&reply_rx) {
        CtrlEvent::ServiceSetupApplied {
            kind,
            revision: applied,
        } => {
            assert_eq!(kind, mbv_queue::ServiceKind::Subsonic);
            assert_eq!(applied, revision);
        }
        other => panic!("expected the setup applied answer, got {other:?}"),
    }
    assert!(
        t.event_loop.subsonic_runtime.is_some(),
        "an applied setup installs the Subsonic owner context"
    );

    append_subsonic_track(&mut t, client_id);
    assert_eq!(
        t.event_loop.owner.core.queue.len(),
        1,
        "the installed context admits the Subsonic item"
    );
}

/// Contract: add-subsonic-service task 7.1 — a command whose revision is not
/// the committed setup's revision is a stale reread: rejected
/// `RevisionMismatch` and the owner context is not installed, so the item is
/// still refused.
#[test]
fn a_stale_subsonic_setup_revision_is_rejected_without_installing() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let revision = mbv_config::persist_subsonic_setup_and_secret(
        &mbv_config::SubsonicSetup::new("https://music.example.test", "alice"),
        "owner-secret",
    )
    .expect("the Subsonic setup saves");
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    let (client_id, _client_rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();

    apply_service_setup(
        &mut t,
        client_id,
        mbv_queue::ServiceKind::Subsonic,
        revision + 1,
        reply_tx,
    );

    match recv_event(&reply_rx) {
        CtrlEvent::ServiceSetupRejected {
            kind,
            revision: rejected,
            reason,
        } => {
            assert_eq!(kind, mbv_queue::ServiceKind::Subsonic);
            assert_eq!(rejected, revision + 1);
            assert_eq!(reason, mbv_ctrl::ServiceSetupRejection::RevisionMismatch);
        }
        other => panic!("expected a revision-mismatch rejection, got {other:?}"),
    }
    assert!(
        t.event_loop.subsonic_runtime.is_none(),
        "a rejected reread installs no context"
    );

    append_subsonic_track(&mut t, client_id);
    assert!(
        t.event_loop.owner.core.queue.is_empty(),
        "without a context the Subsonic item is not admitted"
    );
}

/// Commits a Subsonic setup, builds an owner loop whose queue starts with an
/// Emby, a Feed, and an active Subsonic slot, and applies the setup so the
/// Subsonic owner context is installed. The caller holds the state-dir guard.
fn loop_with_installed_subsonic_setup() -> (TestLoop, u64) {
    let revision = mbv_config::persist_subsonic_setup_and_secret(
        &mbv_config::SubsonicSetup::new("https://music.example.test", "alice"),
        "owner-secret",
    )
    .expect("the Subsonic setup saves");
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, emby_feed_subsonic_queue(), 2);
    let (client_id, _client_rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    apply_service_setup(
        &mut t,
        client_id,
        mbv_queue::ServiceKind::Subsonic,
        revision,
        mpsc::channel().0,
    );
    assert!(
        t.event_loop.subsonic_runtime.is_some(),
        "the committed setup installs the Subsonic owner context"
    );
    (t, client_id)
}

/// An Emby, a Feed, and an active Subsonic slot, in that order: the queue the
/// teardown tests start from, so the retained order is observable.
fn emby_feed_subsonic_queue() -> Vec<QueueItem> {
    vec![
        emby_qi("movie1", "Video", "Movie"),
        video_feed_qi("feed-1"),
        subsonic_qi("track-1"),
    ]
}

/// The live queue of a teardown: only the Emby and the Feed slot, in their
/// canonical order, with no Subsonic slot left.
fn assert_only_emby_and_feed_remain(queue: &PlaybackQueue) {
    assert_eq!(
        queue.len(),
        2,
        "the Subsonic slot leaves and the Emby and Feed slots stay"
    );
    assert!(
        queue.slots()[0].item.is_emby() && queue.slots()[1].item.is_feed(),
        "the retained slots keep their canonical order"
    );
    assert!(
        queue.slots().iter().all(|slot| !slot.item.is_subsonic()),
        "no Subsonic slot may survive a teardown"
    );
}

/// The persisted shape of a teardown: the queue state the owner would write
/// carries no Subsonic slot (spec *Replacement and removal purge Subsonic
/// items* names the live and the persisted queue).
fn assert_persisted_queue_has_no_subsonic(t: &TestLoop) {
    let state = crate::control_queue::project_queue_state(
        &t.event_loop.owner.core.queue,
        &t.event_loop.owner.core.source,
        &PlayerStatus::default(),
    );
    assert!(
        state.items.iter().all(|item| !item.is_subsonic()),
        "the persisted queue state carries no Subsonic slot"
    );
}

/// Contract: spec *Replacement and removal purge Subsonic items*, "Subsonic is
/// removed" — a removal stops the active Subsonic item, purges every Subsonic
/// slot, and leaves the Emby and Feed slots in order (add-subsonic-service
/// task 7.5).
#[test]
fn a_subsonic_removal_purges_its_slots_and_keeps_the_other_kinds() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let (mut t, client_id) = loop_with_installed_subsonic_setup();
    mbv_config::remove_subsonic_setup_and_secret().expect("the Subsonic setup removes");

    apply_service_setup(
        &mut t,
        client_id,
        mbv_queue::ServiceKind::Subsonic,
        0,
        mpsc::channel().0,
    );

    assert_only_emby_and_feed_remain(&t.event_loop.owner.core.queue);
    assert_persisted_queue_has_no_subsonic(&t);
    assert!(
        t.event_loop.subsonic_runtime.is_none(),
        "the removal drops the Subsonic owner context"
    );
}

/// Contract: spec *Replacement and removal purge Subsonic items* — a
/// different-server replacement replaces the previous server's slots before
/// the new context installs, and the Emby and Feed slots keep their order.
#[test]
fn a_subsonic_different_server_replacement_purges_the_old_slots() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let (mut t, client_id) = loop_with_installed_subsonic_setup();
    let revision = mbv_config::replace_subsonic_setup_and_secret(
        &mbv_config::SubsonicSetup::new("https://other.example.test", "alice"),
        "other-secret",
        || -> Result<(), mbv_config::ConfigError> { Ok(()) },
        || {},
    )
    .expect("the replacement commits");

    apply_service_setup(
        &mut t,
        client_id,
        mbv_queue::ServiceKind::Subsonic,
        revision,
        mpsc::channel().0,
    );

    assert_only_emby_and_feed_remain(&t.event_loop.owner.core.queue);
    assert_persisted_queue_has_no_subsonic(&t);
    assert!(
        t.event_loop.subsonic_runtime.is_some(),
        "the replacement installs the new Subsonic owner context"
    );
}

/// Contract: add-subsonic-service design D10 — `subsonic-queue` is a static
/// transport capability, so a Local owner with no stored setup still passes a
/// capable peer's item at the transport gate and refuses it at admission,
/// which keeps the first `ApplyServiceSetup` reachable.
#[test]
fn a_local_owner_without_a_subsonic_setup_refuses_the_item_at_admission() {
    let _guard = mbv_config::TestStateDirGuard::new();
    assert!(
        DaemonStartupContext::new(Config::default(), crate::DaemonRole::Local)
            .subsonic
            .is_none(),
        "a fresh owner startup loads no Subsonic setup"
    );
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    let (client_id, _client_rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());

    assert!(
        crate::control_queue::subsonic_queue_transport_rejection(
            &[subsonic_qi("track-1")],
            QueueTransport {
                subsonic: SubsonicQueueTransport::Supported,
                ..Default::default()
            },
        )
        .is_none(),
        "the capability is advertised with no stored setup"
    );

    append_subsonic_track(&mut t, client_id);
    assert!(
        t.event_loop.owner.core.queue.is_empty(),
        "no stored setup admits no Subsonic slot"
    );
}
