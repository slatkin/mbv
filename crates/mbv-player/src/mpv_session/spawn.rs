//! Child-process spawn arguments (design D4 of `mpv-child-process`).
//!
//! `spawn_args` turns the option list that the embedded client used to set
//! through libmpv into `mpv` command-line arguments with the same values. The
//! child-process backend starts the child with this list.
//!
//! The module also holds the hosts one run can drive (design D4 of
//! `mpv-child-process`, D2 of `add-gui-inline-video`, D3 of
//! `add-android-tv-app`): the `mpv` child it starts, the window route's core,
//! and the in-process `libmpv` instance it only connects to.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, ErrorKind};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child as ProcessChild, ChildStderr, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use crate::mpv_error::MpvError;
use crate::mpv_session::ipc::HostKind;
use crate::runtime::MpvRunConfig;

/// How many connect attempts one start makes before it fails, and how long it
/// waits between them (design D4). mpv creates its socket some time after it
/// starts, so the first tries can find no path yet. Production uses these; the
/// tests in `mpv_session/ipc/tests.rs` pass their own zero interval.
pub(crate) const CONNECT_ATTEMPTS: u32 = 250;
pub(crate) const CONNECT_INTERVAL: Duration = Duration::from_millis(20);

/// One child-start request: the program, its arguments, and the socket that
/// appears once it serves them.
pub(crate) struct StartRequest {
    /// The program to start. Production passes `"mpv"`, so a missing program
    /// names `mpv` in the start error (design D7).
    pub(crate) program: String,
    pub(crate) args: Vec<String>,
    pub(crate) socket_path: PathBuf,
    pub(crate) attempts: u32,
    pub(crate) interval: Duration,
}

/// The work one start request performs. Production starts the `mpv` program;
/// tests substitute a stub, so no mpv process runs (design D9).
pub(crate) type StartFn = Box<dyn Fn(StartRequest) -> Result<Started, MpvError> + Send + 'static>;

/// The one long-lived child spawner, owned by the player controller.
///
/// A child carries `PR_SET_PDEATHSIG`, which fires when the *thread* that
/// started it ends (design D5). Starting a child on the caller's thread would
/// tie it to a short-lived thread (for example the daemon start-up thread that
/// calls `pre_warm`). One long-lived thread starts every child instead, so a
/// child lives as long as the spawner and no longer.
///
/// `pre_warm` and the on-demand start in `run_player_thread` both start their
/// child through the same spawner (design D5).
pub(crate) struct Spawner {
    requests: mpsc::Sender<(StartRequest, mpsc::Sender<Result<Started, MpvError>>)>,
    /// The host socket this spawner connects to instead of starting a program,
    /// when a caller supplied one (`add-android-tv-app` design D3).
    external_socket: Option<PathBuf>,
}

impl Spawner {
    /// The production spawner: the worker runs `Child::start` for `"mpv"`.
    pub(crate) fn new() -> Self {
        Self::with_start(Box::new(|request| {
            Child::start(
                &request.program,
                &request.args,
                &request.socket_path,
                request.attempts,
                request.interval,
            )
        }))
    }

    /// A spawner whose worker runs `start` instead of the `mpv` program (a
    /// test passes a stub; design D9).
    pub(crate) fn with_start(start: StartFn) -> Self {
        let (requests, receiver) =
            mpsc::channel::<(StartRequest, mpsc::Sender<Result<Started, MpvError>>)>();
        let _worker = thread::spawn(move || {
            while let Ok((request, reply)) = receiver.recv() {
                let _ = reply.send(start(request));
            }
        });
        Self {
            requests,
            external_socket: None,
        }
    }

    /// The in-process spawner: its worker connects to the host that serves
    /// `socket_path` instead of starting a program, so a run on it owns no
    /// process (`add-android-tv-app` design D3). The request's program, its
    /// arguments, and its own socket path are unused.
    pub(crate) fn in_process(socket_path: PathBuf) -> Self {
        let connect_to = socket_path.clone();
        Self {
            external_socket: Some(socket_path),
            ..Self::with_start(Box::new(move |request| {
                InProcess::start(&connect_to, request.attempts, request.interval)
            }))
        }
    }

