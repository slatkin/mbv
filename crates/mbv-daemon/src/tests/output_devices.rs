// output-priority row 6.2: `DaemonEvent::OutputDevicesChanged` and its handler
// (design D7). A peer that advertised `output-devices` receives this machine's
// state once on its handshake and again when the state changes; a peer without
// the capability receives nothing. The host is a stub, so no `PipeWire` runs and
// no worker starts.

use super::*;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;

use mbv_ctrl::{OutputDevicesState, PipewireReach};

use super::r#loop::{TestLoop, test_loop_with_queue};
use crate::ctrl::{Capability, CtrlConnectionRole, PeerHelloCapabilities};

/// The one notify box the daemon subscribes, held until a test fires it.
type NotifyBox = Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>;

/// One call the daemon made on the stub host, in the order it made it
/// (output-priority row 6.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HostCall {
    Choose(Option<String>),
    SetPriority(Vec<mbv_config::PriorityDevice>),
    SetSnapclientMatch(bool),
}

/// A stub output-device host (design D1): the state a test sets, the one
/// notify box the daemon hands it, and the calls it received. It starts no
/// worker and reaches no audio server.
pub(super) struct StubHost {
    state: Arc<Mutex<OutputDevicesState>>,
    notify: NotifyBox,
    calls: Arc<Mutex<Vec<HostCall>>>,
}

/// The test side of a [`StubHost`]: changes the state the next read reports,
/// fires the notify box the daemon subscribed, and reads the calls it received.
#[derive(Clone)]
pub(super) struct StubHandle {
    state: Arc<Mutex<OutputDevicesState>>,
    notify: NotifyBox,
    calls: Arc<Mutex<Vec<HostCall>>>,
}

impl StubHost {
    /// A host that reports `state`, and the handle that drives it.
    pub(super) fn new(state: OutputDevicesState) -> (Self, StubHandle) {
        let state = Arc::new(Mutex::new(state));
        let notify = Arc::default();
        let calls = Arc::default();
        (
            Self {
                state: Arc::clone(&state),
                notify: Arc::clone(&notify),
                calls: Arc::clone(&calls),
            },
            StubHandle {
                state,
                notify,
                calls,
            },
        )
    }
}

impl OutputDeviceHost for StubHost {
    fn state(&self) -> OutputDevicesState {
        self.state.lock().unwrap().clone()
    }

    fn subscribe(&self, notify: Box<dyn Fn() + Send + Sync>) {
        *self.notify.lock().unwrap() = Some(notify);
    }

    fn choose(&self, sink_name: Option<String>) {
        self.calls.lock().unwrap().push(HostCall::Choose(sink_name));
    }

    fn set_priority(&self, ranking: Vec<mbv_config::PriorityDevice>) {
        self.calls
            .lock()
            .unwrap()
            .push(HostCall::SetPriority(ranking));
    }

    fn set_snapclient_match(&self, on: bool) {
        self.calls
            .lock()
            .unwrap()
            .push(HostCall::SetSnapclientMatch(on));
    }
}

impl StubHandle {
    fn set_state(&self, state: OutputDevicesState) {
        *self.state.lock().unwrap() = state;
    }

    /// Fires the box the daemon subscribed, as the worker does after a
    /// publish.
    fn notify(&self) {
        let notify = self.notify.lock().unwrap();
        let notify = notify.as_ref().expect("the daemon subscribed the host");
        notify();
    }

    /// The calls the daemon made on the host, in the order it made them.
    pub(super) fn calls(&self) -> Vec<HostCall> {
        self.calls.lock().unwrap().clone()
    }
}

/// A state with these sinks present, the first one default, and `PipeWire`
/// reachable.
pub(super) fn state_with(sinks: &[&str]) -> OutputDevicesState {
    OutputDevicesState {
        sinks: sinks
            .iter()
            .map(|name| mbv_ctrl::OutputSink {
                name: (*name).to_string(),
                description: (*name).to_string(),
                bluetooth_address: None,
            })
            .collect(),
        default_sink: sinks.first().map(|name| (*name).to_string()),
        chosen: None,
        paired_bluetooth: Vec::new(),
        pipewire: PipewireReach::Reachable,
    }
}

/// A ctrl peer that advertised `output-devices` per `capability` at its Hello,
/// as the accept path records it, and its connection id.
pub(super) fn connect_peer(
    clients: &ClientRegistry,
    capability: Capability,
) -> (CtrlClientId, mpsc::Receiver<CtrlOutbound>) {
    let (tx, rx) = mpsc::channel();
    let id = clients.lock().unwrap().connect_with_role(
        tx,
        CtrlTransport::Local,
        true,
        true,
        PeerHelloCapabilities {
            output_devices: capability,
            ..Default::default()
        },
        CtrlConnectionRole::Client,
    );
    (id, rx)
}

