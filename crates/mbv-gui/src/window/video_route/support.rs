//! Whether the window can host the route's subsurface (`add-gui-inline-video`
//! design D8): the window is on Wayland, the compositor offers
//! `wl_subcompositor` and `wp_viewporter`, and the window surface takes
//! pre-multiplied alpha.
//!
//! The two globals are bound on winit's own connection, as
//! [`activate`](crate::window::activate) binds `xdg_activation_v1`: the window's
//! `wl_display` through `Backend::from_foreign_display`, a registry on an event
//! queue of its own, and both bindings dropped when the probe returns. The
//! decision is [`support`], a pure function of the facts, so every outcome is
//! testable without a display.

use std::ffi::c_void;

use dioxus_native::winit::raw_window_handle::{
    HasDisplayHandle as _, RawDisplayHandle, WaylandDisplayHandle,
};
use dioxus_native::winit::window::Window;
use wayland_client::backend::Backend;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_subcompositor};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::wp::viewporter::client::wp_viewporter;

use crate::window::activate::wayland_pointer;

/// The facts design D8 offers the route on, as the window reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Facts {
    /// The globals the window's compositor binds, or `None` when it offers the
    /// route none: the window is not on Wayland, or its registry cannot be
    /// read.
    pub(crate) globals: Option<Globals>,
    /// The window surface's alpha mode is pre-multiplied.
    pub(crate) pre_multiplied: bool,
}

/// The globals of design D8 that the compositor binds, naming the one that
/// fails first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Globals {
    /// Both globals the route needs: the video surface takes the subsurface
    /// role, and its viewport is sized to the stage box.
    Both,
    /// No `wl_subcompositor`, so no surface takes the subsurface role.
    NoSubcompositor,
    /// No `wp_viewporter`, so the video surface cannot be sized to the stage
    /// box in surface coordinates.
    NoViewporter,
}

/// The offer a window's facts support (design D8). `Offered` is the only
/// outcome the route may be asked on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Support {
    /// Every fact holds: the window can host the route.
    Offered,
    /// The window offers no compositor globals of its own.
    NoGlobals,
    /// The compositor offers no `wl_subcompositor`.
    NoSubcompositor,
    /// The compositor offers no `wp_viewporter`.
    NoViewporter,
    /// An opaque window would cover the video surface below it.
    OpaqueSurface,
}

/// The offer a window's facts support (design D8).
#[must_use]
pub(crate) fn support(facts: Facts) -> Support {
    match facts.globals {
        None => Support::NoGlobals,
        Some(Globals::NoSubcompositor) => Support::NoSubcompositor,
        Some(Globals::NoViewporter) => Support::NoViewporter,
        Some(Globals::Both) if !facts.pre_multiplied => Support::OpaqueSurface,
        Some(Globals::Both) => Support::Offered,
    }
}

/// The window's facts (design D8). `pre_multiplied` is the window's own alpha
/// fact: the surface's configured mode is not readable in this stack, so the
/// caller states the one it asked the renderer for.
#[must_use]
pub(crate) fn facts(window: &dyn Window, pre_multiplied: bool) -> Facts {
    Facts {
        globals: wayland_globals(window),
        pre_multiplied,
    }
}

/// The two binds on the window's own connection (design D8), or `None` when the
/// window is not a Wayland one or its registry cannot be read.
fn wayland_globals(window: &dyn Window) -> Option<Globals> {
    let handle = window.display_handle().ok()?;
    let RawDisplayHandle::Wayland(WaylandDisplayHandle { display, .. }) = handle.as_raw() else {
        return None;
    };
    bind_globals(display.as_ptr())
}

/// Each bind's answer over the window's `wl_display` (design D8): a global the
/// compositor does not offer fails its bind, so the two answers are the fact.
fn bind_globals(display: *mut c_void) -> Option<Globals> {
    // SAFETY: `display` is the window's own `wl_display` from its live raw
    // display handle, so it outlives this call; `from_foreign_display` builds a
    // backend on it that owns nothing, and winit keeps the connection.
    let backend = unsafe { Backend::from_foreign_display(wayland_pointer(display)) };
    let conn = Connection::from_backend(backend);
    let (globals, queue) = registry_queue_init::<Bind>(&conn).ok()?;
    // Both protocols are version 1, the compositor's lowest bind and the
    // version the subsurface and the viewport are made at (design D9).
    let subcompositor = globals
        .bind::<wl_subcompositor::WlSubcompositor, Bind, ()>(&queue.handle(), 1..=1, ())
        .is_ok();
    let viewporter = globals
        .bind::<wp_viewporter::WpViewporter, Bind, ()>(&queue.handle(), 1..=1, ())
        .is_ok();
    Some(match (subcompositor, viewporter) {
        (true, true) => Globals::Both,
        (true, false) => Globals::NoViewporter,
        (false, _) => Globals::NoSubcompositor,
    })
}

/// The dispatch state the probe's own event queue needs (design D8). Neither
/// interface reports an event, so every answer does nothing; the registry's
/// contents arrive through [`GlobalListContents`].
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

impl Dispatch<wl_subcompositor::WlSubcompositor, ()> for Bind {
    fn event(
        _state: &mut Self,
        _proxy: &wl_subcompositor::WlSubcompositor,
        _event: wl_subcompositor::Event,
        _data: &(),
        _conn: &Connection,
        _handle: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wp_viewporter::WpViewporter, ()> for Bind {
    fn event(
        _state: &mut Self,
        _proxy: &wp_viewporter::WpViewporter,
        _event: wp_viewporter::Event,
        _data: &(),
        _conn: &Connection,
        _handle: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(test)]
mod tests;
