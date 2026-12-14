//! The launch's window focus request (design D16 to D18 of
//! `add-gui-inline-video`): one `FocusGuiWindow` over an Owner-action
//! connection, and the answer that decides focused, no window, or continue.

use super::super::owner_actions::request_gui_window_focus;
use super::*;

/// The launch's activation token, distinct from any other test value.
const LAUNCH_ACTIVATION_TOKEN: &str = "launch-activation-token-4b1d";

/// Serves one focus request on the peer end of a socket pair: the Owner's
/// Hello advertising `capabilities`, the initial state once the launch's Hello
/// arrives, and `reply` once a command arrives. Returns the launch's end of
/// the pair and the command the peer received — `None` when the launch sent
/// none before it closed.
fn serve_focus_request(
    capabilities: &[&str],
    reply: Option<CtrlEvent>,
) -> (UnixStream, std::thread::JoinHandle<Option<CtrlCmd>>) {
    let (client, daemon) = UnixStream::pair().unwrap();
    let advertised: Vec<String> = capabilities
        .iter()
        .map(|held| (*held).to_string())
        .collect();
    let peer = std::thread::spawn(move || {
        let mut writer = daemon.try_clone().unwrap();
        let mut reader = BufReader::new(daemon);
        let mut hello = CtrlHello::current();
        hello.capabilities.extend(advertised);
        writeln!(
            writer,
            "{}",
            serde_json::to_string(&CtrlEvent::Hello(hello)).unwrap()
        )
        .unwrap();
        let mut request = String::new();
        reader.read_line(&mut request).unwrap();
        if request.is_empty() {
            return None;
        }
        writeln!(
            writer,
            "{}",
            serde_json::to_string(&CtrlEvent::UnifiedQueueState(UnifiedQueueStateData {
                queue: None,
                start_slot: None,
                status: PlayerStatus::default(),
                slots: Vec::new(),
                active_slot: None,
                revision: 0,
                source: QueueSource::Unknown,
                lineage: mbv_queue::QueueLineage::default(),
                in_flight_transition: None,
                queued_latest_transition: None,
            }))
            .unwrap()
        )
        .unwrap();
        let mut command = String::new();
        reader.read_line(&mut command).unwrap();
        let command = serde_json::from_str::<CtrlCmd>(&command).ok();
        if let Some(reply) = reply {
            writeln!(writer, "{}", serde_json::to_string(&reply).unwrap()).unwrap();
        }
        command
    });
    (client, peer)
}

/// Contract: design D17 and D18 — the Owner's `GuiWindowFocused` answer means
/// the attached window came forward, so the launch opens no window, and the
/// request carried the launch's token and pin.
#[test]
fn a_focused_answer_opens_no_window() {
    let (client, peer) = serve_focus_request(
        &[mbv_ctrl::CTRL_CAP_SINGLE_GUI_WINDOW],
        Some(CtrlEvent::GuiWindowFocused),
    );
    let mut reader = BufReader::new(SocketStream::Unix(client));
    let outcome = request_gui_window_focus(
        &mut reader,
        Some(LAUNCH_ACTIVATION_TOKEN.to_string()),
        true,
        || Ok("control-token".to_string()),
    )
    .unwrap();
    drop(reader);
    let sent = peer.join().unwrap();
    assert_eq!(outcome, FocusGuiWindowOutcome::Focused);
    assert!(
        matches!(
            sent,
            Some(CtrlCmd::FocusGuiWindow {
                activation_token: Some(token),
                pin: true,
            }) if token == LAUNCH_ACTIVATION_TOKEN
        ),
        "the launch must send its own token and pin in FocusGuiWindow"
    );
}

/// Contract: design D17 — with no GUI window attached the Owner answers
/// `NoGuiWindow`, so the launch opens its own window.
#[test]
fn no_window_answer_opens_the_launch_window() {
    let (client, peer) = serve_focus_request(
        &[mbv_ctrl::CTRL_CAP_SINGLE_GUI_WINDOW],
        Some(CtrlEvent::NoGuiWindow),
    );
    let mut reader = BufReader::new(SocketStream::Unix(client));
    let outcome =
        request_gui_window_focus(&mut reader, None, false, || Ok("control-token".to_string()))
            .unwrap();
    drop(reader);
    let sent = peer.join().unwrap();
    assert_eq!(outcome, FocusGuiWindowOutcome::NoWindow);
    assert!(
        matches!(
            sent,
            Some(CtrlCmd::FocusGuiWindow {
                activation_token: None,
                pin: false,
            })
        ),
        "a launch with no token and no pin must send neither"
    );
}

/// Contract: spec `ctrl-protocol` "A launch meets an Owner without the
/// capability" — an Owner whose Hello lacks `single-gui-window` is never sent
/// the command, and the launch opens its own window.
#[test]
fn an_owner_without_the_capability_opens_the_launch_window() {
    let (client, peer) = serve_focus_request(&[], None);
    let mut reader = BufReader::new(SocketStream::Unix(client));
    let outcome =
        request_gui_window_focus(&mut reader, None, false, || Ok("control-token".to_string()))
            .unwrap();
    drop(reader);
    let sent = peer.join().unwrap();
    assert_eq!(outcome, FocusGuiWindowOutcome::Continue);
    assert!(
        sent.is_none(),
        "an Owner without single-gui-window must receive no focus request"
    );
}

/// Contract: design D18 and D19 — the Owner's focus request reaches the Client
/// as its own event with the second launch's token intact. This read loop keeps
/// no window state, so the request is all it forwards.
#[test]
fn the_owner_focus_request_carries_its_activation_token() {
    let status = Arc::new(Mutex::new(status_with_idx(0)));
    let unified_queue = Arc::new(Mutex::new(None));
    let (tx, rx) = mpsc::channel();

    apply_ctrl_event(
        CtrlEvent::FocusWindow {
            activation_token: Some(LAUNCH_ACTIVATION_TOKEN.to_string()),
        },
        &status,
        &unified_queue,
        &tx,
        &Arc::new(Mutex::new(std::collections::HashMap::new())),
        true,
    );

    assert!(matches!(
        rx.try_recv(),
        Ok(PlayerEvent::FocusWindow { activation_token })
            if activation_token.as_deref() == Some(LAUNCH_ACTIVATION_TOKEN)
    ));
}

/// Contract: design D16 — the refusal reaches the Client as its own event, and
/// the line is reported as the refusal, so the connection the Owner closes with
/// it adds no connection-lost event after the window's quit edge.
#[test]
fn the_refusal_is_its_own_event_and_ends_the_connection_silently() {
    let status = Arc::new(Mutex::new(status_with_idx(0)));
    let unified_queue = Arc::new(Mutex::new(None));
    let playback_output = Arc::new(Mutex::new(None));
    let pending_playback = Arc::new(Mutex::new(std::collections::HashMap::new()));
    let (shutdown_request, _shutdown_rx) = mpsc::channel();
    let (tx, rx) = mpsc::channel();
    let line = serde_json::to_string(&CtrlEvent::Disconnected {
        reason: DisconnectReason::GuiWindowAlreadyOpen,
    })
    .unwrap();

    let close = handle_remote_line(
        &line,
        &status,
        &unified_queue,
        &playback_output,
        &pending_playback,
        &Arc::new(Mutex::new(Some(shutdown_request))),
        &tx,
    );

    assert_eq!(close, RemoteLine::WindowRefused);
    assert!(matches!(
        rx.try_recv(),
        Ok(PlayerEvent::GuiWindowAlreadyOpen)
    ));
}
