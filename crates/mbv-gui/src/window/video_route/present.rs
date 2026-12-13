//! The route's render thread (`add-gui-inline-video` design D2, D9): the one
//! thread per run that owns the video's EGL display, its own GL context, the
//! `wl_egl_window` on the video surface, and mpv's render context.
//!
//! Why a thread of its own. mpv's render API must be called from the thread
//! that made the render context, with that context's GL context current, and a
//! render blocks in mpv's own timing and in the compositor's frame callback.
//! Neither belongs on the window's main thread, which paints and handles input
//! (design D9: "a wait now stops only this thread"). So this thread shares no
//! GL context and no GL state with the window's renderer (design D10).
//!
//! mpv's update callback only wakes this thread: it sends [`Command::Wake`] on
//! the same channel the main thread's commands take, because a callback must
//! not call any mpv API, and the render call must happen here. A wake asks mpv
//! for a frame, draws it into framebuffer 0 at the buffer's size, swaps, and
//! reports the swap.
//!
//! One act per batch. A drag sends the stage box's size on every window
//! redraw, and mpv's render blocks up to the frame's target time, so a thread
//! that drew each command in turn would take far fewer sizes per second than
//! the drag sends: the queue would grow, the thread would draw stale sizes, and
//! the frame at the drag's final size would arrive late (live test 2026-12-13,
//! commit 1e183de70). So the thread blocks for one command, folds every command
//! already waiting ([`settle`]), and acts once on the batch: the box it ends at,
//! and one draw.
//!
//! Two sizes, one surface. A shown video draws at the stage box's physical
//! pixels; a hidden one — no stage widget, so the subsurface is unmapped —
//! draws two pixels. Every swap is at interval 0, and mpv paces the frames by
//! their display time itself. A swap at interval 1 waits for the compositor's
//! frame callback, and a compositor calls back no surface it does not draw: an
//! unmapped one, one under an opaque region, or one on a hidden workspace. Such
//! a swap never returns, and mpv's video output stops for good (live test). The
//! thread keeps drawing on wakes, so the video output keeps its pace and the
//! sound and position continue (design D9).
//!
//! Lifetimes and order (design D2, D9). The core's handle is shared as an
//! `Arc<Mpv>`, so mpv outlives the render context that borrows it; the render
//! context is a local of [`run`] declared after the EGL objects, so it is freed
//! first — on this thread, with its GL context still current — and the EGL
//! window surface, the `wl_egl_window`, the GL context, and the EGL display go
//! after it. The route joins this thread before the core drops.
//!
//! What the main thread calls: [`Present::show`] with the box's buffer size,
//! [`Present::hide`], and [`Present::end`]. The route forwards the first two to
//! the window through `VideoRoute`, where task 14.5's geometry step reads them.
//! The box's destination is no command of this thread's: the main thread sets it
//! on the video surface and commits it (design D11).

use std::ffi::c_void;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use libmpv2::Mpv;
use libmpv2::render::{
    OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType, mpv_render_update,
};
use wayland_client::backend::ObjectId;
use wayland_egl::WlEglSurface;

use self::egl::{Egl, ProcContext};
use super::{Extent, RouteError};

mod egl;

/// The thread's name, so a session's threads name the video's own.
const THREAD_NAME: &str = "mbv-video-present";

/// The buffer a surface with no picture draws into (design D9): two pixels cost
/// almost no GPU work, and two rather than one keeps a 4:2:0 chroma plane a
/// whole pixel.
const HIDDEN: Extent = Extent {
    width: 2,
    height: 2,
};

/// Whether mpv draws the frame flipped (design D9). `render`'s framebuffer 0 is
/// the default framebuffer, whose origin is the bottom-left corner: mpv's own
/// `render_gl.h` flips for it, and an unflipped frame shows upside down.
const FLIP_Y: bool = true;

/// The window's own `wl_display` as this thread receives it (design D9). A raw
/// pointer is not `Send`, and handing it across is the one thing this module
/// cannot do without saying so.
#[derive(Debug, Clone, Copy)]
pub(super) struct Display(*mut c_void);

// SAFETY: the pointer is the window's live `wl_display`, which outlives the
// route every render thread is started by, and which libwayland and EGL already
// take from the window's own threads. This thread reads it once, to make the
// EGL display on it and to name it as mpv's `WL_DISPLAY`.
unsafe impl Send for Display {}

impl Display {
    /// The window's `wl_display`, from its raw display handle.
    pub(super) fn new(display: *mut c_void) -> Self {
        Self(display)
    }

    /// The pointer as the EGL platform display and mpv's `WL_DISPLAY` take it.
    pub(super) fn ptr(&self) -> *mut c_void {
        self.0
    }
}

