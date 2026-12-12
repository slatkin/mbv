//! The window's video route (`add-gui-inline-video` design D8, D9): the
//! root-scope value that hosts the mpv core of one video playback run, the GL
//! render context that draws it, and the texture the stage widget samples.
//!
//! One run, one core (D2). The route makes the core from the Owner's request
//! (D3: the run's `spawn_args` options as core options, the window's own added,
//! `vo=libmpv` set again after `mpv_initialize`), makes the render context on
//! the main thread (D9), and answers the Owner only then, so its first
//! `loadfile` never finds a core with no render context. A failure answers
//! `failed` with the text the Owner fails the run with. The core lives exactly
//! as long as the run: the run's `quit` shuts it down, the worker reports it,
//! and the route frees the render context *before* it drops the core (D2, D9).
//!
//! Threads (D8, D9). The route value stays on the main thread: its render
//! context, its GL framebuffer and texture, the texture's `wgpu` wrapper, and
//! the target size are only ever touched there. A route worker thread runs the
//! core's event loop (the shutdown, `dwidth` and `dheight`) and sends the
//! pointer commands the stage widget forwards (`mouse`, `keydown` and `keyup`
//! `MBTN_LEFT`); only that thread calls the core's normal API. libmpv's update
//! callback is the window's own ([`FrameWake`]): it sends the window's frame
//! event, and the main thread then renders the frame the core announced.
//!
//! What the later tasks call:
//!
//! - the request handler starts a run with [`VideoRoute::start`];
//! - the frame event drains and renders with [`VideoRoute::frame`], and asks
//!   the window for a redraw when it returns `true` (task 8.3; the event and
//!   the wake that sends it are `launch::VideoFrameEvent`). Both need the
//!   window's device: `anyrender::RenderContext::renderer_specific_context()`
//!   on the window renderer, downcast to `dioxus_native::DeviceHandle`;
//! - the stage widget reports its box's physical pixels with
//!   [`VideoRoute::set_target`], its mounted flag with
//!   [`VideoRoute::set_mounted`], forwards the pointer with
//!   [`VideoRoute::pointer`], and paints the texture [`VideoRoute::texture`]
//!   hands out (task 9.1).

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use dioxus_native::DeviceHandle;
use dioxus_native::prelude::{ReadableExt as _, Signal, VirtualDom, WritableExt as _};
use dioxus_native::winit::raw_window_handle::RawDisplayHandle;
use mbv_client_core::WindowVideoCoreRequest;

use crate::window::input::f32_from_f64;

use self::core::{Core, Report};
use self::render::{FrameSize, GlRender};

mod core;
mod options;
mod render;

/// One pointer command the stage widget forwards to the core (design D8, D11).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pointer {
    /// A motion at a point in the frame's pixel space, so mpv's own OSD hit
    /// tests line up with the box the widget painted.
    Move { x: f64, y: f64 },
    /// The left button went down.
    LeftPress,
    /// The left button came up.
    LeftRelease,
}

/// The edge libmpv's update callback wakes the window on (design D9). The route
/// installs it on every render context it makes; the window answers it with its
/// frame event. It runs on mpv's render thread, so it touches no mpv API and no
/// route state.
pub type FrameWake = Arc<dyn Fn() + Send + Sync + 'static>;

/// Why the window could not host a run's core (design D3): the reason the
/// `failed` reply carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteError {
    reason: String,
}

impl RouteError {
    /// A route failure with its reason text.
    pub(super) fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }

    /// The reason text the Owner fails the run with.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl fmt::Display for RouteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

impl std::error::Error for RouteError {}

/// The window's video route (design D8): the root-scope value every part of the
/// window reads through a handle. The Pin/Unpin re-dock keeps the `VirtualDom`,
/// so it keeps the route across a new window, and the route re-creates its
/// render context on the window's new device (D9).
#[derive(Clone)]
pub struct VideoRoute {
    state: Rc<RefCell<RouteState>>,
}

/// What the route holds between events. The main thread is its only reader and
/// writer.
#[derive(Default)]
struct RouteState {
    /// The run the route hosts, while its core lives (design D2).
    run: Option<Run>,
    /// The video's display size, from the core's `dwidth` and `dheight` (design
    /// D8, D11).
    video: Option<FrameSize>,
    /// The stage's box in the frame's physical pixels, as its last paint
    /// reported it (design D9). It survives an unmounted stage, so the core
    /// keeps drawing a frame while nothing shows it.
    target: Option<FrameSize>,
    /// Whether a stage widget is mounted (design D8, D11).
    mounted: bool,
}

