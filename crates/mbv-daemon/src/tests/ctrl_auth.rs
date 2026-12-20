use super::*;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;

fn start_ctrl_auth_test_peer(
    control_credential: Option<&str>,
    audio_only: bool,
    role: DaemonRole,
) -> (UnixStream, std::sync::mpsc::Receiver<DaemonEvent>) {
    let (client, peer) = UnixStream::pair().unwrap();
    let (merged_tx, merged_rx) = std::sync::mpsc::channel();
    let clients = std::sync::Arc::new(std::sync::Mutex::new(CtrlClients::default()));
    let player = cold_player();

    spawn_ctrl_client(
        crate::AcceptedCtrl {
            stream: SocketStream::Unix(peer),
            transport: CtrlTransport::Local,
            slot: None,
        },
        merged_tx,
        clients,
        control_credential.map(str::to_owned),
        player.status,
        shared_queue_state(),
        crate::core_ctrl_spawn::DaemonHelloCaps {
            audio_only,
            playback_output: false,
            emby_session_output: false,
            ..Default::default()
        },
        role,
        crate::owner_settings::fixed_reader(false),
    );
    (client, merged_rx)
}

#[derive(Clone, Copy)]
enum AdmissionClients {
    Empty,
    PlayerAttached,
}

#[derive(Clone, Copy)]
enum AdmissionShutdown {
    Running,
    ShuttingDown,
}

#[derive(Clone, Copy)]
enum AdmissionKind {
    Player,
    ServiceSetupAdmin,
    OwnerAction,
}

fn admission_result(
    role: DaemonRole,
    stay_alive: bool,
    clients_state: AdmissionClients,
    shutdown: AdmissionShutdown,
    kind: AdmissionKind,
) -> CtrlEvent {
    admission_session(role, stay_alive, clients_state, shutdown, kind).0
}

/// [`admission_result`] plus the registry's `has_driver` after the exchange.
/// The first event is written before the session registers the connection,
/// but `has_driver` only ever counts the pre-existing attached Client here,
/// so the value is stable whatever the exchange's timing.
fn admission_session(
    role: DaemonRole,
    stay_alive: bool,
    clients_state: AdmissionClients,
    shutdown: AdmissionShutdown,
    kind: AdmissionKind,
) -> (CtrlEvent, bool) {
    let (client, peer) = UnixStream::pair().unwrap();
    client
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let (merged_tx, _merged_rx) = std::sync::mpsc::channel();
    let clients = std::sync::Arc::new(std::sync::Mutex::new(test_clients(merged_tx.clone())));
    if matches!(clients_state, AdmissionClients::PlayerAttached) {
        let (existing_tx, _existing_rx) = std::sync::mpsc::channel();
        clients.lock().unwrap().connect_with_role(
            existing_tx,
            CtrlTransport::Local,
            false,
            false,
            crate::ctrl::PeerHelloCapabilities::default(),
            crate::ctrl::CtrlConnectionRole::Client,
        );
    }
    clients.lock().unwrap().shutting_down = matches!(shutdown, AdmissionShutdown::ShuttingDown);
    let player = cold_player();
    spawn_ctrl_client(
        crate::AcceptedCtrl {
            stream: SocketStream::Unix(peer),
            transport: CtrlTransport::Local,
            slot: None,
        },
        merged_tx,
        std::sync::Arc::clone(&clients),
        None,
        player.status,
        shared_queue_state(),
        crate::core_ctrl_spawn::DaemonHelloCaps::default(),
        role,
        crate::owner_settings::fixed_reader(stay_alive),
    );
    let mut reader = BufReader::new(client.try_clone().unwrap());
    assert!(matches!(read_ctrl_event(&mut reader), CtrlEvent::Hello(_)));
    let mut writer = reader.get_ref().try_clone().unwrap();
    writeln!(
        writer,
        "{}",
        serde_json::to_string(&CtrlCmd::Hello({
            let mut hello = CtrlHello::current();
            match kind {
                AdmissionKind::ServiceSetupAdmin => {
                    hello
                        .capabilities
                        .push(mbv_ctrl::CTRL_CAP_SERVICE_SETUP_ADMIN.to_string());
                }
                AdmissionKind::OwnerAction => {
                    hello
                        .capabilities
                        .push(mbv_ctrl::CTRL_CAP_OWNER_ACTION.to_string());
                }
                AdmissionKind::Player => {}
            }
            hello
        }))
        .unwrap()
    )
    .unwrap();
    let event = read_ctrl_event(&mut reader);
    let driver = clients.lock().unwrap().has_driver();
    (event, driver)
}

