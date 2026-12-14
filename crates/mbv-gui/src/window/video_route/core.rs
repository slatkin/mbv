//! The route's core (`add-gui-inline-video` design D3, D8): the mpv handle the
//! run owns, and the worker thread that runs the core's event loop and sends
//! its pointer commands.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use libmpv2::events::{Event, PropertyData};
use libmpv2::{Format, Mpv};

use super::options::core_options;
use super::{Pointer, RouteError};

/// The property ids the worker observes (design D8): the video's display size,
/// and nothing else.
const DWIDTH: u64 = 1;
const DHEIGHT: u64 = 2;

/// The core of one hosted run (design D3, D8).
pub(super) struct Core {
    /// The handle that owns the run's core (design D2). The worker's client
    /// handle must not outlive it, so it goes last; the render thread shares it,
    /// so the render context it makes cannot outlive it either (design D9).
    mpv: Option<Arc<Mpv>>,
    /// The worker thread, while it runs.
    worker: Option<Worker>,
}

/// The route worker thread: its input channel and its join handle.
struct Worker {
    inputs: Sender<WorkerInput>,
    handle: JoinHandle<()>,
}

/// One message the main thread, or libmpv's wakeup callback, sends the worker
/// (design D8).
enum WorkerInput {
    /// A pointer command from the stage widget.
    Pointer(Pointer),
    /// The core has an event waiting: its wakeup callback says so.
    Wake,
    /// End the loop: the run is over, or the route is going away.
    End,
}

/// One fact the worker reports back to the main thread (design D8).
pub(super) enum Report {
    /// The video's display size (`dwidth`, `dheight`), or `None` while the core
    /// has no video.
    Video(Option<(u32, u32)>),
    /// The core shut down: the run is over (design D2).
    Ended,
}

impl Core {
    /// Make the run's core and start its worker thread (design D3, D8).
    pub(super) fn create(options: &[String]) -> Result<(Self, Receiver<Report>), RouteError> {
        let pairs = core_options(options)?;
        let mpv = Arc::new(create_core(&pairs)?);
        let (worker, reports) = spawn_worker(&mpv)?;
        Ok((
            Self {
                mpv: Some(mpv),
                worker: Some(worker),
            },
            reports,
        ))
    }

    /// The run's core, shared with the render thread (design D2, D9): the handle
    /// that owns it stays here, and the thread's clone keeps it alive until the
    /// render context that borrows it is freed.
    pub(super) fn handle(&self) -> Option<Arc<Mpv>> {
        self.mpv.as_ref().map(Arc::clone)
    }

    /// Send one pointer command to the worker (design D8).
    pub(super) fn pointer(&self, pointer: Pointer) {
        if let Some(worker) = self.worker.as_ref() {
            let _ = worker.inputs.send(WorkerInput::Pointer(pointer));
        }
    }

    /// End the worker thread, then let the core handle go (design D2).
    fn end(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = worker.inputs.send(WorkerInput::End);
            let _ = worker.handle.join();
        }
        // The owner handle goes last: the worker's client handle must not
        // outlive it.
        drop(self.mpv.take());
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.end();
    }
}

/// Make the run's core (design D3): the Owner's options, then the window's own,
/// through `mpv_create` and `mpv_initialize`, then `vo=libmpv` again as a
/// property, because a user `mpv.conf` loads at init and can name another `vo`.
fn create_core(pairs: &[(String, String)]) -> Result<Mpv, RouteError> {
    let mut refused: Option<&str> = None;
    let mpv = Mpv::with_initializer(|init| {
        for (name, value) in pairs {
            if let Err(error) = init.set_option(name.as_str(), value.as_str()) {
                refused = Some(name.as_str());
                return Err(error);
            }
        }
        Ok(())
    })
    .map_err(|error| match refused {
        Some(name) => RouteError::new(format!("the core refused the option '{name}': {error}")),
        None => RouteError::new(format!("the core did not initialize: {error}")),
    })?;
    mpv.set_property("vo", "libmpv")
        .map_err(|error| RouteError::new(format!("the core refused vo=libmpv: {error}")))?;
    Ok(mpv)
}