/// Spawns a ctrl session over a socket pair, as the ctrl accept path does, with
/// a Client Hello that advertises `output-devices` per `capability`. Answers
/// the client end of the connection.
fn spawn_peer(t: &TestLoop, capability: Capability) -> BufReader<UnixStream> {
    let (client, peer) = UnixStream::pair().unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();
    let reader = BufReader::new(client.try_clone().unwrap());
    let mut hello = CtrlHello::current();
    if capability.is_supported() {
        hello
            .capabilities
            .push(mbv_ctrl::CTRL_CAP_OUTPUT_DEVICES.to_string());
    }
    let mut writer = reader.get_ref().try_clone().unwrap();
    writeln!(
        writer,
        "{}",
        serde_json::to_string(&CtrlCmd::Hello(hello)).unwrap()
    )
    .unwrap();
    crate::spawn_ctrl_client(
        crate::AcceptedCtrl {
            stream: SocketStream::Unix(peer),
            transport: CtrlTransport::Local,
            slot: None,
        },
        t.event_loop.merged_tx.clone(),
        Arc::clone(&t.event_loop.ctrl_clients),
        None,
        Arc::clone(&t.event_loop.player.status),
        t.event_loop.shared_queue.clone(),
        crate::DaemonHelloCaps {
            output_devices: Capability::Supported,
            ..Default::default()
        },
        t.event_loop.role,
        Arc::clone(&t.event_loop.owner_settings),
    );
    reader
}

fn read_event(reader: &mut BufReader<UnixStream>) -> CtrlEvent {
    let mut line = String::new();
    assert!(
        reader.read_line(&mut line).unwrap() > 0,
        "connection closed"
    );
    serde_json::from_str(line.trim_end()).unwrap()
}

/// The output-device state the handshake seeds, after the seeds that come
/// before it (the daemon Hello and the queue state).
fn seeded_state(reader: &mut BufReader<UnixStream>) -> OutputDevicesState {
    for _ in 0..8 {
        if let CtrlEvent::OutputDevices(state) = read_event(reader) {
            return state;
        }
    }
    panic!("the handshake seeded no output-device state");
}

/// Contract: output-priority row 6.2, design D7 — a peer that advertised
/// `output-devices` receives the state once on its handshake, then the new state
/// after one change, and nothing when a change repeats the state it holds.
#[test]
fn a_capable_peer_gets_the_state_on_handshake_and_on_change() {
    // The start reads the saved ranking and Snapclient match from the scratch
    // config, not from a real one (output-priority row 6.3).
    let _guard = mbv_config::TestStateDirGuard::new();
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    let (host, stub) = StubHost::new(state_with(&["sink-a"]));
    t.event_loop.output_devices = Some(Box::new(host));
    t.event_loop.start_output_devices();
    // The run subscribed the host once, and its notify is one loop event.
    stub.notify();
    assert!(
        matches!(
            t.merged_rx.recv_timeout(Duration::from_secs(1)),
            Ok(DaemonEvent::OutputDevicesChanged)
        ),
        "the host's notify reaches the merged event channel"
    );
    // Handshake: the peer is seeded with the state the run started on.
    let mut peer = spawn_peer(&t, Capability::Supported);
    assert_eq!(
        seeded_state(&mut peer),
        state_with(&["sink-a"]),
        "the handshake seeds the current state"
    );
    // Change: a peer that is already attached receives the new state.
    let (_attached_id, attached) = connect_peer(&t.event_loop.ctrl_clients, Capability::Supported);
    stub.set_state(state_with(&["sink-a", "sink-b"]));
    assert_eq!(
        t.event_loop.handle_event(DaemonEvent::OutputDevicesChanged),
        LoopFlow::Continue
    );
    assert!(
        matches!(
            recv_event(&attached),
            CtrlEvent::OutputDevices(state) if state == state_with(&["sink-a", "sink-b"])
        ),
        "the attached peer receives the new state"
    );
    // The worker publishes on every registry event, so an equal state is not
    // sent again.
    t.event_loop.handle_event(DaemonEvent::OutputDevicesChanged);
    assert!(attached.try_recv().is_err(), "an equal state sends nothing");
}

/// Contract: output-priority row 6.2, design D7 — a peer that did not advertise
/// `output-devices` receives nothing, while a capable peer on the same Owner
/// receives the change.
#[test]
fn a_peer_without_the_capability_gets_nothing() {
    // The start reads the saved ranking and Snapclient match from the scratch
    // config, not from a real one (output-priority row 6.3).
    let _guard = mbv_config::TestStateDirGuard::new();
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    let (host, stub) = StubHost::new(state_with(&["sink-a"]));
    t.event_loop.output_devices = Some(Box::new(host));
    t.event_loop.start_output_devices();
    let (_incapable_id, incapable) =
        connect_peer(&t.event_loop.ctrl_clients, Capability::Unsupported);
    let (_capable_id, capable) = connect_peer(&t.event_loop.ctrl_clients, Capability::Supported);
    stub.set_state(state_with(&["sink-a", "sink-b"]));
    assert_eq!(
        t.event_loop.handle_event(DaemonEvent::OutputDevicesChanged),
        LoopFlow::Continue
    );
    assert!(
        matches!(
            recv_event(&capable),
            CtrlEvent::OutputDevices(state) if state == state_with(&["sink-a", "sink-b"])
        ),
        "the capable peer receives the change"
    );
    assert!(
        incapable.try_recv().is_err(),
        "a peer without `output-devices` gets nothing"
    );
}