fn read_ctrl_event(reader: &mut BufReader<UnixStream>) -> CtrlEvent {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    serde_json::from_str(line.trim_end()).unwrap()
}

#[test]
fn local_stay_alive_off_admits_one_client_and_refuses_a_second_without_queue_state() {
    let event = admission_result(
        DaemonRole::Local,
        false,
        AdmissionClients::PlayerAttached,
        AdmissionShutdown::Running,
        AdmissionKind::Player,
    );
    assert!(!matches!(event, CtrlEvent::UnifiedQueueState(_)));
    assert!(matches!(
        event,
        CtrlEvent::Disconnected {
            reason: DisconnectReason::ExclusiveOwner { pid }
        } if pid == std::process::id()
    ));
}

#[test]
fn stay_alive_on_admits_another_client() {
    assert!(matches!(
        admission_result(
            DaemonRole::Local,
            true,
            AdmissionClients::PlayerAttached,
            AdmissionShutdown::Running,
            AdmissionKind::Player,
        ),
        CtrlEvent::UnifiedQueueState(_)
    ));
}

#[test]
fn packaged_owner_admits_another_client_with_stay_alive_off() {
    assert!(matches!(
        admission_result(
            DaemonRole::Packaged,
            false,
            AdmissionClients::PlayerAttached,
            AdmissionShutdown::Running,
            AdmissionKind::Player,
        ),
        CtrlEvent::UnifiedQueueState(_)
    ));
}

#[test]
fn service_setup_admin_connection_is_admitted_while_local_owner_is_exclusive() {
    assert!(matches!(
        admission_result(
            DaemonRole::Local,
            false,
            AdmissionClients::PlayerAttached,
            AdmissionShutdown::Running,
            AdmissionKind::ServiceSetupAdmin,
        ),
        CtrlEvent::UnifiedQueueState(_)
    ));
}

/// Contract: spec owner-actions "Stay-alive off with a Client attached" —
/// an Owner action request is not a Client: it is admitted while the
/// exclusive owner is attached, and the attached Client stays the driver.
#[test]
fn owner_action_connection_is_admitted_while_stay_alive_is_off_and_leaves_has_driver_unchanged() {
    let (event, driver) = admission_session(
        DaemonRole::Local,
        false,
        AdmissionClients::PlayerAttached,
        AdmissionShutdown::Running,
        AdmissionKind::OwnerAction,
    );
    assert!(matches!(event, CtrlEvent::UnifiedQueueState(_)));
    assert!(driver, "the attached Client is still the driver");
}

#[test]
fn a_shutting_down_daemon_admits_no_client() {
    assert!(matches!(
        admission_result(
            DaemonRole::Local,
            true,
            AdmissionClients::Empty,
            AdmissionShutdown::ShuttingDown,
            AdmissionKind::Player,
        ),
        CtrlEvent::Disconnected {
            reason: DisconnectReason::OwnerShuttingDown
        }
    ));
}

/// A local GUI window's Hello: the window's own `single-gui-window`
/// capability and the token its launch carried.
fn gui_window_hello(activation_token: Option<&str>) -> CtrlHello {
    let mut hello = CtrlHello::current();
    hello
        .capabilities
        .push(mbv_ctrl::CTRL_CAP_SINGLE_GUI_WINDOW.to_string());
    hello.activation_token = activation_token.map(str::to_owned);
    hello
}

