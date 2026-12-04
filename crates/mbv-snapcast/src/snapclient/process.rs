//! The real `snapclient` process control: the launcher that spawns the
//! child and the one dedicated supervisor thread that owns it (design D11).
//!
//! The thread exists because `PR_SET_PDEATHSIG` fires when the *thread* that
//! started the child ends. One long-lived thread spawns every child, so a
//! `snapclient` child lives exactly as long as its supervisor and no longer.
//! The pure decision logic stays in [`super`]; this module is the process
//! boundary around it: signals, exit detection, stderr draining, and the
//! reconnect backoff between a child exit or a failed spawn and the next
//! start.

use std::io::{self, BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{ChildStderr, Command, Stdio};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use mbv_net::ReconnectTarget;

use super::{CommandLine, Launcher, PlayHereSetting, Supervisor};

/// The bound on one clean child stop: SIGTERM, wait this long for the child
/// to exit, then SIGKILL. A `snapclient` child that ignores SIGTERM must not
/// hold the supervisor thread — and with it the Owner's shutdown — open.
const CHILD_STOP_BOUND: Duration = Duration::from_secs(3);

/// The poll interval of the bounded child stop. The waiter thread reports
/// the exit through its termination, so the stop polls `is_finished`.
const CHILD_STOP_POLL: Duration = Duration::from_millis(10);

/// The bound on the supervisor-thread join at shutdown. The thread can be
/// inside its reconnect backoff sleep (capped at 60s) when the shutdown
/// request arrives, and the Owner's shutdown must not outwait that sleep.
const SUPERVISOR_STOP_BOUND: Duration = Duration::from_secs(5);

/// The bound on the setting reply wait. While the supervisor thread is
/// inside its reconnect backoff sleep it cannot answer a setting change,
/// and the daemon event loop the caller runs on must not freeze for the
/// rest of that sleep. The setting itself stays queued for the supervisor
/// either way; only the missing-program report needs the reply.
const SETTING_REPLY_BOUND: Duration = Duration::from_secs(1);

/// The message queue the supervisor thread drains: setting changes from the
/// handle, child exits from the per-child waiter threads, and the shutdown
/// request.
enum Event {
    /// Apply a changed play-here setting. The reply reports whether the
    /// program turned out to be missing; `None` when the caller queued the
    /// setting fire-and-forget and reads that fact from the supervisor's
    /// own log.
    Setting(PlayHereSetting, Option<mpsc::Sender<bool>>),
    /// The child of one generation exited, reported by its waiter thread.
    ChildExited(u64),
    /// Stop the child (SIGTERM plus wait) and end the supervisor thread.
    Shutdown,
}

/// The live-child bookkeeping the real launcher keeps: the generation the
/// waiter thread reports back, the pid for the stop signal, and the waiter
/// that reaps the child.
struct RealChild {
    generation: u64,
    pid: u32,
    waiter: JoinHandle<()>,
}

/// The production [`Launcher`]: spawns real `snapclient` children with
/// `PR_SET_PDEATHSIG` and stops them with SIGTERM. Every method runs on the
/// supervisor thread, so the death-signal parent is that thread.
struct RealLauncher {
    events: mpsc::Sender<Event>,
    child: Option<RealChild>,
    generation: u64,
}

impl RealLauncher {
    /// Drop the exited child's bookkeeping once its exit is accepted. The
    /// waiter thread has finished — it sent the exit event after `wait`
    /// returned — so the join cannot block.
    fn retire(&mut self, generation: u64) {
        if self
            .child
            .as_ref()
            .is_some_and(|child| child.generation == generation)
            && let Some(child) = self.child.take()
        {
            let _ = child.waiter.join();
        }
    }

    /// The generation of the currently held child, if one is held.
    fn live_generation(&self) -> Option<u64> {
        self.child.as_ref().map(|child| child.generation)
    }
}

impl Launcher for RealLauncher {
    fn spawn(&mut self, command: &CommandLine) -> io::Result<()> {
        let mut process = Command::new(&command.program);
        process
            .args(&command.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        // SAFETY: `pre_exec` runs in the forked child before `exec`. The
        // closure calls only `prctl`, which is async-signal-safe and touches
        // no shared state. `PR_SET_PDEATHSIG` makes the kernel send `SIGKILL`
        // to this child when the thread that started it ends, so a
        // `snapclient` child never outlives the long-lived supervisor thread
        // that owns it (design D11).
        unsafe {
            process.pre_exec(|| {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            })
        };
        let mut child = process.spawn()?;
        if let Some(stderr) = child.stderr.take() {
            drain_stderr(stderr);
        }
        self.generation += 1;
        let generation = self.generation;
        let pid = child.id();
        let events = self.events.clone();
        let waiter = thread::spawn(move || {
            let _ = child.wait();
            let _ = events.send(Event::ChildExited(generation));
        });
        self.child = Some(RealChild {
            generation,
            pid,
            waiter,
        });
        Ok(())
    }

    fn stop(&mut self) {
        let Some(child) = self.child.take() else {
            return;
        };
        // A finished waiter proves the child already exited on its own and
        // the waiter reaped it: no signal is needed, and signalling the pid
        // could hit a stale or reused pid. Join the reaper and stop here.
        if child.waiter.is_finished() {
            let _ = child.waiter.join();
            return;
        }
        // SAFETY: `libc::kill` touches no memory; the pid names this
        // supervisor's own child. A waiter that has not finished does not
        // guarantee the child still lives — it may have reaped the exit and
        // not yet ended — so the worst case of the child having exited in
        // between is still a signal to a stale or reused pid, the same
        // exposure any pid-based termination has.
        unsafe { libc::kill(child.pid as libc::pid_t, libc::SIGTERM) };
        // The waiter thread reaps the child once SIGTERM lands, but a child
        // that ignores SIGTERM never exits: bound the wait, then escalate
        // to SIGKILL, which no process can ignore or block.
        let deadline = Instant::now() + CHILD_STOP_BOUND;
        while !child.waiter.is_finished() && Instant::now() < deadline {
            thread::sleep(CHILD_STOP_POLL);
        }
        if !child.waiter.is_finished() {
            // SAFETY: same exposure as the SIGTERM above. SIGKILL guarantees
            // the child exits, so the waiter's `wait` returns and the join
            // below cannot block past the kernel's reaping.
            unsafe { libc::kill(child.pid as libc::pid_t, libc::SIGKILL) };
        }
        // Joining the waiter is the wait half of the clean stop; after
        // SIGKILL the child is dead or dying, so the join is bounded.
        let _ = child.waiter.join();
    }
}

/// Reads the child's stderr line by line into `tracing` under target
/// `snapclient`, so a chatty child never blocks on a full stderr pipe.
///
/// The read drains bytes and decodes each line lossily instead of using
/// `BufRead::lines`: `lines` ends the loop on the first non-UTF-8 line, the
/// read end then closes, the child's next write raises `SIGPIPE`, and a
/// logging snapclient dies and respawns forever. No byte sequence may end
/// the drain, so the pipe stays open for the child's lifetime.
fn drain_stderr(stderr: ChildStderr) {
    thread::spawn(move || {
        let mut reader = BufReader::new(stderr);
        let mut line = Vec::new();
        loop {
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                // EOF ends the drain the normal way. A read error ends it
                // too: the pipe is broken, and no further line can arrive.
                Ok(0) | Err(_) => break,
                Ok(_) => log_stderr_line(&line),
            }
        }
    });
}

/// One drained stderr line, decoded lossily and logged the way `lines()`
/// logged it before. An empty line carries nothing worth a log entry.
fn log_stderr_line(bytes: &[u8]) {
    let line = String::from_utf8_lossy(bytes);
    let line = line.trim_end();
    if line.is_empty() {
        return;
    }
    tracing::info!(
        name: "snapclient.stderr",
        target: "snapclient",
        message = %line,
        "snapclient wrote to stderr"
    );
}

/// The public handle to the running snapclient supervisor. `start` spawns
/// the dedicated supervisor thread; the handle talks to it over a channel.
pub struct ProcessHandle {
    events: mpsc::Sender<Event>,
    thread: Option<JoinHandle<()>>,
    done: mpsc::Receiver<()>,
}

impl std::fmt::Debug for ProcessHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProcessHandle").finish_non_exhaustive()
    }
}