/// One hosted run: the core, its render context, and the worker's report
/// channel.
struct Run {
    /// The run the Owner named, so the reply names it back (design D3).
    id: u64,
    core: Core,
    render: GlRender,
    reports: Receiver<Report>,
}

impl Run {
    /// Host `request`'s run (design D3, D9): the core, then the render context,
    /// so a core that never got one is torn down here instead of left with a
    /// video output of its own.
    fn start(
        request: &WindowVideoCoreRequest,
        device: &DeviceHandle,
        display: RawDisplayHandle,
        wake: FrameWake,
    ) -> Result<Self, RouteError> {
        let (core, reports) = Core::create(&request.options)?;
        let render = GlRender::create(core.mpv(), device, display, wake)?;
        Ok(Self {
            id: request.run,
            core,
            render,
            reports,
        })
    }

    /// Drain the worker's reports (design D8): the video's display size, and the
    /// run's end.
    fn take_reports(&mut self) -> Drained {
        let mut drained = Drained::Nothing;
        for report in self.reports.try_iter() {
            drained = match report {
                Report::Video(size) => {
                    Drained::Video(size.map(|(width, height)| FrameSize { width, height }))
                }
                // The worker sends this last, and stops after it.
                Report::Ended => return Drained::Ended,
            };
        }
        drained
    }

    /// Render the core's next frame into the route's texture (design D9).
    /// `true` when a frame went into it, at the stage's size or, while no stage
    /// shows it, at the hidden one.
    fn frame(&mut self, device: &DeviceHandle, target: Option<FrameSize>, mounted: bool) -> bool {
        self.render.frame(self.core.mpv(), device, target, mounted)
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        // The render context must go before the core does (design D2, D9); the
        // core's own drop ends its worker thread and its handle.
        self.render.free();
    }
}

/// What one drain of the worker's reports found (design D8).
enum Drained {
    /// The worker reported nothing since the last drain.
    Nothing,
    /// The video's display size, or `None` while the core has no video.
    Video(Option<FrameSize>),
    /// The core shut down: the run is over.
    Ended,
}

impl RouteState {
    /// End the run the route hosts, if any (design D2).
    fn stop(&mut self) {
        self.run = None;
        self.video = None;
    }
}

impl VideoRoute {
    /// A route that hosts no run.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: Rc::new(RefCell::new(RouteState::default())),
        }
    }

    /// Host the run `request` names (design D3, D9): the core, the options, the
    /// render context, then the worker thread, and `reply` carries the outcome
    /// under the request's run id. A route that already hosts a run ends it
    /// first — the Owner holds one route, so it asks for one run at a time.
    pub fn start(
        &self,
        request: &WindowVideoCoreRequest,
        device: &DeviceHandle,
        display: RawDisplayHandle,
        wake: FrameWake,
        reply: &dyn Fn(u64, Result<(), String>),
    ) {
        self.stop();
        let outcome = match Run::start(request, device, display, wake) {
            Ok(run) => {
                self.state.borrow_mut().run = Some(run);
                Ok(())
            }
            Err(error) => Err(error.to_string()),
        };
        reply(request.run, outcome);
    }

    /// End the run the route hosts, if any (design D2): the render context goes
    /// before the core, and the core ends with its run.
    pub fn stop(&self) {
        self.state.borrow_mut().stop();
    }

    /// The run the route hosts, while its core lives.
    #[must_use]
    pub fn run(&self) -> Option<u64> {
        self.state.borrow().run.as_ref().map(|run| run.id)
    }

    /// Whether the core has a video (design D11). The stage reads the fact
    /// through the window's signal ([`VideoStage`]), which a poll's change writes,
    /// so this is the route's own copy and no component reads it.
    #[must_use]
    pub fn has_video(&self) -> bool {
        self.state.borrow().video.is_some()
    }

    /// The video's aspect ratio, from `dwidth` and `dheight`, so the stage takes
    /// its height from the video as it does from artwork (design D8, D11).
    #[must_use]
    pub fn aspect(&self) -> Option<f32> {
        let video = self.state.borrow().video?;
        (video.height > 0)
            .then(|| f32_from_f64(f64::from(video.width)) / f32_from_f64(f64::from(video.height)))
    }

    /// The frame texture the stage widget registers, while a run holds one
    /// (design D9, D11). It is a handle: a new one replaces it on a changed
    /// device or a changed target size, so a widget re-reads it at each paint.
    #[must_use]
    pub fn texture(&self) -> Option<wgpu::Texture> {
        self.state.borrow().run.as_ref()?.render.texture()
    }

    /// Report the stage's box in the frame's physical pixels (design D9, D11):
    /// the next frame renders at this size, and a size change re-creates the
    /// texture then. A zero box reports nothing.
    pub fn set_target(&self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.state.borrow_mut().target = Some(FrameSize { width, height });
    }

    /// Report whether a stage widget is mounted (design D8, D11): an unmounted
    /// stage keeps the core playing and asks the window for no redraw.
    pub fn set_mounted(&self, mounted: bool) {
        self.state.borrow_mut().mounted = mounted;
    }

    /// Forward one pointer command to the core (design D8, D11). A route with no
    /// run drops it.
    pub fn pointer(&self, pointer: Pointer) {
        if let Some(run) = self.state.borrow().run.as_ref() {
            run.core.pointer(pointer);
        }
    }

    /// Take what the worker reported since the last call (design D8): the
    /// video's display size, and the run's end. `true` when the video fact
    /// changed — a new display size, or the run's end, which leaves the route
    /// with no video — so the caller that mirrors the fact into the window's
    /// signal writes that change and nothing else.
    #[must_use]
    pub fn poll(&self) -> bool {
        let mut state = self.state.borrow_mut();
        let Some(mut run) = state.run.take() else {
            return false;
        };
        let video = match run.take_reports() {
            Drained::Nothing => {
                state.run = Some(run);
                return false;
            }
            Drained::Video(video) => video,
            Drained::Ended => {
                // The run is over: this drop frees the render context before
                // the core (design D2), and the route's video goes with it, so
                // the stage returns to the still.
                state.stop();
                return true;
            }
        };
        state.run = Some(run);
        let changed = state.video != video;
        state.video = video;
        changed
    }

    /// Render the frame the core announces into the route's texture (design
    /// D9). `true` when a frame went in *and* a stage shows it, so the window
    /// paints; an unmounted stage still renders, at the hidden extent, so the
    /// core keeps its pace and the position advances either way. A route with
    /// no run, no target size, or no frame due draws nothing.
    ///
    /// It drains the worker's reports first, so the one call a frame event makes
    /// reads the video the frame belongs to; a window that wants the size change
    /// as its own fact calls [`VideoRoute::poll`] before this.
    #[must_use]
    pub fn frame(&self, device: &DeviceHandle) -> bool {
        let _ = self.poll();
        let mut state = self.state.borrow_mut();
        let mounted = state.mounted;
        let target = state.target;
        let Some(run) = state.run.as_mut() else {
            return false;
        };
        run.frame(device, target, mounted) && mounted
    }
}

