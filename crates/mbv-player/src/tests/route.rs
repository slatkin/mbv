//! The window video route start (add-gui-inline-video design D3, D5): a run
//! start asks the route Client for an mpv core and connects that core's socket
//! instead of starting an `mpv` child, and a run that plays on the route never
//! takes the pre-warmed headless child.
//!
//! The boundary mock is a real listener on a unique temp path, never a live mpv
//! core; every reply is injected, so no test waits.

use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64};

use super::*;
use crate::mpv_error::MpvError;
use crate::mpv_session::ipc::{HostKind, IpcSession};
use crate::mpv_session::spawn::{RunHost, Spawner, StartRequest, Started};
use crate::runtime::start_host;
use crate::window_route::start_window;

static SEQ: AtomicU64 = AtomicU64::new(0);

/// A listener on a unique temp path: a route core's socket, with no mpv process
/// behind it. The field keeps the listener open for the connecting start.
struct SocketFixture {
    path: PathBuf,
    _listener: UnixListener,
}

impl SocketFixture {
    fn fresh(tag: &str) -> Self {
        let seq = SEQ.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "mbv-route-test-{}-{tag}-{seq}.sock",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).expect("test socket listener");
        Self {
            path,
            _listener: listener,
        }
    }
}

impl Drop for SocketFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// The core request one test route received.
#[derive(Debug, PartialEq, Eq)]
struct AskedCore {
    socket_path: String,
    options: Vec<String>,
}

fn start_request(socket_path: &Path) -> StartRequest {
    StartRequest {
        program: "mpv".to_owned(),
        args: vec!["--idle=yes".to_owned(), "--no-terminal".to_owned()],
        socket_path: socket_path.to_path_buf(),
        attempts: 1,
        interval: Duration::ZERO,
    }
}

fn reply(run: u64, outcome: WindowVideoCoreOutcome) -> WindowVideoCoreReply {
    WindowVideoCoreReply { run, outcome }
}

/// A route that records each core request and hands the start a wait whose
/// channel already holds `replies`, so the start never waits.
fn route_answering(
    run: u64,
    replies: Vec<WindowVideoCoreReply>,
) -> (WindowRoute, Arc<Mutex<Vec<AskedCore>>>) {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&asked);
    let route = WindowRoute::new(move |socket_path, options| {
        sink.lock().unwrap().push(AskedCore {
            socket_path,
            options,
        });
        let (reply_tx, reply_rx) = mpsc::channel();
        for answer in replies.iter().cloned() {
            reply_tx.send(answer).expect("queued reply");
        }
        Some(WindowVideoCoreWait::new(run, reply_rx))
    });
    (route, asked)
}

/// The message of a route start failure, or a panic when the start connected.
fn route_failure(result: Result<Started, MpvError>) -> String {
    match result {
        Err(MpvError::Spawn(message)) => message,
        Ok(_) => panic!("the start must not connect"),
        Err(error) => panic!("expected a spawn failure, got {error:?}"),
    }
}

fn player_with_route() -> Player {
    let (event_tx, _event_rx) = mpsc::channel();
    let player = Player::new(
        String::new(),
        String::new(),
        false,
        false,
        false,
        false,
        SubtitlePrefs::default(),
        event_tx,
        None,
    );
    player.set_window_route(Some(WindowRoute::new(|_, _| None)));
    player
}

/// A pre-warmed session over a socket pair: the headless child the audio pipe
/// pre-warmed, with no mpv process behind it.
fn pre_warmed_session() -> (Mpv, bool) {
    let (ours, _peer) = UnixStream::pair().expect("socket pair");
    let session = IpcSession::with_host(ours, HostKind::Child).expect("session over a socket pair");
    (Mpv::for_test(session), false)
}

#[test]
fn a_ready_reply_connects_the_window_host() {
    let socket = SocketFixture::fresh("ready");
    let (route, asked) = route_answering(7, vec![reply(7, WindowVideoCoreOutcome::Ready)]);
    let request = start_request(&socket.path);

    let (host, _stream) = start_window(&route, &request, Duration::ZERO).expect("window start");

    assert!(matches!(host, RunHost::Window));
    assert_eq!(
        asked.lock().unwrap().as_slice(),
        [AskedCore {
            socket_path: socket.path.display().to_string(),
            options: request.args.clone(),
        }]
    );
}

