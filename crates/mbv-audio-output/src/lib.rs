//! `PipeWire` output control for mbv's local audio playback.
//!
//! `AudioOutputWorker` holds one `PipeWire` connection on its own thread. It publishes an
//! `AudioOutputSnapshot` for the Client to paint, and it takes output choices over a
//! `pw::channel` command channel. This crate owns the `PipeWire` side only: the queue, the
//! player, and every painted control stay with the Client and the Player owner.

use std::cell::RefCell;
use std::error::Error;
use std::io;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, TryLockError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use pipewire as pw;

mod error;
mod placement;
mod priority;
mod registry;
mod rule;

#[doc(inline)]
pub use error::AudioOutputError;
#[doc(inline)]
pub use priority::pick;

const STARTUP_TIMEOUT: Duration = Duration::from_millis(500);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_millis(500);
/// The sequence number of the `core.sync` call whose `done` event marks the state applied.
const ROUNDTRIP_SEQ: i32 = 0;

/// What the worker calls after each snapshot publish, so the Owner can push a state event
/// instead of polling (design D7).
///
/// `Rc` is enough: only the worker thread calls it. The `on_change` argument stays `Send` so
/// the caller's closure can cross into that thread.
pub(crate) type ChangeHook = Rc<dyn Fn()>;

/// A `PipeWire` sink that mbv can place its streams on.
///
/// `name` is the node's `node.name`: stable across restarts, and the only key the
/// placement writes use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputDevice {
    pub name: String,
    pub description: String,
    /// The `BlueZ` address of a Bluetooth sink, read from `node.name`.
    ///
    /// The registry event does not carry `api.bluez5.address`, so the name is the only
    /// identity a ranked Bluetooth device can match.
    pub bluetooth_address: Option<String>,
}

/// What set the held output choice (design D2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceSource {
    /// The Output priority rule placed mbv's streams.
    Priority,
    /// A person chose the sink, and the choice lasts until the next Output priority event.
    User,
}

/// The sink mbv's streams are placed on, and what chose it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputChoice {
    /// The sink's `node.name`.
    pub sink_name: String,
    /// What set this choice.
    pub source: ChoiceSource,
}

/// The `PipeWire` output state the Client paints.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioOutputSnapshot {
    /// Every `Audio/Sink` node the worker bound, in registration order.
    pub sinks: Vec<OutputDevice>,
    /// The `node.name` of the system default sink, when `PipeWire` publishes one.
    pub default_sink: Option<String>,
    /// The sink mbv's streams are placed on, or `None` for the system default.
    pub chosen: Option<OutputChoice>,
}

/// A request for the worker, sent over the `pw::channel` command channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioOutputCommand {
    /// Place mbv's streams on `sink_name`; `None` restores the system default.
    Choose { sink_name: Option<String> },
    /// Replace the Output priority ranking with `priority`, first preferred.
    SetPriority(Vec<mbv_config::PriorityDevice>),
    /// Include `snapclient` streams in the placement writes.
    SetSnapclientMatch(bool),
}

enum Startup {
    Ready,
    Failed(AudioOutputError),
}

enum Control {
    Stop,
    Command(AudioOutputCommand),
}

pub struct AudioOutputWorker {
    control_tx: pw::channel::Sender<Control>,
    failure_rx: Receiver<AudioOutputError>,
    snapshot: Arc<Mutex<Option<AudioOutputSnapshot>>>,
    handle: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for AudioOutputWorker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The PipeWire sender and the control channel payload are not `Debug`,
        // so report the observable worker state by hand.
        f.debug_struct("AudioOutputWorker")
            .field("running", &self.handle.is_some())
            .finish_non_exhaustive()
    }
}

impl AudioOutputWorker {
    /// Connect to the local `PipeWire` instance on a worker thread.
    ///
    /// `on_change` runs after each snapshot publish, so the Owner pushes a state event instead
    /// of polling (design D7). It runs on the worker thread, with no borrow and no lock held, so
    /// it may read the worker again.
    pub fn start(on_change: impl Fn() + Send + 'static) -> Result<Self, AudioOutputError> {
        Self::start_with(
            |context| {
                context
                    .connect_rc(None)
                    .map_err(|error| Box::new(error) as Box<dyn Error + Send + Sync>)
            },
            on_change,
        )
    }