/// Contract: spec gui-single-window "Two launches race" and design D16, D19 —
/// over the ctrl socket a second GUI window's Hello is refused as an
/// already-open GUI window, and the attached window receives the focus request
/// with the refused launch's token, so the second window closes with no error
/// while the first comes forward.
#[test]
fn a_second_gui_window_hello_is_refused_and_the_attached_window_takes_its_token() {
    let (client, peer) = UnixStream::pair().unwrap();
    client
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let (merged_tx, _merged_rx) = std::sync::mpsc::channel();
    let clients = std::sync::Arc::new(std::sync::Mutex::new(test_clients(merged_tx.clone())));
    let (window_tx, window_rx) = std::sync::mpsc::channel::<CtrlOutbound>();
    clients.lock().unwrap().connect_with_role(
        window_tx,
        CtrlTransport::Local,
        false,
        false,
        crate::ctrl::PeerHelloCapabilities {
            single_gui_window: crate::ctrl::Capability::Supported,
            ..crate::ctrl::PeerHelloCapabilities::default()
        },
        crate::ctrl::CtrlConnectionRole::Client,
    );
    spawn_ctrl_client(
        crate::AcceptedCtrl {
            stream: SocketStream::Unix(peer),
            transport: CtrlTransport::Local,
            slot: None,
        },
        merged_tx,
        std::sync::Arc::clone(&clients),
        None,
        cold_player().status,
        shared_queue_state(),
        crate::core_ctrl_spawn::DaemonHelloCaps::default(),
        DaemonRole::Local,
        crate::owner_settings::fixed_reader(true),
    );
    let mut reader = BufReader::new(client.try_clone().unwrap());
    assert!(matches!(read_ctrl_event(&mut reader), CtrlEvent::Hello(_)));
    let mut writer = reader.get_ref().try_clone().unwrap();
    writeln!(
        writer,
        "{}",
        serde_json::to_string(&CtrlCmd::Hello(gui_window_hello(Some("token-second")))).unwrap()
    )
    .unwrap();

    assert!(matches!(
        read_ctrl_event(&mut reader),
        CtrlEvent::Disconnected {
            reason: DisconnectReason::GuiWindowAlreadyOpen
        }
    ));
    let focus = recv_event(&window_rx);
    let CtrlEvent::FocusWindow { activation_token } = focus else {
        panic!("expected the attached window to be asked forward, got {focus:?}");
    };
    assert_eq!(activation_token.as_deref(), Some("token-second"));
}

#[test]
fn local_ctrl_socket_accepts_valid_control_credential_without_emby() {
    let (client, _events) =
        start_ctrl_auth_test_peer(Some("owner-control"), false, DaemonRole::Local);
    client
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let mut reader = BufReader::new(client.try_clone().unwrap());
    let hello = read_ctrl_event(&mut reader);
    let CtrlEvent::Hello(hello) = hello else {
        panic!("expected daemon hello");
    };
    assert!(hello.supports(mbv_ctrl::CTRL_CAP_CONTROL_AUTH));

    let mut writer = reader.get_mut().try_clone().unwrap();
    let client_hello = CtrlCmd::Hello(CtrlHello::current_control_client(
        "owner-control".to_string(),
    ));
    writeln!(writer, "{}", serde_json::to_string(&client_hello).unwrap()).unwrap();

    assert!(matches!(
        read_ctrl_event(&mut reader),
        CtrlEvent::UnifiedQueueState(_)
    ));
}

#[test]
fn local_ctrl_socket_rejects_wrong_control_credential_without_emby_fallback() {
    let (client, _events) =
        start_ctrl_auth_test_peer(Some("owner-control"), false, DaemonRole::Local);
    client
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let mut reader = BufReader::new(client.try_clone().unwrap());
    assert!(matches!(read_ctrl_event(&mut reader), CtrlEvent::Hello(_)));

    let mut writer = reader.get_mut().try_clone().unwrap();
    let client_hello = CtrlHello::current_control_client("wrong-control".to_string());
    writeln!(
        writer,
        "{}",
        serde_json::to_string(&CtrlCmd::Hello(client_hello)).unwrap()
    )
    .unwrap();

    let mut line = String::new();
    assert_eq!(reader.read_line(&mut line).unwrap(), 0);
}

