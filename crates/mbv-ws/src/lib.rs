//! `Emby` websocket client transport.
//!
//! The reconnect loop, inbound `WsEvent` parsing, and the outbound `WsSender`
//! handle live here. Session semantics belong to `mbv-emby`; reconnect timing
//! comes from `mbv-net`.

use std::io::{ErrorKind, Read, Write};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use tungstenite::Message;

#[derive(Debug)]
pub enum OutboundMessage {
    Text(String),
    Flush(mpsc::Sender<()>),
    Shutdown,
}

#[derive(Clone, Debug)]
pub struct WsSender {
    tx: mpsc::Sender<OutboundMessage>,
    connected: Arc<AtomicBool>,
}

impl WsSender {
    pub fn send_text(&self, msg: String) -> Result<(), mpsc::SendError<OutboundMessage>> {
        self.tx.send(OutboundMessage::Text(msg))
    }

    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn flush(&self, timeout: Duration) -> bool {
        let (tx, rx) = mpsc::channel();
        if self.tx.send(OutboundMessage::Flush(tx)).is_err() {
            return false;
        }
        rx.recv_timeout(timeout).is_ok()
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(OutboundMessage::Shutdown);
    }
}

/// Drops queued text, answers queued flushes, and returns `true` when a
/// `Shutdown` was queued.
fn drop_stale_outbound(out_rx: &mpsc::Receiver<OutboundMessage>) -> bool {
    let mut shutdown = false;
    while let Ok(msg) = out_rx.try_recv() {
        match msg {
            OutboundMessage::Text(_) => {}
            OutboundMessage::Flush(tx) => {
                let _ = tx.send(());
            }
            OutboundMessage::Shutdown => shutdown = true,
        }
    }
    shutdown
}

/// Runs `drop_stale_outbound` and logs when it reports a queued `Shutdown`.
fn shutdown_queued(out_rx: &mpsc::Receiver<OutboundMessage>) -> bool {
    let queued = drop_stale_outbound(out_rx);
    if queued {
        tracing::info!(name: "ws.connection.shutdown", target: "ws", "shutdown queued while disconnected");
    }
    queued
}

#[derive(Debug)]
pub enum WsEvent {
    Play {
        item_ids: Vec<String>,
        play_now: bool,
        start_position_ticks: i64,
        /// Index into `item_ids` of the first item to play; preceding items are
        /// already-queued but not current.
        start_index: usize,
    },
    Stop,
    Pause,
    Unpause,
    TogglePause,
    NextTrack,
    PreviousTrack,
    Seek(i64),         // absolute, ticks
    SeekRelative(f64), // relative, seconds
    SetVolume(i64),
    VolumeUp,
    VolumeDown,
    SetMute(bool),
    ToggleMute,
    SetAudio(i64),
    SetSub(i64),
    UserDataChanged,
}

fn parse(text: &str) -> Option<WsEvent> {
    let v: Value = serde_json::from_str(text).ok()?;
    let msg_type = v["MessageType"].as_str()?;
    tracing::debug!(name: "ws.message.received", target: "ws", message_type = msg_type, "inbound message");

    match msg_type {
        "Play" => parse_play(&v["Data"]),
        "Playstate" => parse_playstate(&v["Data"]),
        "GeneralCommand" => parse_general_command(&v["Data"]),
        "UserDataChanged" => Some(WsEvent::UserDataChanged),
        _ => None,
    }
}