    /// The socket this spawner connects to instead of starting a program, when
    /// it drives a host another process serves. `None` for the child and
    /// window-route hosts.
    pub(crate) fn external_socket(&self) -> Option<&Path> {
        self.external_socket.as_deref()
    }

    /// Starts one child on the spawner thread and returns it to the caller.
    ///
    /// # Errors
    ///
    /// Returns `MpvError::Spawn` only when the spawner thread is gone; a start
    /// fault comes back from `start` as its own `MpvError`.
    pub(crate) fn start(&self, request: StartRequest) -> Result<Started, MpvError> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send((request, reply_tx))
            .map_err(|error| MpvError::Spawn(format!("mpv spawner is gone: {error}")))?;
        reply_rx
            .recv()
            .map_err(|error| MpvError::Spawn(format!("mpv spawner stopped: {error}")))?
    }
}

/// The path and script inputs that `init_mpv` resolves before it starts the
/// child. `spawn_args` stays a pure function of these values and the run
/// config: it reads no environment and touches no filesystem. `init_mpv`
/// keeps the filesystem work (`prepare_mpv_config_dir`,
/// `prepare_ipc_socket`) and hands the resolved values in.
pub(crate) struct SpawnPaths<'a> {
    /// The IPC socket path; also the value of `--input-ipc-server`, so user
    /// tools that talk to that socket keep working.
    pub(crate) ipc_path: &'a str,
    /// The mbv-owned config directory that `prepare_mpv_config_dir` filled.
    pub(crate) config_dir: &'a Path,
    /// The overlay script and its font directory, when mbv hands mpv its own
    /// overlay scripts (the `use_mpv_config` case with scripts enabled).
    pub(crate) overlay: Option<(&'a Path, &'a Path)>,
}

/// The command line for one `mpv` child process.
///
/// mpv's `mpv_create` (`player/client.c`) applies the `[libmpv]` profile from
/// `etc/builtin.conf` (checked at mpv 0.41) before `mpv_initialize`, and the
/// `mpv` program never applies that profile. The profile sets these defaults
/// for an embedded client, with the program default in parentheses:
///
/// - `config=no` (yes): mbv passes `--config=yes` with its own
///   `--config-dir`, so the child loads the same sanitized config that the
///   embedded client loaded. Nothing extra to restore.
/// - `idle=yes` (no): restored with `--idle=yes`. The child must stay alive
///   with no file and wait for IPC commands.
/// - `terminal=no` (yes): restored with `--no-terminal`.
/// - `input-terminal=no` (yes): restored, so the child never reads key
///   events from standard input.
/// - `osc=no` (yes): `init_mpv` passes `osc=no` whenever mbv manages the
///   scripts; the `use_mpv_config` case leaves scripts and the OSC to the
///   user's config on purpose, so `spawn_args` adds nothing there.
/// - `input-default-bindings=no` (yes) and `input-vo-keyboard=no` (yes):
///   `init_mpv` deliberately overrides both to `yes`, and `spawn_args` keeps
///   those values, so the child keeps the keyboard setup of today's
///   embedded session.
/// - `input-media-keys=no` and `media-controls=no`: macOS-only options. A
///   Linux `mpv` rejects them as unknown options, so `spawn_args` does not
///   pass them.
///
/// The remaining list below mirrors `init_mpv`'s `opt!` set in the same
/// order. The cache, `hwdec`, `vo`, audio-output, and `pause` settings stay
/// `set_property` calls after the start (design D4), so the order of effects
/// stays the same.
pub(crate) fn spawn_args(config: &MpvRunConfig, paths: &SpawnPaths<'_>) -> Vec<String> {
    let mut args = vec![
        "--config=yes".to_owned(),
        format!("--config-dir={}", paths.config_dir.to_str().unwrap_or("")),
        format!("--input-ipc-server={}", paths.ipc_path),
        "--input-default-bindings=yes".to_owned(),
        "--input-vo-keyboard=yes".to_owned(),
        "--wayland-app-id=mbv".to_owned(),
        // The PipeWire output names the stream's `application.name` from this
        // value, so the audio-output worker finds mbv's own streams (design D3
        // of `local-audio-output`).
        "--audio-client-name=mbv".to_owned(),
        "--gapless-audio=weak".to_owned(),
    ];
    if config.no_scripts || !config.use_mpv_config {
        args.push("--load-scripts=no".to_owned());
        args.push("--osc=no".to_owned());
        args.push("--osd-bar=no".to_owned());
    }
    if !config.no_scripts
        && !config.use_mpv_config
        && let Some((script, fonts)) = paths.overlay
    {
        args.push(format!("--scripts={}", script.to_str().unwrap_or("")));
        args.push(format!("--osd-fonts-dir={}", fonts.to_str().unwrap_or("")));
    }
    // Restores the embedded-client defaults that the `mpv` program lacks
    // (see the list above).
    args.push("--idle=yes".to_owned());
    args.push("--no-terminal".to_owned());
    args.push("--input-terminal=no".to_owned());
    args
}