#[test]
fn audio_only_daemon_advertises_capability_in_ctrl_hello() {
    let (client, _events) = start_ctrl_auth_test_peer(None, true, DaemonRole::Local);
    client
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let mut reader = BufReader::new(client);
    let mut line = String::new();
    assert!(
        reader.read_line(&mut line).unwrap() > 0,
        "daemon hello was empty"
    );
    let CtrlEvent::Hello(hello) = serde_json::from_str(line.trim_end()).unwrap() else {
        panic!("expected daemon hello");
    };
    assert!(hello.supports(mbv_ctrl::CTRL_CAP_AUDIO_ONLY));
}

#[test]
fn packaged_ctrl_socket_accepts_compatible_client_without_credentials() {
    let (client, _events) = start_ctrl_auth_test_peer(None, false, DaemonRole::Packaged);
    client
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let mut reader = BufReader::new(client.try_clone().unwrap());
    let hello = read_ctrl_event(&mut reader);
    let CtrlEvent::Hello(hello) = hello else {
        panic!("expected daemon hello");
    };
    assert!(!hello.supports(mbv_ctrl::CTRL_CAP_CONTROL_AUTH));
    assert!(!hello.supports(mbv_ctrl::CTRL_CAP_AUDIO_ONLY));

    let mut writer = reader.get_mut().try_clone().unwrap();
    writeln!(
        writer,
        "{}",
        serde_json::to_string(&CtrlCmd::Hello(CtrlHello::current())).unwrap()
    )
    .unwrap();
    assert!(matches!(
        read_ctrl_event(&mut reader),
        CtrlEvent::UnifiedQueueState(_)
    ));
}

/// A packaged ctrl session over a Unix pair that holds `slot`, plus the client
/// end the test drives.
fn spawn_slot_session(slot: crate::connection_limit::ConnectionSlot) -> UnixStream {
    let (client, peer) = UnixStream::pair().unwrap();
    let (merged_tx, _merged_rx) = std::sync::mpsc::channel();
    spawn_ctrl_client(
        crate::AcceptedCtrl {
            stream: SocketStream::Unix(peer),
            transport: CtrlTransport::Local,
            slot: Some(slot),
        },
        merged_tx,
        std::sync::Arc::new(std::sync::Mutex::new(CtrlClients::default())),
        None,
        cold_player().status,
        shared_queue_state(),
        crate::core_ctrl_spawn::DaemonHelloCaps::default(),
        DaemonRole::Packaged,
        crate::owner_settings::fixed_reader(false),
    );
    client
}

/// Reads the client end until the session's writer closes it.
fn read_to_close(reader: &mut BufReader<UnixStream>) {
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap() > 0 {
        line.clear();
    }
}

/// Contract: spec `ctrl-protocol` "TCP listener is at its connection limit" —
/// a ctrl connection holds its connection slot for its whole session and frees
/// it when the session ends (commit 9aa66707d). Guards a refactor that unbinds
/// the slot in `CtrlClientSession::run`.
#[test]
fn a_ctrl_session_holds_its_slot_until_the_connection_ends() {
    let limit = crate::connection_limit::ConnectionLimit::new(1, 1);
    let peer = std::net::IpAddr::from([127, 0, 0, 1]);
    let slot = limit.try_acquire(peer).expect("a free slot");
    let client = spawn_slot_session(slot);
    client
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let mut writer = client.try_clone().unwrap();
    let mut reader = BufReader::new(client.try_clone().unwrap());

    // Only an admitted session sends the queue state, so the seed below puts
    // the assertion after the session read its hello.
    assert!(matches!(read_ctrl_event(&mut reader), CtrlEvent::Hello(_)));
    writeln!(
        writer,
        "{}",
        serde_json::to_string(&CtrlCmd::Hello(CtrlHello::current())).unwrap()
    )
    .unwrap();
    assert!(matches!(
        read_ctrl_event(&mut reader),
        CtrlEvent::UnifiedQueueState(_)
    ));
    assert!(
        limit.try_acquire(peer).is_none(),
        "the running session holds its slot"
    );

    client.shutdown(std::net::Shutdown::Write).unwrap();
    read_to_close(&mut reader);
    assert!(
        limit.try_acquire(peer).is_some(),
        "the ended session freed its slot"
    );
}
