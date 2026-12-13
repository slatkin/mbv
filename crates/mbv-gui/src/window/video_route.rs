//! The window's video route (`add-gui-inline-video` design D8, D9): the
//! root-scope value that hosts the mpv core of one video playback run.
//!
//! One run, one core (D2). The route makes the core from the Owner's request
//! (D3: the run's `spawn_args` options as core options, the window's own added,
//! `vo=libmpv` set again after `mpv_initialize`) and answers the Owner then, so
//! its first `loadfile` never finds a core with no output. A failure answers
//! `failed` with the text the Owner fails the run with. The core lives exactly
//! as long as the run: the run's `quit` shuts it down, and the worker reports
//! it.
//!
//! Threads (D8). The route value stays on the main thread. A route worker
//! thread runs the core's event loop (the shutdown, `dwidth` and `dheight`) and
//! sends the pointer commands the stage widget forwards (`mouse`, `keydown` and
//! `keyup` `MBTN_LEFT`); only that thread calls the core's normal API. The
//! worker's reports reach the window through [`VideoRoute::poll`].
//!
//! The picture is not the window's to draw (design D9): mpv renders it into a
//! Wayland surface of its own, below the window, and the compositor puts the two
//! together. The render thread that draws it is `present` (task 14.4); the
//! redraw drives its surface with [`VideoRoute::follow_stage`] (task 14.5), and
//! task 14.6 supplies the panel's slide as one of that step's facts.
//!
//! What the window calls:
//!
//! - the request handler starts a run with [`VideoRoute::start`];
//! - the video's display size reaches the stage's fact through
//!   [`VideoRoute::poll`] and [`VideoRoute::aspect`];
//! - the stage widget reports its mounted flag with [`VideoRoute::set_mounted`]
//!   and forwards the pointer with [`VideoRoute::pointer`];
//! - the redraw follows the stage box with [`VideoRoute::follow_stage`], which
//!   drains the surface's events, maps it, moves it, sizes the video, and hides
//!   it while no stage is mounted.

use std::cell::RefCell;
use std::ffi::c_void;
use std::fmt;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use dioxus_native::prelude::{ReadableExt as _, Signal, VirtualDom, WritableExt as _};
use mbv_client_core::WindowVideoCoreRequest;

use crate::window::input::f32_from_f64;

use self::core::{Core, Report};
use self::geometry::{Change, change};
use self::present::{Present, Target};
use self::surface::{Facts, Step, VideoSurface};

mod core;
mod geometry;
mod options;
mod present;
mod surface;
// The offer's facts are read by the shell, which is outside this module.
pub(crate) mod support;
// The window's identity in the surface's placement (`add-gui-inline-video`
// design D9): the shell counts the docks and builds the value a redraw hands in.
pub(crate) use self::surface::{Dock, WindowSurface};

/// A size in pixels (design D9, D11): a stage box's physical buffer, or its
/// logical size in surface coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extent {
    /// The width, in pixels.
    pub width: i32,
    /// The height, in pixels.
    pub height: i32,
}

/// The stage box as one redraw read it (design D11): where the media box's
/// `object` sits in the window, how big it is in surface coordinates, and the
/// physical pixels the render thread draws at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageBox {
    /// The box's top-left corner in window-surface coordinates.
    pub position: (i32, i32),
    /// The box's size in surface coordinates: the viewport's destination.
    pub logical: Extent,
    /// The box's size in physical pixels: the render thread's buffer.
    pub buffer: Extent,
}

impl StageBox {
    /// The box's size, whichever of its two measures moved (design D11): a
    /// scale change moves the buffer alone, and a box change moves the logical
    /// size.
    #[must_use]
    fn size(&self) -> (Extent, Extent) {
        (self.logical, self.buffer)
    }
}

/// The `id` the stage's video box carries (design D11), so the redraw finds the
/// box's rectangle in the document.
pub const STAGE_BOX_ID: &str = "mbv-video-box";

/// Why a run the window asked to host has no picture to draw on: a window that
/// never made its video surface (design D9). The Owner shows it as the run's
/// error.
const NO_SURFACE_REASON: &str = "the window has no video surface to present on";

/// The longest a redraw waits for the render thread's commit of a frame at the
/// box's new size (design D11): past it the window presents, and the video takes
/// its new size one frame later.
const RESIZE_WAIT: Duration = Duration::from_millis(32);