impl ProcessHandle {
    /// Start the supervisor thread with the current play-here setting. The
    /// first spawn decision runs inside the thread, so the child is always
    /// started by the thread that owns it.
    #[must_use]
    pub fn start(setting: PlayHereSetting) -> Self {
        let (events, inbox) = mpsc::channel();
        let thread_events = events.clone();
        let (done_tx, done) = mpsc::channel();
        let thread = thread::spawn(move || {
            run(&inbox, thread_events, setting);
            let _ = done_tx.send(());
        });
        Self {
            events,
            thread: Some(thread),
            done,
        }
    }

    /// Apply a changed play-here setting and report whether the program is
    /// missing (`io::ErrorKind::NotFound` on spawn, no retry until the next
    /// setting change). Returns `false` when the supervisor thread is gone.
    ///
    /// The reply wait is bounded: while the supervisor is inside its
    /// reconnect backoff sleep it cannot answer, and the caller — the
    /// daemon event loop — must not freeze for the rest of that sleep. On
    /// timeout the setting stays queued for the supervisor and is applied
    /// when the sleep ends; the call then reports `false` (program not
    /// missing), because the applied-pending state cannot know yet whether
    /// the program is missing. The `NotFound` report reaches the caller
    /// only when the reply arrives within the bound.
    #[must_use]
    pub fn apply_setting(&self, setting: PlayHereSetting) -> bool {
        let (reply_tx, reply_rx) = mpsc::channel();
        if self
            .events
            .send(Event::Setting(setting, Some(reply_tx)))
            .is_err()
        {
            return false;
        }
        reply_rx.recv_timeout(SETTING_REPLY_BOUND).unwrap_or(false)
    }