/// Connects to the `mpv` IPC socket, retrying up to `attempts` times with
/// `interval` between tries. mpv creates the socket some time after it starts,
/// so the first tries can find no path yet (design D4). After every failed
/// attempt it checks whether the child already exited: a child that died at
/// start-up is the real fault, not the socket that never appeared (design D7).
fn connect_with_retry(
    process: &mut ProcessChild,
    stderr: &mut StderrLog,
    program: &str,
    socket_path: &Path,
    attempts: u32,
    interval: Duration,
) -> Result<UnixStream, MpvError> {
    connect_retrying(socket_path, attempts, interval, None, || {
        check_child_alive(process, stderr, program)
    })
}

/// Connects to a socket that appears some time after its owner starts, with the
/// same retry as a child start and no child to check: the window route's core
/// creates its socket after it is ready, so the first tries can find no path
/// yet (design D3). `deadline` is the one budget the route start spends, and the
/// reply wait before it spends part of it, so the two steps never add up to
/// twice the budget.
pub(crate) fn connect_socket(
    socket_path: &Path,
    attempts: u32,
    interval: Duration,
    deadline: Instant,
) -> Result<UnixStream, MpvError> {
    connect_retrying(socket_path, attempts, interval, Some(deadline), || Ok(()))
}

/// One retry loop: an attempt that fails runs `on_failed`, which can fail the
/// start itself, before the next try. A `deadline` ends the loop as `attempts`
/// does, and it bounds the wait between tries too, so the loop never runs past
/// it.
fn connect_retrying(
    socket_path: &Path,
    attempts: u32,
    interval: Duration,
    deadline: Option<Instant>,
    mut on_failed: impl FnMut() -> Result<(), MpvError>,
) -> Result<UnixStream, MpvError> {
    let attempts = attempts.max(1);
    let mut attempt = 0;
    loop {
        attempt += 1;
        match connect_once(socket_path) {
            Ok(stream) => return Ok(stream),
            Err(error) => {
                on_failed()?;
                if attempt >= attempts || deadline.is_some_and(|end| Instant::now() >= end) {
                    return Err(error);
                }
            }
        }
        thread::sleep(remaining_wait(interval, deadline));
    }
}

/// How long the retry loop waits before its next try (design D3): `interval`,
/// or less when the start's deadline comes first.
fn remaining_wait(interval: Duration, deadline: Option<Instant>) -> Duration {
    deadline.map_or(interval, |end| {
        interval.min(end.saturating_duration_since(Instant::now()))
    })
}

