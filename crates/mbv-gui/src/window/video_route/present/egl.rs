//! The render thread's EGL objects (`add-gui-inline-video` design D9, D14): the
//! EGL display made from the window's own `wl_display`, a desktop OpenGL
//! context of this thread's own, the EGL window surface on the video surface's
//! `wl_egl_window`, and the `get_proc_address` mpv resolves GL names through.
//!
//! Nothing here is shared with the window's renderer: the display is a platform
//! display on the window's connection, and the context is the only one on it.
//! `dynamic` is what the route loads it with, so a machine without EGL fails one
//! run instead of the window (design D14).
//!
//! Destroying it follows design D9: [`Egl`]'s drop destroys the EGL window
//! surface, then the `wl_egl_window`, then the GL context, and then terminates
//! the display. mpv's render context goes before all of it, on this thread,
//! wherever it is declared (see `super::run`).

use std::ffi::c_void;
use std::ptr;

use khronos_egl as egl;
use khronos_egl::{Context, Display, DynamicInstance, EGL1_5, Surface};
use wayland_egl::WlEglSurface;

use super::{Display as WindowDisplay, Extent, RouteError};

/// `EGL_PLATFORM_WAYLAND_KHR`, which khronos-egl 6.0.0 names no constant for:
/// the platform whose native display is a `wl_display`.
const PLATFORM_WAYLAND: egl::Enum = 0x31D8;

/// The EGL API this thread loads: `libEGL.so.1` at runtime, EGL 1.5 for its
/// platform displays, which is what hands EGL a `wl_display` as a display.
pub(super) type EglInstance = DynamicInstance<EGL1_5>;

/// The value mpv's `get_proc_address` carries (design D9): this thread's own EGL
/// instance, which outlives every render context made through it.
pub(super) type ProcContext = *const EglInstance;

/// The thread's EGL display, GL context, window surface and `wl_egl_window`
/// (design D9).
pub(super) struct Egl {
    /// The loaded API, and the identity [`frame_proc_address`] resolves names
    /// through.
    instance: EglInstance,
    /// The platform display on the window's own `wl_display`.
    display: Display,
    /// The window surface mpv's frames are swapped onto.
    surface: Surface,
    /// This thread's GL context: desktop OpenGL, on the config below.
    context: Context,
    /// The `wl_egl_window` on the video surface, which must be destroyed before
    /// that surface is. It is an `Option` so [`Egl`]'s drop can end it between
    /// the EGL window surface and the GL context (design D9).
    window: Option<WlEglSurface>,
}

impl Egl {
    /// The EGL display, GL context and window surface for `window` (design D9):
    /// a desktop OpenGL context, API-bound, on a config that carries a window
    /// and 8-bit RGB.
    ///
    /// No version or profile is asked for, so the driver names the context,
    /// which is the one mpv's GL renderer expects (it keeps a GL 2.1 floor and
    /// takes whatever the driver offers above it).
    pub(super) fn make(display: WindowDisplay, window: WlEglSurface) -> Result<Self, RouteError> {
        // SAFETY: `load_required` only loads `libEGL.so.1` and resolves its
        // entry points; it refuses an absent library with an error.
        let instance = unsafe { EglInstance::load_required() }.map_err(|error| {
            RouteError::new(format!("no EGL to present the video with: {error}"))
        })?;
        // SAFETY: the native display is the window's live `wl_display`, and the
        // attribute list ends with `ATTRIB_NONE` as EGL requires.
        let display = unsafe {
            instance.get_platform_display(PLATFORM_WAYLAND, display.ptr(), &[egl::ATTRIB_NONE])
        }
        .map_err(|error| RouteError::new(format!("EGL took no platform display: {error}")))?;
        let (major, minor) = instance.initialize(display).map_err(|error| {
            RouteError::new(format!("the EGL display refused to start: {error}"))
        })?;
        tracing::debug!(
            target: "gui_video",
            major,
            minor,
            "the video's EGL display is initialized"
        );
        instance.bind_api(egl::OPENGL_API).map_err(|error| {
            abandon(&instance, display, None);
            RouteError::new(format!("EGL bound no OpenGL API: {error}"))
        })?;
        let config = instance
            .choose_first_config(display, &CONFIG_ATTRIBUTES)
            .map_err(|error| {
                abandon(&instance, display, None);
                RouteError::new(format!("EGL offered no config: {error}"))
            })?
            .ok_or_else(|| {
                abandon(&instance, display, None);
                RouteError::new("EGL offered no OpenGL window config")
            })?;
        let context = instance
            .create_context(display, config, None, &[egl::NONE])
            .map_err(|error| {
                abandon(&instance, display, None);
                RouteError::new(format!("EGL made no GL context: {error}"))
            })?;
        // SAFETY: the native window is the `wl_egl_window` just made on the
        // video surface, which outlives this EGL surface (this struct owns it).
        let surface = unsafe {
            instance.create_window_surface(display, config, window.ptr().cast_mut(), None)
        }
        .map_err(|error| {
            abandon(&instance, display, Some(context));
            RouteError::new(format!("EGL made no window surface: {error}"))
        })?;
        Ok(Self {
            instance,
            display,
            surface,
            context,
            window: Some(window),
        })
    }

