//! The window comes forward in place (`add-gui-inline-video` design D19).
//!
//! A launch that finds this window already open asks it to come forward: the
//! core thread forwards the Owner's `FocusWindow` as
//! [`WindowEvent::FocusWindow`](crate::window::channel::WindowEvent::FocusWindow),
//! and the drain hands it here. A pinned window shows its hidden panel through
//! the toggle the Owner's own toggle uses, and takes no activation — a
//! layer-shell surface has none to take. An unpinned window passes the launch's
//! token to `xdg_activation_v1` on the surface it already paints: the binding is
//! made over the `wl_display` winit holds, `Backend::from_foreign_display` takes
//! that display as the raw handle winit reports, and the whole binding lives on
//! its own event queue for that one call. The window is never re-created, so the
//! video route, the document, and every window fact continue. With no token, or
//! with no `xdg_activation_v1` to bind, the window asks the compositor for
//! attention instead.
//!
//! The choice is [`step`], a pure function of the three facts the window holds,
//! so every outcome is testable without a display.

use std::ffi::c_void;
use std::fmt;

use dioxus_native::winit::raw_window_handle::{
    HasDisplayHandle as _, HasWindowHandle as _, RawDisplayHandle, RawWindowHandle,
    WaylandDisplayHandle, WaylandWindowHandle,
};
use dioxus_native::winit::window::{UserAttentionType, Window};
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{BindError, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_surface};
use wayland_client::{Connection, Dispatch, Proxy as _, QueueHandle};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::{self, XdgActivationV1};

/// What a focus request does to the window (design D19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Pinned with a hidden panel: show it through the existing toggle path,
    /// which is the one an accepted toggle takes.
    ShowPanel,
    /// Pinned with a shown panel: the panel is already there, and an
    /// activation is not this window's to take.
    Nothing,
    /// Unpinned with a token: activate the window's own surface. A bind the
    /// compositor refuses takes the outcome below.
    Activate,
    /// Unpinned with no token: ask the compositor for attention. So does a
    /// failed bind, an [`ActivationError::NoGlobal`] included.
    Attention,
}

/// The step a focus request takes (design D19), over the three facts the window
/// holds: whether the window is pinned, whether its panel is hidden, and the
/// token the launch brought (if any). Whether the compositor offers
/// `xdg_activation_v1` is not one of them: only the bind answers that, and
/// [`activate`]'s failure is what falls back to [`Step::Attention`].
#[must_use]
pub fn step(pinned: bool, panel_hidden: bool, token: Option<&str>) -> Step {
    match (pinned, panel_hidden) {
        (true, true) => Step::ShowPanel,
        (true, false) => Step::Nothing,
        (false, _) if token.is_some() => Step::Activate,
        (false, _) => Step::Attention,
    }
}

/// Bring the window forward in place (design D19). `show_panel` is the window's
/// existing toggle path, run only when the panel is hidden and the window is
/// pinned, so the frame gate follows it as it follows the Owner's own toggle.
pub fn come_forward(
    window: &dyn Window,
    pinned: bool,
    panel_hidden: bool,
    token: Option<&str>,
    show_panel: impl FnOnce(),
) {
    match step(pinned, panel_hidden, token) {
        Step::ShowPanel => show_panel(),
        Step::Nothing => {}
        Step::Attention => request_attention(window),
        // The bind is what answers for the global: a compositor without
        // `xdg_activation_v1`, or a failed request, takes the fourth outcome.
        Step::Activate => {
            let activated = token.is_some_and(|token| activate(window, token).is_ok());
            if !activated {
                request_attention(window);
            }
        }
    }
}

/// Asks the compositor for attention (design D19): what a window with no token,
/// or no `xdg_activation_v1` to bind, does instead.
pub fn request_attention(window: &dyn Window) {
    window.request_user_attention(Some(UserAttentionType::Informational));
    tracing::info!(target: "gui_window", "the window asks for attention");
}

/// Activates this window's surface with the launch's `token` (design D19).
///
/// The connection is the window's own `wl_display`, wrapped for this one call:
/// the bind lives on its own event queue, and the whole binding is dropped when
/// the call returns. A failure logs one warning and answers `Err`, and the
/// caller asks for attention instead.
pub fn activate(window: &dyn Window, token: &str) -> Result<(), ActivationError> {
    let result = wayland_handles(window)
        .and_then(|(display, surface)| activate_over(display, surface, token));
    if let Err(error) = &result {
        tracing::warn!(
            target: "gui_window",
            reason = %error,
            "the window could not activate itself"
        );
    }
    result
}