/// What the thread presents into (design D9): the video surface it makes its
/// `wl_egl_window` on, and the window's own display. The route builds it from its
/// [`VideoSurface`](super::surface::VideoSurface).
pub(super) struct Target {
    /// The window's `wl_display`, which the EGL display is made from.
    pub(super) display: Display,
    /// The video surface's own `wl_surface`, which the `wl_egl_window` is made
    /// on.
    pub(super) surface: ObjectId,
}

/// The run's render thread (design D2, D9): its commands' channel and its
/// handle.
#[derive(Debug)]
pub(super) struct Present {
    /// The commands, and the wakes mpv's update callback turns into them.
    inputs: Sender<Command>,
    /// The thread, while it runs.
    thread: Option<JoinHandle<()>>,
}

/// What one command asks the thread for (design D9).
enum Command {
    /// Present the stage box at its physical buffer size.
    Show { buffer: Extent },
    /// Show no picture: two pixels, still drawing on wakes.
    Hide,
    /// mpv's update callback says a frame is waiting, or the display state
    /// changed.
    Wake,
    /// Free the render context, then the EGL objects, and end the thread.
    End,
}

/// What the thread reports before it starts serving commands (design D3): its
/// render context exists, or why it does not.
enum Started {
    /// mpv's render context exists on this thread's GL context.
    Made,
    /// A step failed; the text is the reason the Owner fails the run with.
    Failed(String),
}

impl Present {
    /// Start the run's render thread over `core`, hidden at two pixels with
    /// interval 0 (design D9).
    ///
    /// It answers only once mpv's render context exists, so the run's first
    /// `loadfile` never finds a core with no output (design D3), and a step that
    /// failed answers with its reason instead.
    pub(super) fn start(core: Arc<Mpv>, target: Target) -> Result<Self, RouteError> {
        let (inputs, input) = mpsc::channel();
        let (started, startup) = mpsc::channel();
        let wake = inputs.clone();
        let thread = thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || run(&core, target, &input, wake, &started))
            .map_err(|error| {
                RouteError::new(format!("the render thread did not start: {error}"))
            })?;
        match startup.recv() {
            Ok(Started::Made) => Ok(Self {
                inputs,
                thread: Some(thread),
            }),
            Ok(Started::Failed(reason)) => {
                let _ = thread.join();
                Err(RouteError::new(reason))
            }
            Err(_) => {
                let _ = thread.join();
                Err(RouteError::new(
                    "the render thread ended before its context was made",
                ))
            }
        }
    }

    /// Present the box at `buffer`'s physical pixels (design D9, D11): the
    /// surface's destination is the main thread's, so this thread resizes the
    /// `wl_egl_window`, draws the frame it has at the new size, and swaps. The
    /// swap and the main thread's destination commit land in the same frame,
    /// because a resize leaves the subsurface in sync mode.
    pub(super) fn show(&self, buffer: Extent) {
        let _ = self.inputs.send(Command::Show { buffer });
    }

    /// Show no picture while keeping mpv's pace (design D9): the buffer shrinks
    /// to two pixels, and the thread keeps drawing on wakes.
    pub(super) fn hide(&self) {
        let _ = self.inputs.send(Command::Hide);
    }

    /// Free the render context on this thread, with its GL context current, and
    /// then end the thread (design D2, D9). The core the context borrows is the
    /// caller's to drop after this returns.
    pub(super) fn end(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        let _ = self.inputs.send(Command::End);
        if thread.join().is_err() {
            tracing::debug!(target: "gui_video", "the render thread ended in a panic");
        }
    }
}

impl Drop for Present {
    fn drop(&mut self) {
        self.end();
    }
}

/// One render thread (design D9), from its EGL objects to its command loop.
///
/// The order of these locals is the free order of design D2 and D9: the render
/// context goes first, then — inside [`Egl`] — the EGL window surface, the
/// `wl_egl_window`, the GL context, and the EGL display.
fn run(
    core: &Arc<Mpv>,
    target: Target,
    input: &Receiver<Command>,
    wake: Sender<Command>,
    started: &Sender<Started>,
) {
    let Target { display, surface } = target;
    let window = match WlEglSurface::new(surface, HIDDEN.width, HIDDEN.height) {
        Ok(window) => window,
        Err(error) => {
            failed(
                started,
                format!("the video surface has no EGL window: {error}"),
            );
            return;
        }
    };
    let egl = match Egl::make(display, window) {
        Ok(egl) => egl,
        Err(error) => {
            failed(started, error.to_string());
            return;
        }
    };
    if let Err(error) = egl.make_current() {
        failed(started, error.to_string());
        return;
    }
    // The thread starts hidden (design D9), at the two pixels the
    // `wl_egl_window` was made at. Interval 0 for the thread's whole life: no
    // swap waits for a frame callback the compositor may never send.
    pace(&egl);
    let mut context = match make_context(core, &egl, display) {
        Ok(context) => context,
        Err(error) => {
            failed(started, error.to_string());
            return;
        }
    };
    // The callback runs on mpv's own thread, and only pokes this one: a wrapper
    // that sent `End` before it would leave the callback sending into nothing,
    // which the failed send covers.
    context.set_update_callback(move || {
        let _ = wake.send(Command::Wake);
    });
    if started.send(Started::Made).is_err() {
        return;
    }
    serve(&egl, &context, input);
}