/// Returns `ChildExited` when the child is already gone, so a failed connect
/// reports the real cause instead of a missing socket (design D7).
fn check_child_alive(
    process: &mut ProcessChild,
    stderr: &mut StderrLog,
    program: &str,
) -> Result<(), MpvError> {
    if let Some(status) = process.try_wait().map_err(MpvError::Io)? {
        return Err(child_exited_error(program, status, stderr));
    }
    Ok(())
}

/// The message for a child that exited during start-up: the exit status and
/// the tail of what it wrote to stderr, so the real cause is visible.
fn child_exited_error(program: &str, status: ExitStatus, stderr: &mut StderrLog) -> MpvError {
    let mut message = format!("the {program} child process exited during start-up ({status})");
    let tail = stderr.finish();
    if !tail.is_empty() {
        message.push_str("; stderr: ");
        message.push_str(&tail.join(" | "));
    }
    MpvError::ChildExited(message)
}

/// One connect attempt. A path that does not exist yet is `SocketNotFound`,
/// so the retry loop above can tell it from a real socket fault.
fn connect_once(socket_path: &Path) -> Result<UnixStream, MpvError> {
    UnixStream::connect(socket_path).map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            MpvError::SocketNotFound(format!(
                "the mpv IPC socket {} was not found",
                socket_path.display()
            ))
        } else {
            MpvError::Io(error)
        }
    })
}

/// A started `mpv` child process and its connected IPC socket (design D4 and
/// D5). One playback run owns one `Child`.
pub(crate) struct Child {
    process: ProcessChild,
}

/// A `libmpv` host that another process owns, which this run only connects to
/// (`add-android-tv-app` design D3). Nothing is started: the process that owns
/// the host, on Android the foreground service, keeps it alive and idle
/// between runs.
pub(crate) struct InProcess;

impl InProcess {
    /// Connects to the host at `socket_path`, retrying while it comes up. No
    /// program is started, so no child process and no `PR_SET_PDEATHSIG` is
    /// involved.
    pub(crate) fn start(
        socket_path: &Path,
        attempts: u32,
        interval: Duration,
    ) -> Result<Started, MpvError> {
        let stream = connect_retrying(socket_path, attempts, interval, None, || Ok(()))?;
        Ok((RunHost::InProcess, stream))
    }
}

/// What serves one run's IPC socket (design D4). The run owns a child host's
/// process and owns no process for a window or in-process host, so the host
/// decides what a peer close means.
pub(crate) enum RunHost {
    /// The `mpv` child this run started. The field is never read: it exists so
    /// the child lives exactly as long as the run and its `Drop` kills and
    /// reaps the process (design D5).
    Child { _child: Child },
    /// The window host that owns the video surface and outlives the run.
    Window,
    /// The `libmpv` host that the owner process keeps alive across runs
    /// (`add-android-tv-app` design D3).
    InProcess,
}

impl RunHost {
    /// What an unrequested socket close means for this host (design D4).
    pub(crate) fn kind(&self) -> HostKind {
        match self {
            Self::Child { .. } => HostKind::Child,
            Self::Window => HostKind::Window,
            Self::InProcess => HostKind::InProcess,
        }
    }
}

/// A started run host and the connected IPC socket it serves.
pub(crate) type Started = (RunHost, UnixStream);

impl Child {
    /// Starts `program` with `args` and connects to the IPC socket it serves.
    /// Standard input and output go to the null device; stderr is drained to
    /// the log and kept as a tail, so a start failure names the real cause
    /// instead of the socket that never appeared (design D4 and D7).
    pub(crate) fn start(
        program: &str,
        args: &[String],
        socket_path: &Path,
        attempts: u32,
        interval: Duration,
    ) -> Result<Started, MpvError> {
        let (mut process, mut stderr) = start_process(program, args)?;
        match connect_with_retry(
            &mut process,
            &mut stderr,
            program,
            socket_path,
            attempts,
            interval,
        ) {
            Ok(stream) => Ok((
                RunHost::Child {
                    _child: Self { process },
                },
                stream,
            )),
            // `std::process::Child` has no `Drop`, so a failed connect must
            // reap the process itself. Otherwise mpv stays alive (it runs with
            // `--idle=yes`) or becomes a zombie (design D5). A child that
            // `try_wait` already reaped is not touched again.
            Err(error) => {
                if !matches!(error, MpvError::ChildExited(_)) {
                    reap(&mut process);
                }
                Err(error)
            }
        }
    }
}