/// Start the worker thread over a client handle of `mpv` (design D8): its own
/// handle, so its event loop and the properties it observes are its own and the
/// main thread keeps the handle that owns the core.
fn spawn_worker(mpv: &Mpv) -> Result<(Worker, Receiver<Report>), RouteError> {
    let mut client = mpv
        .create_client(Some("mbv-window"))
        .map_err(|error| RouteError::new(format!("the core made no window client: {error}")))?;
    let (inputs, input) = mpsc::channel::<WorkerInput>();
    let (report, reports) = mpsc::channel::<Report>();
    // The wakeup callback runs on mpv's own thread: it only pokes the worker, as
    // the event loop's blocking receive needs (design D8).
    let wake = inputs.clone();
    client.set_wakeup_callback(move || {
        let _ = wake.send(WorkerInput::Wake);
    });
    let worker = Worker {
        inputs,
        handle: thread::spawn(move || run(&client, &input, &report)),
    };
    Ok((worker, reports))
}

/// The worker's loop (design D8): the core's event loop, the shutdown, the
/// `dwidth` and `dheight` observation, and the pointer commands. Only this
/// thread calls the core's normal API.
fn run(client: &Mpv, inputs: &Receiver<WorkerInput>, reports: &Sender<Report>) {
    if let Err(error) = observe_size(client) {
        tracing::debug!(target: "gui_video", error = %error, "the video size is not observable");
    }
    let mut width = None;
    let mut height = None;
    for input in inputs {
        match input {
            WorkerInput::End => break,
            WorkerInput::Pointer(pointer) => send_pointer(client, pointer),
            WorkerInput::Wake => {}
        }
        if !drain(client, reports, &mut width, &mut height) {
            return;
        }
    }
}

/// Observe the two properties the stage's aspect comes from (design D8).
fn observe_size(client: &Mpv) -> libmpv2::Result<()> {
    client.observe_property("dwidth", Format::Int64, DWIDTH)?;
    client.observe_property("dheight", Format::Int64, DHEIGHT)
}

/// Drain the events the core queued, reporting the video size and the shutdown
/// (design D8). `false` once the core has shut down and `Ended` was reported.
fn drain(
    client: &Mpv,
    reports: &Sender<Report>,
    width: &mut Option<u32>,
    height: &mut Option<u32>,
) -> bool {
    while let Some(event) = client.wait_event(0.0) {
        match event {
            Ok(Event::PropertyChange { name, change, .. }) => {
                let size = observed_size(&change).filter(|value| *value > 0);
                match name {
                    "dwidth" => *width = size,
                    "dheight" => *height = size,
                    _ => continue,
                }
                let _ = reports.send(Report::Video(width.zip(*height)));
            }
            Ok(Event::Shutdown) => {
                let _ = reports.send(Report::Ended);
                return false;
            }
            Ok(_) => {}
            Err(error) => {
                tracing::debug!(target: "gui_video", error = %error, "the core reported an event fault");
            }
        }
    }
    true
}

/// One observed size as pixels: a negative or oversized value is no size, and
/// the two properties are observed as `i64` (design D8).
fn observed_size(change: &PropertyData<'_>) -> Option<u32> {
    match change {
        PropertyData::Int64(value) => u32::try_from(*value).ok(),
        _ => None,
    }
}

/// Send one pointer command to the core (design D8): mpv's own input names, so
/// the OSC reads them as the window's pointer does.
fn send_pointer(client: &Mpv, pointer: Pointer) {
    let sent = match pointer {
        Pointer::Move { x, y } => {
            let (x, y) = (x.to_string(), y.to_string());
            client.command("mouse", &[x.as_str(), y.as_str()])
        }
        Pointer::LeftPress => client.command("keydown", &["MBTN_LEFT"]),
        Pointer::LeftRelease => client.command("keyup", &["MBTN_LEFT"]),
    };
    if let Err(error) = sent {
        tracing::debug!(
            target: "gui_video",
            error = %error,
            pointer = ?pointer,
            "the core refused a pointer command"
        );
    }
}