    /// Make this thread's GL context current on the window surface, once, and
    /// keep it (design D9): mpv resolves GL names and frees GL objects only
    /// while its context is current, so every call into its render API assumes
    /// this.
    pub(super) fn make_current(&self) -> Result<(), RouteError> {
        self.instance
            .make_current(
                self.display,
                Some(self.surface),
                Some(self.surface),
                Some(self.context),
            )
            .map_err(|error| RouteError::new(format!("the GL context is not current: {error}")))
    }

    /// Set the swap interval the surface paces on to 0 (design D9). The render
    /// thread sets it once, for its whole life, so no swap waits for a frame
    /// callback. mpv paces the frames by their display time.
    pub(super) fn swap_interval(&self) -> Result<(), egl::Error> {
        self.instance.swap_interval(self.display, 0)
    }

    /// Resize the `wl_egl_window` to the buffer's physical pixels (design D9).
    /// The next swap commits it.
    pub(super) fn resize(&self, buffer: Extent) {
        if let Some(window) = self.window.as_ref() {
            window.resize(buffer.width, buffer.height, 0, 0);
        }
    }

    /// Put the frame on the surface (design D9): the swap commits the buffer it
    /// drew. The box's destination is the main thread's, and the window's own
    /// commit carries both (design D11).
    pub(super) fn swap_buffers(&self) -> Result<(), egl::Error> {
        self.instance.swap_buffers(self.display, self.surface)
    }

    /// The instance mpv's `get_proc_address` resolves through (design D9).
    pub(super) fn instance_ptr(&self) -> ProcContext {
        ptr::from_ref(&self.instance)
    }
}

impl Drop for Egl {
    fn drop(&mut self) {
        // Design D9's order, and each step's failure is the compositor's to
        // report: this thread is ending either way.
        let _ = self.instance.destroy_surface(self.display, self.surface);
        drop(self.window.take());
        let _ = self.instance.destroy_context(self.display, self.context);
        let _ = self.instance.terminate(self.display);
    }
}

/// Release what a failed start left on the display (design D9): the GL context
/// it made, and then the display's own initialization, so a machine that cannot
/// present this run does not leak an init count into the next one. The display
/// is the window's `wl_display`-wide one, whose init count is shared, so every
/// `initialize` gets its `terminate` whether or not the thread goes on to draw.
fn abandon(instance: &EglInstance, display: Display, context: Option<Context>) {
    if let Some(context) = context {
        let _ = instance.destroy_context(display, context);
    }
    let _ = instance.terminate(display);
}

/// The config a video frame is presented on (design D9): a window surface, a
/// desktop OpenGL context, and 8-bit RGB with no alpha, because the window
/// surface over it carries the transparency (design D10).
const CONFIG_ATTRIBUTES: [egl::Int; 15] = [
    egl::SURFACE_TYPE,
    egl::WINDOW_BIT,
    egl::RENDERABLE_TYPE,
    egl::OPENGL_BIT,
    egl::RED_SIZE,
    8,
    egl::GREEN_SIZE,
    8,
    egl::BLUE_SIZE,
    8,
    egl::ALPHA_SIZE,
    0,
    egl::DEPTH_SIZE,
    0,
    egl::NONE,
];

/// Resolve a GL name for mpv's render API (design D9). mpv calls this while it
/// makes the render context and while it draws, always on this thread, so it
/// reads nothing but the EGL instance the context was made with.
pub(super) fn frame_proc_address(ctx: &ProcContext, name: &str) -> *mut c_void {
    // SAFETY: `ctx` is the pointer `instance_ptr` handed mpv, which names this
    // thread's own EGL instance; that instance outlives the render context, and
    // is never dropped while mpv can call back.
    let instance = unsafe { &**ctx };
    match instance.get_proc_address(name) {
        Some(address) => address as *mut c_void,
        None => ptr::null_mut(),
    }
}