impl fmt::Debug for VideoRoute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state.borrow();
        f.debug_struct("VideoRoute")
            .field("run", &state.run.as_ref().map(|run| run.id))
            .field("video", &state.video)
            .field("mounted", &state.mounted)
            .finish_non_exhaustive()
    }
}

impl Default for VideoRoute {
    fn default() -> Self {
        Self::new()
    }
}

/// The stage's video fact (design D11) as the window's reactive copy of it: the
/// video's aspect ratio while the route's core has video, `None` while it has
/// none and after the run ends. The root hands its signal over and the frame
/// event writes it when [`VideoRoute::poll`] reports the change, so the stage's
/// swap between the still and the run's frame — and the still's return — rides
/// that write's own edge rather than the next unrelated re-render.
#[derive(Clone, Default)]
pub struct VideoStage {
    /// The root's signal, `None` until its tree builds.
    aspect: Rc<RefCell<Option<Signal<Option<f32>>>>>,
}

impl fmt::Debug for VideoStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VideoStage")
            .field("provided", &self.aspect.borrow().is_some())
            .finish_non_exhaustive()
    }
}

impl VideoStage {
    /// A fact no root has provided its signal through yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The root handed its signal over (design D11): called once, while its tree
    /// builds.
    pub fn provide(&self, aspect: Signal<Option<f32>>) {
        *self.aspect.borrow_mut() = Some(aspect);
    }

    /// The video's aspect ratio while the route has video, `None` while it does
    /// not. A component reads the fact here, so its read is what subscribes it to
    /// the frame event's write.
    #[must_use]
    pub fn get(&self) -> Option<f32> {
        self.aspect.borrow().as_ref()?.cloned()
    }

    /// Write the fact the worker reported, from the vdom's runtime, when it
    /// differs from the one the signal holds (design D11). A signal write marks
    /// its subscribers, an equal value included, so the comparison is what keeps
    /// a frame's poll from re-rendering the window.
    pub fn set(&self, vdom: &VirtualDom, aspect: Option<f32>) {
        let Some(mut signal) = *self.aspect.borrow() else {
            return;
        };
        if *signal.peek() == aspect {
            return;
        }
        vdom.in_runtime(move || signal.set(aspect));
    }
}