    /// Queue a changed play-here setting and return at once, without
    /// waiting for the supervisor's report. The setting is applied when the
    /// supervisor next reads its inbox — a caller that must not block its
    /// own loop on a supervisor inside its reconnect backoff sleep or a
    /// child stop uses this. The missing-program report needs no receiver
    /// here: the supervisor records that fact in its own log, so the reply
    /// channel is dropped unread.
    pub fn notify_setting(&self, setting: PlayHereSetting) {
        if self.events.send(Event::Setting(setting, None)).is_err() {
            tracing::warn!(
                name: "snapcast.supervisor.gone",
                target: "snapcast",
                "the Snapclient supervisor thread is gone; dropping the play-here setting"
            );
        }
    }

    /// Clean stop, bounded: SIGTERM the child with a SIGKILL escalation
    /// inside the supervisor, and join the supervisor thread only when it
    /// ends within [`SUPERVISOR_STOP_BOUND`].
    pub fn shutdown(mut self) {
        self.stop();
    }

    /// The one stop sequence, shared by `shutdown` and `Drop`. Idempotent:
    /// a second run finds no thread to join, and its `Shutdown` message
    /// either never sends or is never read.
    ///
    /// The join is bounded because the supervisor thread can be inside its
    /// reconnect backoff sleep (capped at 60s) when the shutdown request
    /// arrives, and the Owner's shutdown must not outwait that sleep. On
    /// timeout the thread is abandoned rather than joined: when it wakes it
    /// drains the queued `Shutdown` and stops the child, and at process
    /// exit `PR_SET_PDEATHSIG` kills the child regardless and every thread
    /// ends with the process.
    fn stop(&mut self) {
        let _ = self.events.send(Event::Shutdown);
        let Some(thread) = self.thread.take() else {
            return;
        };
        match self.done.recv_timeout(SUPERVISOR_STOP_BOUND) {
            // The thread ended (`Ok`) or panicked and dropped its sender
            // (`Disconnected`): either way the join cannot block.
            Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                let _ = thread.join();
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

impl Drop for ProcessHandle {
    /// A handle dropped without `shutdown` still performs the clean stop:
    /// the supervisor thread holds a channel sender of its own (for the
    /// child waiter threads), so the thread never ends on its own and a
    /// `snapclient` child would leak with it.
    fn drop(&mut self) {
        self.stop();
    }
}

/// True when play-here wants a child and none runs: either the child exited
/// or a spawn attempt failed with something other than a missing program.
/// Both cases restart after the backoff while the setting stays on.
fn wants_child(supervisor: &Supervisor<RealLauncher>) -> bool {
    supervisor.play_here_on() && !supervisor.gave_up() && supervisor.launcher().child.is_none()
}

fn handle_event(
    supervisor: &mut Supervisor<RealLauncher>,
    event: Event,
    backoff: &mut u64,
    shutdown: &mut bool,
) {
    match event {
        Event::Setting(setting, reply) => {
            supervisor.apply_setting(setting);
            // A fresh setting is fresh user intent: the restart backoff
            // starts over.
            *backoff = 1;
            if let Some(reply) = reply {
                let _ = reply.send(supervisor.gave_up());
            }
        }
        Event::ChildExited(generation) => {
            // A stale exit — from a child the supervisor itself stopped for a
            // stop or restart decision — never reaches the decision logic.
            if supervisor.launcher().live_generation() != Some(generation) {
                return;
            }
            supervisor.launcher_mut().retire(generation);
            if !supervisor.play_here_on() {
                // No restart comes, so the bookkeeping settles now. While
                // play-here is on the exit is reported only after the
                // backoff, so the restart waits out the backoff.
                supervisor.child_exited();
            }
        }
        Event::Shutdown => {
            // The clean stop: SIGTERM plus wait through the launcher, then
            // the thread ends.
            supervisor.launcher_mut().stop();
            *shutdown = true;
        }
    }
}

fn drain(
    supervisor: &mut Supervisor<RealLauncher>,
    inbox: &mpsc::Receiver<Event>,
    backoff: &mut u64,
    shutdown: &mut bool,
) {
    while let Ok(event) = inbox.try_recv() {
        handle_event(supervisor, event, backoff, shutdown);
    }
}

/// The supervisor thread loop: apply the current state to the pure core,
/// then block for events, and interpose the reconnect backoff between a
/// lost child (exit or failed spawn) and the next start. Messages arriving
/// during the backoff are drained before the restart decision, so a setting
/// change made while the backoff sleeps is never answered with a stale
/// child.
fn run(inbox: &mpsc::Receiver<Event>, events: mpsc::Sender<Event>, setting: PlayHereSetting) {
    let launcher = RealLauncher {
        events,
        child: None,
        generation: 0,
    };
    let mut supervisor = Supervisor::new(launcher, setting);
    let mut backoff: u64 = 1;
    let mut shutdown = false;
    while !shutdown {
        // The retry decision runs before the blocking recv, every pass. The
        // constructor's first act can leave a spawn owed — a failed spawn
        // leaves no child and no waiter thread, so no event will ever
        // announce it — and without this check such a failure parked the
        // thread in `recv` forever instead of retrying after the backoff.
        while !shutdown && wants_child(&supervisor) {
            mbv_net::reconnect_backoff_sleep(&mut backoff, ReconnectTarget::Other("snapclient"));
            drain(&mut supervisor, inbox, &mut backoff, &mut shutdown);
            if !shutdown && wants_child(&supervisor) {
                // No child runs, so the exit trigger cannot clobber a live
                // one; the decision it drives is the retried start.
                supervisor.child_exited();
            }
        }
        if shutdown {
            break;
        }
        let Ok(event) = inbox.recv() else {
            // Unreachable in practice: the launcher's own sender keeps the
            // channel open for the thread's whole life, and the handle's
            // `Drop` always sends `Shutdown` first. The thread ends here
            // only if every sender is gone; `PR_SET_PDEATHSIG` then cleans
            // up any child.
            return;
        };
        handle_event(&mut supervisor, event, &mut backoff, &mut shutdown);
        drain(&mut supervisor, inbox, &mut backoff, &mut shutdown);
    }
}