    /// `start` with the connect step injected.
    ///
    /// A caller that supplies its own connect step starts the same thread, the same
    /// handshake, the same control channel, and the same `on_change` callback. This is the seam
    /// a test uses to prove the `Failed` startup path without a `PipeWire` daemon.
    pub fn start_with<C>(
        connect: C,
        on_change: impl Fn() + Send + 'static,
    ) -> Result<Self, AudioOutputError>
    where
        C: FnOnce(
                &pw::context::ContextRc,
            ) -> Result<pw::core::CoreRc, Box<dyn Error + Send + Sync>>
            + Send
            + 'static,
    {
        let (control_tx, control_rx) = pw::channel::channel();
        let (startup_tx, startup_rx) = mpsc::channel();
        let (failure_tx, failure_rx) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(None));
        let worker_snapshot = Arc::clone(&snapshot);
        let handle = thread::Builder::new()
            .name("mbv-pipewire-output".into())
            .spawn(move || {
                run_worker(
                    control_rx,
                    &startup_tx,
                    failure_tx,
                    &worker_snapshot,
                    connect,
                    on_change,
                );
            })?;

        match startup_rx.recv_timeout(STARTUP_TIMEOUT) {
            Ok(Startup::Ready) => Ok(Self {
                control_tx,
                failure_rx,
                snapshot,
                handle: Some(handle),
            }),
            Ok(Startup::Failed(error)) => {
                let _ = control_tx.send(Control::Stop);
                join_worker(handle);
                Err(error)
            }
            Err(error) => {
                let _ = control_tx.send(Control::Stop);
                join_worker(handle);
                // A disconnected handshake means the worker thread ended before
                // it could report — a crash, not a slow start — so it is a
                // stopped worker, not a startup timeout.
                Err(if error == mpsc::RecvTimeoutError::Disconnected {
                    AudioOutputError::worker_stopped()
                } else {
                    AudioOutputError::from(error)
                })
            }
        }
    }

    /// The latest published snapshot.
    ///
    /// `Ok(None)` means the worker has not published one yet, or the worker thread holds
    /// the slot at this instant. Both are the same answer for a paint: keep what is shown.
    pub fn snapshot(&self) -> Result<Option<AudioOutputSnapshot>, AudioOutputError> {
        match self.failure_rx.try_recv() {
            Ok(error) => return Err(error),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                return Err(AudioOutputError::worker_stopped());
            }
        }

        match self.snapshot.try_lock() {
            Ok(snapshot) => Ok(snapshot.clone()),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Poisoned(_)) => Err(AudioOutputError::snapshot_poisoned()),
        }
    }

    /// Send one output command to the worker thread.
    pub fn send(&self, command: AudioOutputCommand) {
        let _ = self.control_tx.send(Control::Command(command));
    }

    pub fn signal_stop(&mut self) -> Option<JoinHandle<()>> {
        let _ = self.control_tx.send(Control::Stop);
        self.handle.take()
    }

    pub fn stop(&mut self) {
        if let Some(handle) = self.signal_stop() {
            join_worker(handle);
        }
        if let Ok(mut snapshot) = self.snapshot.lock() {
            *snapshot = None;
        }
    }
}

impl Drop for AudioOutputWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

/// One `run_worker` startup step: run `step`; on failure report `Startup::Failed` on
/// `startup_tx` and return `None` so the caller bails out of the worker.
fn try_startup_step<T>(
    startup_tx: &Sender<Startup>,
    message: &'static str,
    step: impl FnOnce() -> Result<T, pw::Error>,
) -> Option<T> {
    match step() {
        Ok(value) => Some(value),
        Err(source) => {
            let _ = startup_tx.send(Startup::Failed(AudioOutputError::operation(
                "audio_output.startup_step",
                message,
                Box::new(source),
            )));
            None
        }
    }
}

