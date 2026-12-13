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

use dioxus_native::DeviceHandle;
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
    /// A surface on this window offers its adapter pre-multiplied alpha, so the
    /// renderer keeps the mode it asked its own surface for.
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

/// The window's facts (design D8). The alpha fact is the one the renderer
/// itself decides on: the modes a surface on this window offers the renderer's
/// own adapter (see [`pre_multiplied`]).
#[must_use]
pub(crate) fn facts(window: &dyn Window, device: &DeviceHandle) -> Facts {
    Facts {
        globals: wayland_globals(window),
        pre_multiplied: pre_multiplied(window, device),
    }
}

/// Whether a surface on this window offers pre-multiplied alpha (design D10).
///
/// The renderer asks its surface for `PreMultiplied`, and
/// `anyrender_vello_gpu` 0.12.1 `resume` (`src/wgpu/window_renderer.rs`) keeps
/// that mode only while `surface.get_capabilities(adapter).alpha_modes` holds
/// it; otherwise it sorts the list pre-multiplied first and takes the head, so
/// the surface ends up post-multiplied, opaque, or inherited. Its `Transparent`
/// option is `PreMultiplied` off Apple, so this is the window's whole alpha
/// fact.
///
/// The surface here is temporary and is never configured: it holds no
/// swapchain, and it is made on the renderer's own `Instance` and `Adapter`, so
/// it reports the capabilities the renderer's own surface does. The surface
/// backs onto the window's `wl_surface`, which is not configured twice.
fn pre_multiplied(window: &dyn Window, device: &DeviceHandle) -> bool {
    let Ok(surface) = device.instance.create_surface(window) else {
        return false;
    };
    surface
        .get_capabilities(&device.adapter)
        .alpha_modes
        .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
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