fn parse_play(data: &Value) -> Option<WsEvent> {
    // Case-insensitive key search ("ItemIds", "itemIds", etc.)
    let ids_value = data.as_object().and_then(|obj| {
        obj.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("itemids"))
            .map(|(_, v)| v)
    });
    let item_ids: Vec<String> = ids_value
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .or_else(|| v.as_i64().map(|n| n.to_string()))
                        .or_else(|| v.as_u64().map(|n| n.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    if item_ids.is_empty() {
        tracing::warn!(name: "ws.play.invalid", target: "ws", "play message has no item ids");
        return None;
    }
    let play_now = data["PlayCommand"].as_str().unwrap_or("PlayNow") == "PlayNow";
    let start_position_ticks = data["StartPositionTicks"].as_i64().unwrap_or(0);
    let start_index =
        usize::try_from(data["StartIndex"].as_u64().unwrap_or(0)).unwrap_or(usize::MAX);
    Some(WsEvent::Play {
        item_ids,
        play_now,
        start_position_ticks,
        start_index,
    })
}

fn parse_playstate(data: &Value) -> Option<WsEvent> {
    let cmd = data["Command"].as_str().unwrap_or("");
    tracing::debug!(name: "ws.playstate.received", target: "ws", command = cmd, "playstate command");
    match cmd {
        "Stop" => Some(WsEvent::Stop),
        "Pause" => Some(WsEvent::Pause),
        "Unpause" => Some(WsEvent::Unpause),
        "PlayPause" => Some(WsEvent::TogglePause),
        "NextTrack" => Some(WsEvent::NextTrack),
        "PreviousTrack" => Some(WsEvent::PreviousTrack),
        "Seek" => Some(WsEvent::Seek(
            data["SeekPositionTicks"].as_i64().unwrap_or(0),
        )),
        "Rewind" => Some(WsEvent::SeekRelative(-10.0)),
        "FastForward" => Some(WsEvent::SeekRelative(10.0)),
        other => {
            tracing::warn!(name: "ws.playstate.unhandled", target: "ws", command = other, "unhandled playstate command");
            None
        }
    }
}

fn parse_general_command(data: &Value) -> Option<WsEvent> {
    let name = data["Name"].as_str().unwrap_or("");
    tracing::debug!(name: "ws.command.received", target: "ws", command = name, "general command");
    match name {
        "PlayPause" => Some(WsEvent::TogglePause),
        "SetVolume" => {
            let vol = data["Arguments"]["Volume"]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .or_else(|| data["Arguments"]["Volume"].as_i64())
                .unwrap_or(50);
            Some(WsEvent::SetVolume(vol))
        }
        "VolumeUp" => Some(WsEvent::VolumeUp),
        "VolumeDown" => Some(WsEvent::VolumeDown),
        "Mute" => Some(WsEvent::SetMute(true)),
        "Unmute" => Some(WsEvent::SetMute(false)),
        "ToggleMute" => Some(WsEvent::ToggleMute),
        "SetAudioStreamIndex" => {
            let idx = data["Arguments"]["Index"]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .or_else(|| data["Arguments"]["Index"].as_i64())
                .unwrap_or(0);
            Some(WsEvent::SetAudio(idx))
        }
        "SetSubtitleStreamIndex" => {
            let idx = data["Arguments"]["Index"]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .or_else(|| data["Arguments"]["Index"].as_i64())
                .unwrap_or(-1);
            Some(WsEvent::SetSub(idx))
        }
        other => {
            tracing::warn!(name: "ws.command.unhandled", target: "ws", command = other, "unhandled general command");
            None
        }
    }
}

/// Starts the connection thread. Each inbound event goes to `emit`; when it
/// returns `false` the receiver is gone and the thread ends.
#[must_use]
pub fn start(ws_url: String, emit: impl Fn(WsEvent) -> bool + Send + 'static) -> WsSender {
    let (out_tx, out_rx) = mpsc::channel::<OutboundMessage>();
    let connected = Arc::new(AtomicBool::new(false));
    let connected_bg = Arc::clone(&connected);
    thread::spawn(move || reconnect_loop(&ws_url, &emit, &out_rx, &connected_bg));
    WsSender {
        tx: out_tx,
        connected,
    }
}

type WsSocket = tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>;

#[derive(Debug, PartialEq)]
enum ConnectionResult {
    Reconnect,
    Shutdown,
    EventReceiverClosed,
}

fn reconnect_loop(
    ws_url: &str,
    emit: &dyn Fn(WsEvent) -> bool,
    out_rx: &mpsc::Receiver<OutboundMessage>,
    connected: &Arc<AtomicBool>,
) {
    let mut backoff_secs: u64 = 1;
    loop {
        connected.store(false, Ordering::Relaxed);
        tracing::info!(name: "ws.connection.starting", target: "ws", "connecting");
        match tungstenite::connect(ws_url) {
            Ok((mut socket, _)) => {
                // Successful connection — reset backoff.
                backoff_secs = 1;
                prepare_connection(&socket);
                if shutdown_queued(out_rx) {
                    let _ = socket.close(None);
                    return;
                }
                connected.store(true, Ordering::Relaxed);
                let result = run_connection(&mut socket, out_rx, emit, KEEPALIVE_INTERVAL);
                if result == ConnectionResult::EventReceiverClosed {
                    return;
                }
                connected.store(false, Ordering::Relaxed);
                if result == ConnectionResult::Shutdown {
                    tracing::info!(name: "ws.connection.shutdown", target: "ws", "shutdown requested");
                    return;
                }
            }
            Err(e) => {
                tracing::warn!(name: "ws.connection.failed", target: "ws", error = %e, "connect failed");
            }
        }
        if shutdown_queued(out_rx) {
            return;
        }
        // M3: Exponential backoff with jitter, max 60s.
        mbv_net::reconnect_backoff_sleep(&mut backoff_secs, mbv_net::ReconnectTarget::Ws);
        if shutdown_queued(out_rx) {
            return;
        }
    }
}

fn prepare_connection(socket: &WsSocket) {
    // Short read timeout so we can drain outbound messages between reads.
    let timeout = Some(Duration::from_millis(100));
    match socket.get_ref() {
        tungstenite::stream::MaybeTlsStream::Plain(tcp) => {
            let _ = tcp.set_read_timeout(timeout);
        }
        tungstenite::stream::MaybeTlsStream::NativeTls(tls) => {
            let _ = tls.get_ref().set_read_timeout(timeout);
        }
        _ => {}
    }
    tracing::info!(name: "ws.connection.connected", target: "ws", "connected");
}

const PING_INTERVAL: Duration = Duration::from_secs(20);
const PONG_TIMEOUT: Duration = Duration::from_secs(45);
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(30);
const KEEPALIVE_FRAME: &str = r#"{"MessageType":"KeepAlive"}"#;

fn run_connection<S: Read + Write>(
    socket: &mut tungstenite::WebSocket<S>,
    out_rx: &mpsc::Receiver<OutboundMessage>,
    emit: &dyn Fn(WsEvent) -> bool,
    keepalive_interval: Duration,
) -> ConnectionResult {
    let mut last_activity = Instant::now();
    let mut last_ping = Instant::now();
    let mut last_keepalive = Instant::now();

    loop {
        match drain_outbound(socket, out_rx) {
            OutboundResult::Continue => {}
            OutboundResult::Reconnect => return ConnectionResult::Reconnect,
            OutboundResult::Shutdown => return ConnectionResult::Shutdown,
        }
        if !send_heartbeat(socket, &mut last_ping, PING_INTERVAL) {
            return ConnectionResult::Reconnect;
        }
        if !send_keepalive(socket, &mut last_keepalive, keepalive_interval) {
            return ConnectionResult::Reconnect;
        }
        if connection_timed_out(last_activity, PONG_TIMEOUT) {
            return ConnectionResult::Reconnect;
        }
        match read_message(socket, emit, &mut last_activity) {
            ReadResult::Continue => {}
            ReadResult::Reconnect => return ConnectionResult::Reconnect,
            ReadResult::EventReceiverClosed => return ConnectionResult::EventReceiverClosed,
        }
    }
}

enum OutboundResult {
    Continue,
    Reconnect,
    Shutdown,
}

fn drain_outbound<S: Read + Write>(
    socket: &mut tungstenite::WebSocket<S>,
    out_rx: &mpsc::Receiver<OutboundMessage>,
) -> OutboundResult {
    while let Ok(msg) = out_rx.try_recv() {
        match msg {
            OutboundMessage::Text(msg) => {
                if socket.send(Message::Text(msg.into())).is_err() {
                    tracing::warn!(name: "ws.message.send_failed", target: "ws", "send failed; reconnecting");
                    return OutboundResult::Reconnect;
                }
            }
            OutboundMessage::Flush(tx) => {
                let _ = tx.send(());
            }
            OutboundMessage::Shutdown => return OutboundResult::Shutdown,
        }
    }
    OutboundResult::Continue
}

fn send_heartbeat<S: Read + Write>(
    socket: &mut tungstenite::WebSocket<S>,
    last_ping: &mut Instant,
    interval: Duration,
) -> bool {
    if last_ping.elapsed() < interval {
        return true;
    }
    if socket.send(Message::Ping(vec![].into())).is_err() {
        tracing::warn!(name: "ws.heartbeat.failed", target: "ws", "ping send failed; reconnecting");
        return false;
    }
    *last_ping = Instant::now();
    true
}

fn send_keepalive<S: Read + Write>(
    socket: &mut tungstenite::WebSocket<S>,
    last_keepalive: &mut Instant,
    interval: Duration,
) -> bool {
    if last_keepalive.elapsed() < interval {
        return true;
    }
    if socket.send(Message::Text(KEEPALIVE_FRAME.into())).is_err() {
        tracing::warn!(name: "ws.keepalive.failed", target: "ws", "keepalive send failed; reconnecting");
        return false;
    }
    *last_keepalive = Instant::now();
    true
}

fn connection_timed_out(last_activity: Instant, timeout: Duration) -> bool {
    if last_activity.elapsed() < timeout {
        return false;
    }
    tracing::warn!(name: "ws.connection.timed_out", target: "ws", timeout_secs = last_activity.elapsed().as_secs_f64(), "no response; reconnecting");
    true
}

enum ReadResult {
    Continue,
    Reconnect,
    EventReceiverClosed,
}

fn read_message<S: Read + Write>(
    socket: &mut tungstenite::WebSocket<S>,
    emit: &dyn Fn(WsEvent) -> bool,
    last_activity: &mut Instant,
) -> ReadResult {
    match socket.read() {
        Ok(Message::Text(txt)) => {
            *last_activity = Instant::now();
            if let Some(ev) = parse(&txt)
                && !emit(ev)
            {
                return ReadResult::EventReceiverClosed;
            }
        }
        Ok(Message::Ping(data)) => {
            *last_activity = Instant::now();
            let _ = socket.send(Message::Pong(data));
        }
        Ok(Message::Pong(_)) => *last_activity = Instant::now(),
        Ok(Message::Close(_)) => {
            tracing::info!(name: "ws.connection.closed", target: "ws", "closed by server; reconnecting");
            return ReadResult::Reconnect;
        }
        Err(tungstenite::Error::Io(e))
            if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::TimedOut => {}
        Err(e) => {
            tracing::warn!(name: "ws.connection.failed", target: "ws", error = %e, "connection error; reconnecting");
            return ReadResult::Reconnect;
        }
        _ => {}
    }
    ReadResult::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn parse_msg(text: &str) -> Option<WsEvent> {
        parse(text)
    }

    // ── Play ─────────────────────────────────────────────────────────────────

    #[test]
    fn play_parses_item_ids_and_play_now() {
        let msg = r#"{"MessageType":"Play","Data":{"ItemIds":["a","b"],"PlayCommand":"PlayNow","StartPositionTicks":0}}"#;
        let ev = parse_msg(msg).unwrap();
        if let WsEvent::Play {
            item_ids,
            play_now,
            start_position_ticks,
            start_index,
        } = ev
        {
            assert_eq!(item_ids, vec!["a", "b"]);
            assert!(play_now);
            assert_eq!(start_position_ticks, 0);
            assert_eq!(start_index, 0);
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn play_play_now_false_for_next() {
        let msg = r#"{"MessageType":"Play","Data":{"ItemIds":["x"],"PlayCommand":"PlayNext"}}"#;
        if let WsEvent::Play { play_now, .. } = parse_msg(msg).unwrap() {
            assert!(!play_now);
        } else {
            panic!();
        }
    }

    #[test]
    fn play_start_position_ticks() {
        let msg =
            r#"{"MessageType":"Play","Data":{"ItemIds":["x"],"StartPositionTicks":50000000}}"#;
        if let WsEvent::Play {
            start_position_ticks,
            ..
        } = parse_msg(msg).unwrap()
        {
            assert_eq!(start_position_ticks, 50_000_000);
        } else {
            panic!();
        }
    }

    #[test]
    fn play_start_index_parsed() {
        let msg = r#"{"MessageType":"Play","Data":{"ItemIds":["a","b","c"],"StartIndex":2}}"#;
        if let WsEvent::Play { start_index, .. } = parse_msg(msg).unwrap() {
            assert_eq!(start_index, 2);
        } else {
            panic!();
        }
    }

    #[rstest]
    #[case::play_empty_item_ids_returns_none(r#"{"MessageType":"Play","Data":{"ItemIds":[]}}"#)]
    #[case::playstate_unknown_command_returns_none(
        r#"{"MessageType":"Playstate","Data":{"Command":"FlyToMoon"}}"#
    )]
    #[case::general_command_unknown_returns_none(
        r#"{"MessageType":"GeneralCommand","Data":{"Name":"SomethingUnknown"}}"#
    )]
    #[case::unknown_message_type_returns_none(r#"{"MessageType":"SomethingElse"}"#)]
    #[case::malformed_json_returns_none("not json")]
    #[case::missing_message_type_returns_none(r#"{"Data":{}}"#)]
    fn parse_msg_returns_none(#[case] msg: &str) {
        assert!(parse_msg(msg).is_none());
    }

    #[test]
    fn play_item_ids_case_insensitive_key() {
        let msg = r#"{"MessageType":"Play","Data":{"itemIds":["z"]}}"#;
        if let Some(WsEvent::Play { item_ids, .. }) = parse_msg(msg) {
            assert_eq!(item_ids, vec!["z"]);
        } else {
            panic!();
        }
    }

    // ── Playstate ────────────────────────────────────────────────────────────

    #[test]
    fn playstate_seek_absolute() {
        let msg = r#"{"MessageType":"Playstate","Data":{"Command":"Seek","SeekPositionTicks":100000000}}"#;
        assert!(matches!(parse_msg(msg), Some(WsEvent::Seek(100_000_000))));
    }

    #[test]
    fn playstate_rewind() {
        let msg = r#"{"MessageType":"Playstate","Data":{"Command":"Rewind"}}"#;
        if let Some(WsEvent::SeekRelative(s)) = parse_msg(msg) {
            assert!((s + 10.0).abs() < f64::EPSILON);
        } else {
            panic!();
        }
    }

    #[test]
    fn playstate_fast_forward() {
        let msg = r#"{"MessageType":"Playstate","Data":{"Command":"FastForward"}}"#;
        if let Some(WsEvent::SeekRelative(s)) = parse_msg(msg) {
            assert!((s - 10.0).abs() < f64::EPSILON);
        } else {
            panic!();
        }
    }

    // ── GeneralCommand ───────────────────────────────────────────────────────

    #[test]
    fn general_command_set_volume_string() {
        let msg = r#"{"MessageType":"GeneralCommand","Data":{"Name":"SetVolume","Arguments":{"Volume":"80"}}}"#;
        assert!(matches!(parse_msg(msg), Some(WsEvent::SetVolume(80))));
    }

    #[test]
    fn general_command_set_volume_number() {
        let msg = r#"{"MessageType":"GeneralCommand","Data":{"Name":"SetVolume","Arguments":{"Volume":75}}}"#;
        assert!(matches!(parse_msg(msg), Some(WsEvent::SetVolume(75))));
    }

    #[test]
    fn general_command_volume_up() {
        let msg = r#"{"MessageType":"GeneralCommand","Data":{"Name":"VolumeUp"}}"#;
        assert!(matches!(parse_msg(msg), Some(WsEvent::VolumeUp)));
    }

    #[test]
    fn general_command_volume_down() {
        let msg = r#"{"MessageType":"GeneralCommand","Data":{"Name":"VolumeDown"}}"#;
        assert!(matches!(parse_msg(msg), Some(WsEvent::VolumeDown)));
    }

    #[test]
    fn general_command_mute_controls() {
        let mute = r#"{"MessageType":"GeneralCommand","Data":{"Name":"Mute"}}"#;
        let unmute = r#"{"MessageType":"GeneralCommand","Data":{"Name":"Unmute"}}"#;
        let toggle = r#"{"MessageType":"GeneralCommand","Data":{"Name":"ToggleMute"}}"#;
        assert!(matches!(parse_msg(mute), Some(WsEvent::SetMute(true))));
        assert!(matches!(parse_msg(unmute), Some(WsEvent::SetMute(false))));
        assert!(matches!(parse_msg(toggle), Some(WsEvent::ToggleMute)));
    }

    #[test]
    fn general_command_stream_indices() {
        let audio = r#"{"MessageType":"GeneralCommand","Data":{"Name":"SetAudioStreamIndex","Arguments":{"Index":"2"}}}"#;
        let sub = r#"{"MessageType":"GeneralCommand","Data":{"Name":"SetSubtitleStreamIndex","Arguments":{"Index":3}}}"#;
        assert!(matches!(parse_msg(audio), Some(WsEvent::SetAudio(2))));
        assert!(matches!(parse_msg(sub), Some(WsEvent::SetSub(3))));
    }

    #[test]
    fn general_command_negative_subtitle_index_disables_subtitles() {
        let msg = r#"{"MessageType":"GeneralCommand","Data":{"Name":"SetSubtitleStreamIndex","Arguments":{"Index":-1}}}"#;
        assert!(matches!(parse_msg(msg), Some(WsEvent::SetSub(-1))));
    }

    // ── Other message types ──────────────────────────────────────────────────

    #[test]
    fn flush_acknowledges_without_a_connection() {
        let (tx, rx) = mpsc::channel();
        let sender = WsSender {
            tx,
            connected: Arc::new(AtomicBool::new(false)),
        };
        std::thread::spawn(move || {
            if let Ok(OutboundMessage::Flush(done)) = rx.recv() {
                let _ = done.send(());
            }
        });
        assert!(sender.flush(Duration::from_millis(100)));
    }

    #[test]
    fn drop_stale_outbound_discards_text_but_preserves_flush() {
        let (tx, rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        tx.send(OutboundMessage::Text("stale".into())).unwrap();
        tx.send(OutboundMessage::Flush(done_tx)).unwrap();

        drop_stale_outbound(&rx);

        done_rx.recv_timeout(Duration::from_millis(100)).unwrap();
        rx.try_recv().unwrap_err();
    }

    #[test]
    fn drop_stale_outbound_reports_a_queued_shutdown_among_stale_text() {
        let (tx, rx) = mpsc::channel();
        tx.send(OutboundMessage::Text("stale".into())).unwrap();
        tx.send(OutboundMessage::Shutdown).unwrap();
        tx.send(OutboundMessage::Text("stale again".into()))
            .unwrap();

        assert!(drop_stale_outbound(&rx));
    }

    // ── Connection loop over an in-memory socket ─────────────────────────────

    /// In-memory stream: reads replay `input`, then report end of stream;
    /// writes collect into `written`. No socket, no port.
    struct MemoryStream {
        input: std::io::Cursor<Vec<u8>>,
        written: Vec<u8>,
    }

    impl Read for MemoryStream {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.input.read(buf)
        }
    }

    impl Write for MemoryStream {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// A masked text frame with an all-zero mask key, so the payload stays
    /// readable. A server-role socket requires masked client frames.
    fn masked_text_frame(payload: &str) -> Vec<u8> {
        let len = u8::try_from(payload.len()).expect("short test payload");
        let mut frame = vec![0x81, 0x80 | len, 0, 0, 0, 0];
        frame.extend_from_slice(payload.as_bytes());
        frame
    }

    /// Runs one connection over `input`; returns the result and every byte written.
    fn run_over(
        input: Vec<u8>,
        keepalive_interval: Duration,
        emit: &dyn Fn(WsEvent) -> bool,
    ) -> (ConnectionResult, String) {
        let stream = MemoryStream {
            input: std::io::Cursor::new(input),
            written: Vec::new(),
        };
        let mut socket = tungstenite::WebSocket::from_raw_socket(
            stream,
            tungstenite::protocol::Role::Server,
            None,
        );
        let (_out_tx, out_rx) = mpsc::channel::<OutboundMessage>();
        let result = run_connection(&mut socket, &out_rx, emit, keepalive_interval);
        let written = String::from_utf8_lossy(&socket.get_ref().written).into_owned();
        (result, written)
    }

    fn user_data_changed_frame() -> Vec<u8> {
        masked_text_frame(r#"{"MessageType":"UserDataChanged"}"#)
    }

    #[rstest]
    #[case::due_interval_sends_keepalive(Duration::ZERO, true)]
    #[case::interval_not_elapsed_sends_nothing(Duration::from_secs(3600), false)]
    fn keepalive_is_sent_only_when_due(#[case] interval: Duration, #[case] sent: bool) {
        let (_, written) = run_over(user_data_changed_frame(), interval, &|_: WsEvent| true);
        assert_eq!(written.contains(KEEPALIVE_FRAME), sent);
    }

    #[test]
    fn a_sink_that_returns_false_ends_the_connection_cleanly() {
        let (result, _) = run_over(
            user_data_changed_frame(),
            Duration::from_secs(3600),
            &|_: WsEvent| false,
        );
        assert_eq!(result, ConnectionResult::EventReceiverClosed);
    }
}