/// The worker thread body.
///
/// `failure_tx` stays owned by this thread: the App's poll needs a live failure channel, and
/// the core's fatal-error listener below is what sends on it, so a mid-session `PipeWire`
/// failure (a dropped connection among them) reaches the App instead of leaving it on a stale
/// snapshot (design D4). The session owns the snapshot, the registry fold, the held choice,
/// and the writer, and it publishes one empty snapshot at install, so the Client drains a
/// paint before the first registry event.
fn run_worker<C>(
    control_rx: pw::channel::Receiver<Control>,
    startup_tx: &Sender<Startup>,
    failure_tx: Sender<AudioOutputError>,
    snapshot: &Arc<Mutex<Option<AudioOutputSnapshot>>>,
    connect: C,
    on_change: impl Fn() + Send + 'static,
) where
    C: FnOnce(&pw::context::ContextRc) -> Result<pw::core::CoreRc, Box<dyn Error + Send + Sync>>,
{
    pw::init();

    let Some(mainloop) =
        try_startup_step(startup_tx, "failed to create PipeWire main loop", || {
            pw::main_loop::MainLoopRc::new(None)
        })
    else {
        return;
    };
    let Some(context) = try_startup_step(startup_tx, "failed to create PipeWire context", || {
        pw::context::ContextRc::new(&mainloop, None)
    }) else {
        return;
    };

    // The core stays alive for the thread's lifetime; dropping it closes the connection.
    let core = match connect(&context) {
        Ok(core) => core,
        Err(source) => {
            let _ = startup_tx.send(Startup::Failed(AudioOutputError::operation(
                "audio_output.connect",
                "failed to connect to PipeWire",
                source,
            )));
            return;
        }
    };

    // The hook becomes an `Rc` here: only this thread calls it, and `Send` got it across.
    let on_change: ChangeHook = Rc::new(on_change);
    let session = Rc::new(RefCell::new(registry::Session::new(
        Arc::clone(snapshot),
        on_change,
    )));

    // A fatal core error — a dropped `PipeWire` connection reports one — goes
    // back to the App over the failure channel, so the App latches the failure
    // instead of serving a stale snapshot (design D4). The `done` handler is the
    // roundtrip the worker asked for below: the listing is complete when it
    // fires, so the state becomes applied there (design D2). The listener lives
    // as long as the worker runs.
    let roundtrip_session = Rc::clone(&session);
    let _core_listener = core
        .add_listener_local()
        .error(move |id, _seq, res, message| {
            let _ = failure_tx.send(AudioOutputError::operation(
                "audio_output.runtime_error",
                "PipeWire core reported a fatal error",
                Box::new(io::Error::other(format!(
                    "object {id}, result {res}: {message}"
                ))),
            ));
        })
        .done(move |id, seq| {
            if id == pw::core::PW_ID_CORE && seq.seq() == ROUNDTRIP_SEQ {
                roundtrip_session.borrow_mut().mark_applied_roundtrip();
                registry::publish_session(&roundtrip_session);
            }
        })
        .register();

    let _control_listener = control_rx.attach(mainloop.loop_(), {
        let mainloop = mainloop.clone();
        let session = Rc::clone(&session);
        move |control| handle_control(control, &mainloop, &session)
    });

    // The listener installs before readiness, so its initial snapshot and the failure path
    // are both in place when the caller sees `Ready`.
    let _registry = match registry::install(&core, &session) {
        Ok(watch) => watch,
        Err(error) => {
            let _ = startup_tx.send(Startup::Failed(error));
            return;
        }
    };

    // Ask for the roundtrip now that the registry listener is up: every sink that is present
    // arrives before the `done` event, so the rule applies once, on the full device list.
    if let Err(source) = core.sync(ROUNDTRIP_SEQ) {
        // No `done` is coming, so nothing else would set `applied`: the rule applies from now
        // on, over each ranked sink as the registry adds it. `PipeWire` answered the connect,
        // so the device part stays reachable and the Owner still applies the Output priority at
        // start; waiting would leave the rule off for the whole run.
        tracing::warn!(
            name: "audio_output.roundtrip.failed",
            target: "audio_output",
            error = %source,
            "PipeWire core sync failed; applying the output priority as each sink arrives"
        );
        session.borrow_mut().mark_applied_roundtrip();
    }

    // Readiness means "the connection is up".
    let _ = startup_tx.send(Startup::Ready);
    mainloop.run();
}

/// One control channel message: stop the loop, or fold a command into the session.
///
/// The session holds the registry fold, the choice, and the writer, so a command turns into
/// metadata writes on this thread and the next paint carries the new state.
fn handle_control(
    control: Control,
    mainloop: &pw::main_loop::MainLoopRc,
    session: &Rc<RefCell<registry::Session>>,
) {
    match control {
        Control::Stop => mainloop.quit(),
        Control::Command(AudioOutputCommand::Choose { sink_name }) => {
            session.borrow_mut().choose(sink_name);
            registry::publish_session(session);
        }
        Control::Command(AudioOutputCommand::SetPriority(priority)) => {
            session.borrow_mut().set_priority(priority);
            registry::publish_session(session);
        }
        Control::Command(AudioOutputCommand::SetSnapclientMatch(on)) => {
            session.borrow_mut().set_snapclient_match(on);
            registry::publish_session(session);
        }
    }
}

pub fn join_worker(handle: JoinHandle<()>) {
    let (done_tx, done_rx) = mpsc::channel();
    thread::spawn(move || {
        if handle.join().is_err() {
            tracing::warn!(
                name: "audio_output.worker.panicked",
                target: "audio_output",
                "PipeWire output worker thread panicked"
            );
        }
        let _ = done_tx.send(());
    });
    if done_rx.recv_timeout(SHUTDOWN_TIMEOUT).is_err() {
        tracing::warn!(
            name: "audio_output.worker.join_timed_out",
            target: "audio_output",
            timeout_ms = SHUTDOWN_TIMEOUT.as_millis(),
            "PipeWire output worker did not join; detaching"
        );
    }
}
