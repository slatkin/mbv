// output-priority row 6.3: `CtrlCmd::ChooseOutputDevice` and
// `CtrlCmd::ApplyOutputPriority` (design D1, D5, D6). The host is the stub of
// `tests/output_devices.rs`, so no `PipeWire` runs and no worker starts.

use super::*;

use super::r#loop::{TestLoop, test_loop_with_queue};
use super::output_devices::{HostCall, StubHost, connect_peer, state_with};
use crate::ctrl::Capability;

/// Dispatches `cmd` on a context of this contract's own registry and of the
/// test loop's merged channel, as `handle_ctrl_event` does, so the event the
/// command queues reaches the test loop.
fn dispatch(t: &TestLoop, clients: &ClientRegistry, client_id: CtrlClientId, cmd: CtrlCmd) {
    let (reply_tx, _reply_rx) = mpsc::channel();
    let player = cold_player();
    let client = Arc::new(Mutex::new(EmbyClient::new(Config::default())));
    let mut owner = DaemonPlayerOwner::default();
    let merged_tx = t.event_loop.merged_tx.clone();
    handle_ctrl_for_role(
        cmd,
        CtrlContext {
            reply_tx: &reply_tx,
            client_id,
            client: &client,
            player: &player,
            audio_only: false,
            owner: &mut owner,
            shared_queue: &shared_queue_state(),
            ctrl_clients: clients,
            audiobookshelf: None,
            subsonic: None,
            snapclient: None,
            merged_tx: &merged_tx,
            owner_settings: crate::owner_settings::fixed_reader(false),
            role: crate::DaemonRole::Local,
            op: std::cell::Cell::new(None),
            filesystem_share: None,
        },
    );
}

/// Contract: output-priority row 6.3, design D5 — `ApplyOutputPriority` from a
/// peer that advertised `output-devices` hands the host the ranking the
/// committed `config.toml` holds.
#[test]
fn apply_output_priority_passes_the_saved_ranking() {
    // The crate's own config seam: the reread reads this scratch file, never a
    // real config directory.
    let _guard = mbv_config::TestStateDirGuard::new();
    let ranking = mbv_config::OutputPriority {
        devices: vec![
            mbv_config::PriorityDevice::Bluetooth {
                address: "38:18:4C:06:A8:BD".to_string(),
                label: "WH-1000XM3".to_string(),
            },
            mbv_config::PriorityDevice::Sink {
                name: "alsa_output.usb-FiiO_FiiO_BTA30_PRO-00.playback.0.0".to_string(),
                label: "FiiO BTA30 PRO".to_string(),
            },
        ],
    };
    mbv_config::save_output_priority_at(&mbv_config::config_path(), &ranking)
        .expect("the ranking saves in the scratch config");
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    let (host, stub) = StubHost::new(state_with(&["sink-a"]));
    t.event_loop.output_devices = Some(Box::new(host));
    let clients: ClientRegistry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, _peer_rx) = connect_peer(&clients, Capability::Supported);

    dispatch(&t, &clients, client_id, CtrlCmd::ApplyOutputPriority);

    let queued = t
        .merged_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("the capable peer's command reaches the loop");
    assert!(matches!(queued, DaemonEvent::ApplyOutputPriority));
    assert_eq!(t.event_loop.handle_event(queued), LoopFlow::Continue);
    assert_eq!(
        stub.calls(),
        vec![HostCall::SetPriority(ranking.devices)],
        "the host receives the saved ranking, not a payload"
    );
}

/// Contract: output-priority row 6.3, design D6 — a peer that did not advertise
/// `output-devices` reaches no host call: both of its output-device commands are
/// dropped before the loop sees them.
#[test]
fn a_command_from_an_incapable_peer_reaches_no_host_call() {
    // Any config read a leaked command makes lands in the scratch config.
    let _guard = mbv_config::TestStateDirGuard::new();
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    let (host, stub) = StubHost::new(state_with(&["sink-a"]));
    t.event_loop.output_devices = Some(Box::new(host));
    let clients: ClientRegistry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, _peer_rx) = connect_peer(&clients, Capability::Unsupported);

    dispatch(
        &t,
        &clients,
        client_id,
        CtrlCmd::ChooseOutputDevice {
            sink_name: Some("sink-a".to_string()),
        },
    );
    dispatch(&t, &clients, client_id, CtrlCmd::ApplyOutputPriority);

    assert!(
        t.merged_rx.try_recv().is_err(),
        "an incapable peer queues no output-device request"
    );
    assert!(
        stub.calls().is_empty(),
        "no command reaches the host of an incapable peer"
    );
}