/// Whether this redraw's step leaves the video surface mapped (design D9): the
/// outcomes that show the box, and so the only ones a size may be asked on.
#[must_use]
fn shows(step: Step) -> bool {
    matches!(step, Step::Map | Step::Reparent | Step::Sync | Step::Desync)
}

/// One pointer command the stage widget forwards to the core (design D8, D11).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pointer {
    /// A motion at a point in the video's pixel space, so mpv's own OSD hit
    /// tests line up with the box the widget painted.
    Move { x: f64, y: f64 },
    /// The left button went down.
    LeftPress,
    /// The left button came up.
    LeftRelease,
}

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
/// so it keeps the route across a new window.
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
    video: Option<(u32, u32)>,
    /// Whether a stage widget is mounted (design D8, D11).
    mounted: bool,
    /// The window's video surface, while the window hosts one (design D9).
    surface: Option<VideoSurface>,
    /// The stage box the last redraw read (design D11), so a redraw does only
    /// what changed.
    stage: Option<StageBox>,
    /// Whether the render thread was last asked to show the video (design D9):
    /// a stage that goes hides it once, and a stage that mounts shows it.
    shown: bool,
}

/// One hosted run: the render thread, the core, and the worker's report
/// channel.
///
/// `present` is declared first so it drops first (design D2, D9): the render
/// thread frees mpv's render context on that thread, with its GL context
/// current, before the core it borrows ends.
struct Run {
    /// The run the Owner named, so the reply names it back (design D3).
    id: u64,
    /// The render thread, which draws the video and presents it (design D9).
    present: Present,
    /// The core, whose worker owns its event loop (design D8).
    core: Core,
    /// What the worker reported.
    reports: Receiver<Report>,
}

impl Run {
    /// Host `request`'s run (design D3): the core, the render thread on the
    /// window's video surface, and the core's worker.
    fn start(request: &WindowVideoCoreRequest, target: Option<Target>) -> Result<Self, RouteError> {
        let target = target.ok_or_else(|| RouteError::new(NO_SURFACE_REASON))?;
        let (core, reports) = Core::create(&request.options)?;
        let mpv = core
            .handle()
            .ok_or_else(|| RouteError::new("the core holds no handle to render with"))?;
        let present = Present::start(mpv, target)?;
        Ok(Self {
            id: request.run,
            present,
            core,
            reports,
        })
    }

    /// Ask the render thread for the stage box's size (design D9, D11), and take
    /// the channel whose answer is that frame's commit.
    fn resize(&self, buffer: Extent, logical: Extent) -> Receiver<()> {
        self.present.show(buffer, logical)
    }

    /// Show no picture while the video keeps its pace (design D9).
    fn hide(&self) {
        self.present.hide();
    }

    /// Drain the worker's reports (design D8): the video's display size, and the
    /// run's end.
    fn take_reports(&mut self) -> Drained {
        let mut drained = Drained::Nothing;
        for report in self.reports.try_iter() {
            drained = match report {
                Report::Video(size) => Drained::Video(size),
                // The worker sends this last, and stops after it.
                Report::Ended => return Drained::Ended,
            };
        }
        drained
    }
}

/// What one drain of the worker's reports found (design D8).
enum Drained {
    /// The worker reported nothing since the last drain.
    Nothing,
    /// The video's display size, or `None` while the core has no video.
    Video(Option<(u32, u32)>),
    /// The core shut down: the run is over.
    Ended,
}

impl RouteState {
    /// End the run the route hosts, if any (design D2): the render thread first,
    /// then the core it drew with.
    fn end_run(&mut self) {
        self.run = None;
        self.video = None;
    }