/// Make mpv's render context on this thread (design D9): the OpenGL API, EGL's
/// `get_proc_address`, and the window's own display, so hardware decode
/// interoperates with this GL context and needs no copy.
fn make_context<'a>(
    core: &'a Mpv,
    egl: &Egl,
    display: Display,
) -> Result<RenderContext<'a>, RouteError> {
    let params = [
        RenderParam::ApiType(RenderParamApiType::OpenGl),
        RenderParam::InitParams(OpenGLInitParams {
            get_proc_address: egl::frame_proc_address,
            ctx: egl.instance_ptr(),
        }),
        RenderParam::WaylandDisplay(display.ptr().cast_const()),
    ];
    core.create_render_context::<ProcContext>(params)
        .map_err(|error| RouteError::new(format!("mpv made no render context: {error}")))
}

/// The thread's loop (design D9): a shown box, a hidden one, and mpv's wakes,
/// until the run's end.
///
/// One blocking receive, then every command already waiting, folded by
/// [`settle`] into one act (commit 1e183de70, live test 2026-12-13). A batch
/// that changed the box resizes the `wl_egl_window` once and draws once at the
/// size it ends at; a batch that only woke draws once; a batch that carries the
/// run's `End` ends.
fn serve(egl: &Egl, context: &RenderContext<'_>, input: &Receiver<Command>) {
    let mut current = HIDDEN;
    while let Ok(first) = input.recv() {
        let batch = settle(first, input.try_iter());
        if batch.end {
            break;
        }
        if let Some(buffer) = batch.buffer {
            current = buffer;
            egl.resize(current);
            if current != HIDDEN {
                draw(egl, context, current, true);
            }
        } else if batch.wake {
            draw(egl, context, current, false);
        }
    }
}

/// What a batch of waiting commands settles to (design D11): the box the batch
/// ends at, whether it wakes, and whether the run ends.
struct Batch {
    /// The box the batch settles at, when it changed one: the last `Show` or
    /// `Hide` in it, so a later size replaces an earlier one.
    buffer: Option<Extent>,
    /// Whether the batch carries a wake: every `Wake` in it collapses to one.
    wake: bool,
    /// Whether the batch carries the run's `End`, which wins over everything.
    end: bool,
}

/// Fold the batch that starts at `first` and goes on through `rest`, in the
/// order the thread received them (commit 1e183de70, live test 2026-12-13).
fn settle(first: Command, rest: impl Iterator<Item = Command>) -> Batch {
    let mut batch = Batch {
        buffer: None,
        wake: false,
        end: false,
    };
    for command in std::iter::once(first).chain(rest) {
        match command {
            // What the batch asked for before the end does not matter: the
            // thread stops.
            Command::End => {
                return Batch {
                    buffer: None,
                    wake: false,
                    end: true,
                };
            }
            Command::Wake => batch.wake = true,
            Command::Hide => batch.buffer = Some(HIDDEN),
            Command::Show { buffer } => batch.buffer = Some(buffer),
        }
    }
    batch
}

/// Set the swap interval to 0 (design D9). A refusal costs the pacing, not the
/// picture: the driver's default stands.
fn pace(egl: &Egl) {
    if let Err(error) = egl.swap_interval() {
        tracing::debug!(
            target: "gui_video",
            error = %error,
            "the swap interval was not set"
        );
    }
}

/// Draw mpv's current frame into framebuffer 0 and put it on the surface
/// (design D9). `forced` draws even when mpv announces no frame: a resize, and
/// the frame a newly shown surface must carry, need the current picture while
/// the core is paused too. The swap is what commits the surface.
fn draw(egl: &Egl, context: &RenderContext<'_>, buffer: Extent, forced: bool) {
    let announced = context
        .update()
        .is_ok_and(|flags| flags & mpv_render_update::Frame != 0);
    if !forced && !announced {
        return;
    }
    if let Err(error) = context.render::<ProcContext>(0, buffer.width, buffer.height, FLIP_Y) {
        tracing::debug!(target: "gui_video", error = %error, "mpv drew no frame");
        return;
    }
    if let Err(error) = egl.swap_buffers() {
        tracing::debug!(
            target: "gui_video",
            error = %error,
            "the frame did not reach the compositor"
        );
        return;
    }
    // Only a frame that reached the compositor tells mpv when it was shown.
    context.report_swap();
}

/// Report a failed start (design D3): the Owner fails the run with this reason.
fn failed(started: &Sender<Started>, reason: String) {
    tracing::debug!(
        target: "gui_video",
        reason,
        "the render thread could not make its render context"
    );
    let _ = started.send(Started::Failed(reason));
}

#[cfg(test)]
mod tests;