impl Drop for Child {
    /// Kills and reaps the process. The run loop already waited its own
    /// shutdown grace period after it sent `quit` (design D5).
    fn drop(&mut self) {
        reap(&mut self.process);
    }
}

/// Kills and reaps the child. Killing an exited child is harmless, and the
/// wait reaps it so no zombie stays.
fn reap(process: &mut ProcessChild) {
    let _ = process.kill();
    let _ = process.wait();
}

/// Starts one `mpv` child process with the null device for standard input and
/// output, a drained pipe for standard error, and a `SIGKILL` on the parent
/// thread's death.
fn start_process(program: &str, args: &[String]) -> Result<(ProcessChild, StderrLog), MpvError> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    // SAFETY: `pre_exec` runs in the forked child before `exec`. The closure
    // calls only `prctl`, which is async-signal-safe and touches no shared
    // state. `PR_SET_PDEATHSIG` makes the kernel send `SIGKILL` to this child
    // when the thread that started it ends, so an `mpv` child never outlives
    // the long-lived spawner thread that owns it (design D5).
    unsafe {
        command.pre_exec(|| {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        })
    };
    let mut process = command
        .spawn()
        .map_err(|error| spawn_error(program, &error))?;
    let stderr = StderrLog::drain(process.stderr.take());
    Ok((process, stderr))
}

/// How many trailing stderr lines `child_exited_error` keeps.
const STDERR_TAIL_LINES: usize = 20;

/// The kept tail of a child's stderr and the reader thread that drains the
/// pipe, so a chatty child never blocks on a full stderr buffer.
struct StderrLog {
    tail: Arc<Mutex<VecDeque<String>>>,
    reader: Option<thread::JoinHandle<()>>,
}

impl StderrLog {
    /// Drains `stderr` on its own thread: each line is logged, and the last
    /// `STDERR_TAIL_LINES` lines are kept for a start-failure message.
    fn drain(stderr: Option<ChildStderr>) -> Self {
        let tail = Arc::new(Mutex::new(VecDeque::new()));
        let Some(stderr) = stderr else {
            return Self { tail, reader: None };
        };
        let sink = Arc::clone(&tail);
        let reader = thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let line = line.trim_end().to_owned();
                if line.is_empty() {
                    continue;
                }
                tracing::warn!(name: "player.mpv.stderr", target: "mpv", message = %line, "mpv wrote to stderr");
                let mut tail = sink.lock().unwrap();
                if tail.len() == STDERR_TAIL_LINES {
                    tail.pop_front();
                }
                tail.push_back(line);
            }
        });
        Self {
            tail,
            reader: Some(reader),
        }
    }

    /// Waits for the reader to reach end-of-file and returns the kept lines.
    /// The child has exited, so the pipe is closed and this cannot block.
    fn finish(&mut self) -> Vec<String> {
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        self.tail.lock().unwrap().iter().cloned().collect()
    }
}

/// Maps a spawn fault. A program that is not on the search path names `mpv`
/// for the start error (the spec says the error names the missing program);
/// every other fault is a general spawn error.
fn spawn_error(program: &str, error: &std::io::Error) -> MpvError {
    if error.kind() == ErrorKind::NotFound {
        MpvError::ProgramNotFound(format!(
            "the {program} program was not found on the search path"
        ))
    } else {
        MpvError::Spawn(format!("cannot start the {program} program: {error}"))
    }
}

#[cfg(test)]
mod tests;