/// Why an activation did not reach the compositor (design D19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivationError {
    /// The window is not on Wayland, so it has no `wl_display` and no
    /// `wl_surface` to hand the token to.
    NotWayland,
    /// The compositor offers no `xdg_activation_v1` global.
    NoGlobal,
    /// The bind, the request, or the roundtrip failed. The text is the
    /// library's own.
    Failed(String),
}

impl fmt::Display for ActivationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotWayland => f.write_str("the window is not a Wayland surface"),
            Self::NoGlobal => f.write_str("the compositor offers no xdg_activation_v1"),
            Self::Failed(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for ActivationError {}

/// The window's own `wl_display` and `wl_surface` (design D19), or
/// [`ActivationError::NotWayland`] when it has neither. The video route makes
/// its own surface from the same pair (design D9).
pub(super) fn wayland_handles(
    window: &dyn Window,
) -> Result<(*mut c_void, *mut c_void), ActivationError> {
    let display = window
        .display_handle()
        .map_err(|_error| ActivationError::NotWayland)?
        .as_raw();
    let surface = window
        .window_handle()
        .map_err(|_error| ActivationError::NotWayland)?
        .as_raw();
    match (display, surface) {
        (
            RawDisplayHandle::Wayland(WaylandDisplayHandle { display, .. }),
            RawWindowHandle::Wayland(WaylandWindowHandle { surface, .. }),
        ) => Ok((display.as_ptr(), surface.as_ptr())),
        _ => Err(ActivationError::NotWayland),
    }
}

/// The activation itself, over the window's display and surface (design D19).
fn activate_over(
    display: *mut c_void,
    surface: *mut c_void,
    token: &str,
) -> Result<(), ActivationError> {
    // SAFETY: `display` is the window's own `wl_display` from its live raw
    // display handle, so it outlives this call; `from_foreign_display` builds a
    // backend on it that owns nothing, and winit keeps the connection.
    let backend = unsafe { Backend::from_foreign_display(wayland_pointer(display)) };
    let conn = Connection::from_backend(backend);
    let (globals, queue) = registry_queue_init::<Bind>(&conn)
        .map_err(|error| ActivationError::Failed(error.to_string()))?;
    let activation = globals
        .bind::<XdgActivationV1, Bind, ()>(&queue.handle(), 1..=1, ())
        .map_err(|error| match error {
            BindError::NotPresent => ActivationError::NoGlobal,
            other @ BindError::UnsupportedVersion => ActivationError::Failed(other.to_string()),
        })?;
    let surface = surface_proxy(&conn, surface)?;
    activation.activate(token.to_owned(), &surface);
    conn.roundtrip()
        .map(|_| ())
        .map_err(|error| ActivationError::Failed(error.to_string()))
}

/// The window's `wl_surface` as a proxy on `conn` (design D19). The proxy wraps
/// the object the window already has: it is dropped without a `destroy`
/// request, so the window keeps its surface.
fn surface_proxy(
    conn: &Connection,
    surface: *mut c_void,
) -> Result<wl_surface::WlSurface, ActivationError> {
    // SAFETY: `surface` is the window's own live `wl_surface` from its raw
    // window handle, and it outlives this call.
    let id =
        unsafe { ObjectId::from_ptr(wl_surface::WlSurface::interface(), wayland_pointer(surface)) }
            .map_err(|_error| {
                ActivationError::Failed("the window's surface is not a wl_surface".to_owned())
            })?;
    wl_surface::WlSurface::from_id(conn, id).map_err(|_error| {
        ActivationError::Failed("the surface is not this connection's".to_owned())
    })
}

/// The raw handle as the pointer type a libwayland call names (design D19).
/// `raw-window-handle` hands out `c_void` pointers, and the display and proxy
/// types `wayland-sys` names are not this crate's to spell: the call site is
/// what infers the target. The video route's facts bind over the same display
/// (`crate::window::video_route::support`), so this is shared with it.
pub(super) fn wayland_pointer<T>(handle: *mut c_void) -> *mut T {
    handle.cast()
}

/// The dispatch state the activation's own event queue needs (design D19).
/// Neither object on that queue reports an event — the registry's contents
/// arrive through [`GlobalListContents`], and `xdg_activation_v1` has no
/// events — so both answers do nothing.
struct Bind;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Bind {
    fn event(
        _state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        _event: wl_registry::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _handle: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<XdgActivationV1, ()> for Bind {
    fn event(
        _state: &mut Self,
        _proxy: &XdgActivationV1,
        _event: xdg_activation_v1::Event,
        _data: &(),
        _conn: &Connection,
        _handle: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(test)]
mod tests;