#[test]
fn a_failed_reply_fails_the_start_with_the_route_named() {
    let socket = SocketFixture::fresh("failed");
    let (route, _asked) = route_answering(
        3,
        vec![reply(
            3,
            WindowVideoCoreOutcome::Failed {
                reason: "no render context".to_owned(),
            },
        )],
    );

    let message = route_failure(start_window(
        &route,
        &start_request(&socket.path),
        Duration::ZERO,
    ));

    assert!(message.starts_with("window video route: "), "{message}");
    assert!(message.contains("no render context"), "{message}");
}

#[test]
fn a_reply_for_another_run_is_dropped() {
    let socket = SocketFixture::fresh("other-run");
    let (route, _asked) = route_answering(
        2,
        vec![
            reply(
                1,
                WindowVideoCoreOutcome::Failed {
                    reason: "an older run".to_owned(),
                },
            ),
            reply(2, WindowVideoCoreOutcome::Ready),
        ],
    );

    let (host, _stream) =
        start_window(&route, &start_request(&socket.path), Duration::ZERO).expect("window start");

    assert!(matches!(host, RunHost::Window));
}

#[test]
fn a_silent_route_client_times_out() {
    let socket = SocketFixture::fresh("silent");
    let held = Arc::new(Mutex::new(Vec::<mpsc::Sender<WindowVideoCoreReply>>::new()));
    let sink = Arc::clone(&held);
    let route = WindowRoute::new(move |_, _| {
        let (reply_tx, reply_rx) = mpsc::channel();
        sink.lock().unwrap().push(reply_tx);
        Some(WindowVideoCoreWait::new(1, reply_rx))
    });

    let message = route_failure(start_window(
        &route,
        &start_request(&socket.path),
        Duration::ZERO,
    ));

    assert!(message.starts_with("window video route: "), "{message}");
}

#[test]
fn a_withdrawn_route_fails_the_start() {
    let socket = SocketFixture::fresh("withdrawn");
    let route = WindowRoute::new(|_, _| {
        let (_reply_tx, reply_rx) = mpsc::channel();
        Some(WindowVideoCoreWait::new(1, reply_rx))
    });

    let message = route_failure(start_window(
        &route,
        &start_request(&socket.path),
        Duration::ZERO,
    ));

    assert!(message.starts_with("window video route: "), "{message}");
}

#[test]
fn a_run_on_the_route_starts_no_child() {
    let socket = SocketFixture::fresh("no-child");
    let (route, _asked) = route_answering(1, vec![reply(1, WindowVideoCoreOutcome::Ready)]);
    let child_started = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&child_started);
    let spawner = Spawner::with_start(Box::new(move |_request| {
        flag.store(true, Ordering::Relaxed);
        Err(MpvError::Spawn(
            "a route run must start no child".to_owned(),
        ))
    }));

    let (host, _stream) =
        start_host(&spawner, Some(&route), start_request(&socket.path)).expect("window start");

    assert!(matches!(host, RunHost::Window));
    assert!(!child_started.load(Ordering::Relaxed));
}

#[test]
fn a_run_without_a_route_starts_a_child() {
    let child_started = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&child_started);
    let spawner = Spawner::with_start(Box::new(move |_request| {
        flag.store(true, Ordering::Relaxed);
        Err(MpvError::Spawn("stub child start".to_owned()))
    }));

    let message = route_failure(start_host(
        &spawner,
        None,
        start_request(Path::new("/nonexistent/mbv-route-test.sock")),
    ));

    assert_eq!(message, "stub child start");
    assert!(child_started.load(Ordering::Relaxed));
}

#[test]
fn an_audio_item_takes_no_route() {
    let player = player_with_route();

    let (route, _pre_warmed) = player.cold_start_hosts(true);

    assert!(route.is_none());
}

#[test]
fn a_video_run_on_the_route_drops_the_pre_warmed_child() {
    let player = player_with_route();
    *player.pre_warmed_mpv.lock().unwrap() = Some(pre_warmed_session());

    let (route, pre_warmed) = player.cold_start_hosts(false);

    assert!(route.is_some());
    assert!(pre_warmed.is_none());
    assert!(player.pre_warmed_mpv.lock().unwrap().is_none());
}

/// Contract: add-gui-inline-video design D5, D6 — a route the Owner ended is no
/// run host (PR 1134 review finding 4): its holder's connection closed or another
/// window holds it now, so the run starts its own child instead of failing on a
/// route nobody hosts.
#[test]
fn an_ended_route_takes_no_route() {
    let player = player_with_route();
    let live = Arc::new(AtomicBool::new(true));
    player.set_window_route(Some(
        WindowRoute::new(|_, _| None).while_live(Arc::clone(&live)),
    ));

    live.store(false, Ordering::Relaxed);

    let (route, _pre_warmed) = player.cold_start_hosts(false);

    assert!(route.is_none());
}
