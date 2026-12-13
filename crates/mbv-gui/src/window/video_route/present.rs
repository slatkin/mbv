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
//! Two sizes, one surface. A shown video draws at the stage box's physical
//! pixels and swaps at interval 1, so mpv paces the video to the display. A
//! hidden one — no stage widget, so the subsurface is unmapped — draws two
//! pixels at interval 0: an unmapped surface gets no frame callback, and a swap
//! at interval 1 would wait for one. It keeps drawing on wakes, so the video
//! output keeps its pace and the sound and position continue (design D9).
//!
//! Lifetimes and order (design D2, D9). The core's handle is shared as an
//! `Arc<Mpv>`, so mpv outlives the render context that borrows it; the render
//! context is a local of [`run`] declared after the EGL objects, so it is freed
//! first — on this thread, with its GL context still current — and the EGL
//! window surface, the `wl_egl_window`, the GL context, and the EGL display go
//! after it. The route joins this thread before the core drops.
//!
//! What the main thread calls: [`Present::show`] with the box's two sizes and
//! the reply channel whose answer is that frame's commit, [`Present::hide`], and
//! [`Present::end`]. The route forwards the first two to the window through
//! `VideoRoute`, where task 14.5's geometry step reads them.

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
use wayland_protocols::wp::viewporter::client::wp_viewport;

use self::egl::{Egl, ProcContext};
use super::{Extent, RouteError};

mod egl;
#[cfg(test)]
mod tests;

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
/// `wl_egl_window` on, the viewport that sizes that surface to the stage box,
/// and the window's own display. The route builds it from its
/// [`VideoSurface`](super::surface::VideoSurface).
pub(super) struct Target {
    /// The window's `wl_display`, which the EGL display is made from.
    pub(super) display: Display,
    /// The video surface's own `wl_surface`, which the `wl_egl_window` is made
    /// on.
    pub(super) surface: ObjectId,
    /// The video surface's `wp_viewport`, sized from this thread so that the
    /// destination commits with the frame's own swap (design D9, D11).
    pub(super) viewport: wp_viewport::WpViewport,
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

/// What the buffer paces on and how big it is (design D9): the answer
/// [`pacing`] gives a shown and a hidden surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Layout {
    /// The physical pixels the frame draws at.
    pub(super) buffer: Extent,
    /// The swap interval: 1 while the surface shows, 0 while it is unmapped.
    pub(super) interval: i32,
}

/// What one command asks the thread for (design D9).
enum Command {
    /// Present the stage box: its physical buffer size, the logical size its
    /// viewport takes, and the channel answered once the frame at that size is
    /// committed.
    Show {
        buffer: Extent,
        logical: Extent,
        reply: Sender<()>,
    },
    /// Show no picture: two pixels at interval 0, still drawing on wakes.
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

/// The layout a surface draws with (design D9).
///
/// A shown surface takes the box's own physical pixels, and interval 1 paces
/// its swaps on the compositor's frame callbacks. A hidden one takes two pixels
/// and interval 0: nothing calls back an unmapped surface, and a swap that
/// waits for a callback would stop the video output for good.
#[must_use]
pub(super) fn pacing(shown: Option<Extent>) -> Layout {
    match shown {
        Some(buffer) => Layout {
            buffer,
            interval: 1,
        },
        None => Layout {
            buffer: HIDDEN,
            interval: 0,
        },
    }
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

    /// Present the box at `buffer`'s physical pixels, sized by the viewport to
    /// `logical` (design D9, D11), and answer when that frame is committed. The
    /// answer's arrival is what the redraw's bounded wait for a resize reads.
    #[must_use]
    pub(super) fn show(&self, buffer: Extent, logical: Extent) -> Receiver<()> {
        let (reply, answered) = mpsc::channel();
        let _ = self.inputs.send(Command::Show {
            buffer,
            logical,
            reply,
        });
        answered
    }

    /// Show no picture while keeping mpv's pace (design D9): the buffer shrinks
    /// and the swaps stop waiting for a frame callback.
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
    let Target {
        display,
        surface,
        viewport,
    } = target;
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
    // The thread starts hidden (design D9): two pixels, which the `wl_egl_window`
    // was made at, and interval 0, because an unmapped surface is called back
    // for no frame and a swap at interval 1 would wait for one from the first
    // frame on.
    pace(&egl, pacing(None).interval);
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
    serve(&egl, &context, &viewport, input);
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
fn serve(
    egl: &Egl,
    context: &RenderContext<'_>,
    viewport: &wp_viewport::WpViewport,
    input: &Receiver<Command>,
) {
    let mut current = pacing(None);
    for command in input {
        match command {
            Command::End => break,
            Command::Wake => draw(egl, context, current.buffer, false),
            Command::Hide => {
                current = pacing(None);
                egl.resize(current.buffer);
                pace(egl, current.interval);
            }
            Command::Show {
                buffer,
                logical,
                reply,
            } => {
                current = pacing(Some(buffer));
                egl.resize(current.buffer);
                // The destination is surface state, not a request of its own:
                // the swap below commits it with the frame at the new size, so
                // the box and the video change together (design D9, D11).
                viewport.set_destination(logical.width, logical.height);
                pace(egl, current.interval);
                draw(egl, context, current.buffer, true);
                let _ = reply.send(());
            }
        }
    }
}

/// Set the swap interval the surface paces on (design D9). A refusal costs the
/// pacing, not the picture: the driver's default stands.
fn pace(egl: &Egl, interval: i32) {
    if let Err(error) = egl.swap_interval(interval) {
        tracing::debug!(
            target: "gui_video",
            interval,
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