    /// End the run and let the video surface go (design D2, D9): the surface the
    /// render thread's `wl_egl_window` sat on cannot outlive the thread, and the
    /// route keeps no picture between runs.
    fn stop(&mut self) {
        self.end_run();
        self.surface = None;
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

    /// Host the run `request` names (design D3): the core, then the render
    /// thread on the route's video surface, and `reply` carries the outcome
    /// under the request's run id. The Owner holds one route, so it asks for one
    /// run at a time: a run the route still hosts ends first.
    pub fn start(&self, request: &WindowVideoCoreRequest, reply: &dyn Fn(u64, Result<(), String>)) {
        let target = {
            let mut state = self.state.borrow_mut();
            state.end_run();
            state.surface.as_ref().map(VideoSurface::target)
        };
        let outcome = match Run::start(request, target) {
            Ok(run) => {
                self.state.borrow_mut().run = Some(run);
                Ok(())
            }
            Err(error) => Err(error.to_string()),
        };
        reply(request.run, outcome);
    }

    /// End the run the route hosts, if any (design D2): the core ends with its
    /// run, and the video goes back to the still.
    pub fn stop(&self) {
        self.state.borrow_mut().stop();
    }

    /// The video's aspect ratio, from `dwidth` and `dheight`, so the stage takes
    /// its height from the video as it does from artwork (design D8, D11).
    #[must_use]
    pub fn aspect(&self) -> Option<f32> {
        let (width, height) = self.state.borrow().video?;
        (height > 0).then(|| f32_from_f64(f64::from(width)) / f32_from_f64(f64::from(height)))
    }

    /// Report whether a stage widget is mounted (design D8, D11): an unmounted
    /// stage keeps the core playing and shows no picture.
    pub fn set_mounted(&self, mounted: bool) {
        self.state.borrow_mut().mounted = mounted;
    }

    /// Make the route's video surface on the window's own connection (design
    /// D9), unmapped: `display` is the window's own `wl_display`, from its raw
    /// display handle, and the render thread makes its EGL window on the
    /// surface. The redraw's step maps it on the window surface the window holds
    /// then, once a stage is mounted (task 14.5). A run that drew on an older
    /// surface ends before the new one replaces it, and a route with a surface
    /// already drops it: a window has one surface at a time.
    pub fn attach_surface(&self, display: *mut c_void) -> Result<(), RouteError> {
        let mut state = self.state.borrow_mut();
        state.stop();
        let surface = VideoSurface::create(display)?;
        state.surface = Some(surface);
        Ok(())
    }

    /// Ask the run's render thread for the stage box's size (design D9, D11):
    /// `buffer` is the box's physical pixels and `logical` its size in surface
    /// coordinates. The answer channel is answered once the frame at that size
    /// is committed, which is the redraw's bounded wait. `None` while the route
    /// hosts no run.
    #[must_use]
    pub fn resize_video(&self, buffer: Extent, logical: Extent) -> Option<Receiver<()>> {
        Some(self.state.borrow().run.as_ref()?.resize(buffer, logical))
    }

    /// Show no picture while the run keeps playing (design D9, D11): the stage
    /// unmounted, so its subsurface is unmapped and a swap must not wait for a
    /// frame callback. A route with no run does nothing.
    pub fn hide_video(&self) {
        if let Some(run) = self.state.borrow().run.as_ref() {
            run.hide();
        }
    }

    /// Dispatch the video surface's pending events without waiting for any
    /// (design D9). The surface's queue is the main thread's, and a creation
    /// step leaves it undispatched, so the redraw drains it each frame (task
    /// 14.5) and no event piles up.
    pub fn drain(&self) {
        if let Some(video) = self.state.borrow_mut().surface.as_mut() {
            video.drain();
        }
    }

    /// Take this redraw's step on the video surface (design D9, D11) over the
    /// facts the window holds: whether a stage widget is mounted, whether the
    /// panel is fully shown, the window the redraw presents, and whether the
    /// stage box changed size since the last redraw. `Step::Sync` is the resize
    /// whose commit the caller waits for (task 14.4).
    pub(crate) fn surface_step(
        &self,
        mounted: bool,
        panel_shown: bool,
        window: WindowSurface,
        resized: bool,
    ) -> Step {
        let mut state = self.state.borrow_mut();
        let Some(video) = state.surface.as_mut() else {
            return Step::Nothing;
        };
        let facts = Facts {
            mounted,
            panel_shown,
            placement: video.placement(window),
            resized,
        };
        let decided = surface::step(facts);
        match decided {
            Step::Map | Step::Reparent => {
                if let Err(error) = video.map(window) {
                    tracing::debug!(
                        target: "gui_video",
                        error = %error,
                        "the video surface did not map"
                    );
                }
            }
            Step::Unmap => video.unmap(),
            Step::Sync => video.set_sync(true),
            Step::Desync => video.set_sync(false),
            Step::Nothing => {}
        }
        decided
    }

    /// Move the video surface's box in window-surface coordinates (design D9,
    /// D11).
    pub fn move_surface(&self, x: i32, y: i32) {
        if let Some(video) = self.state.borrow_mut().surface.as_mut() {
            video.set_position(x, y);
        }
    }

    /// One redraw's geometry step (design D11): `stage` is the box the redraw
    /// read, `None` while no stage widget is painted; `panel_shown` is whether
    /// pinwin shows the panel whole, and `window` the window the redraw presents.
    ///
    /// The surface's events drain first, so no event piles up between redraws.
    /// Then the redraw takes its surface step over the facts the window holds, a
    /// moved box moves the subsurface, and a changed — or a freshly mapped — box
    /// asks the render thread for the new size and waits for that frame's commit
    /// no longer than [`RESIZE_WAIT`]. A stage that went hides the video once, so
    /// the run keeps its pace with no picture.
    pub(crate) fn follow_stage(
        &self,
        stage: Option<StageBox>,
        panel_shown: bool,
        window: WindowSurface,
    ) {
        self.drain();
        let mounted = self.state.borrow().mounted;
        let change = self.record(stage);
        let resized = matches!(change, Change::Resize | Change::Both);
        let step = self.surface_step(mounted, panel_shown, window, resized);
        if let Some(stage) = stage {
            let placed = matches!(step, Step::Map | Step::Reparent);
            if placed || matches!(change, Change::Move | Change::Both) {
                self.move_surface(stage.position.0, stage.position.1);
            }
            // Only a mapped surface takes a size: a hidden one draws two
            // pixels, so an unmapped surface holds no box-sized buffer (design
            // D9).
            if shows(step) && (placed || resized) {
                self.resize_and_wait(stage);
            }
        }
        self.set_shown(mounted);
    }

    /// Take this redraw's box as the one the next redraw compares against
    /// (design D11), and answer what changed. A box read before the route has a
    /// surface is no fact to keep: the surface's first map places and sizes it.
    fn record(&self, box_: Option<StageBox>) -> Change {
        let mut held = self.state.borrow_mut();
        if held.surface.is_none() {
            return Change::Nothing;
        }
        let Some(now) = box_ else {
            return Change::Nothing;
        };
        let change = change(held.stage, now);
        held.stage = Some(now);
        change
    }

    /// Ask the render thread for the box's two sizes and wait, once, for that
    /// frame's commit (design D11): past [`RESIZE_WAIT`] the window presents, and
    /// the video takes its new size one frame later.
    fn resize_and_wait(&self, stage: StageBox) {
        let Some(answer) = self.resize_video(stage.buffer, stage.logical) else {
            return;
        };
        if let Err(error) = answer.recv_timeout(RESIZE_WAIT) {
            tracing::debug!(
                target: "gui_video",
                error = %error,
                "the frame at the box's new size was not committed in time"
            );
        }
    }

    /// Follow the stage's mounted fact with the render thread (design D9, D11):
    /// a stage that goes hides the picture once, and a stage that mounts shows it
    /// through the map's own resize.
    fn set_shown(&self, mounted: bool) {
        let hide = {
            let mut state = self.state.borrow_mut();
            let shown = state.shown;
            state.shown = mounted;
            shown && !mounted
        };
        if hide {
            self.hide_video();
        }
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
                // The run is over: its render thread and its core end before the
                // surface they drew on, and the route's video goes with them, so
                // the stage returns to the still (design D2, D9).
                drop(run);
                state.stop();
                return true;
            }
        };
        state.run = Some(run);
        let changed = state.video != video;
        state.video = video;
        changed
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
/// none and after the run ends. The root hands its signal over and the window
/// writes it when [`VideoRoute::poll`] reports the change, so the stage's swap
/// between the still and the run's video — and the still's return — rides that
/// write's own edge rather than the next unrelated re-render.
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
    /// the window's write.
    #[must_use]
    pub fn get(&self) -> Option<f32> {
        self.aspect.borrow().as_ref()?.cloned()
    }

    /// Write the fact the worker reported, from the vdom's runtime, when it
    /// differs from the one the signal holds (design D11). A signal write marks
    /// its subscribers, an equal value included, so the comparison is what keeps
    /// a poll from re-rendering the window.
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
