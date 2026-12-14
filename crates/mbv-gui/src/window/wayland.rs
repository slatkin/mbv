//! The window's own Wayland connection, shared by the window's probes and the
//! video surface (`add-gui-inline-video` design D8, D9, D19): the window's
//! `wl_display` wrapped by `Backend::from_foreign_display`, which owns nothing
//! and which winit keeps, and the dispatch state every event queue on it uses.

use std::ffi::c_void;

use wayland_client::backend::Backend;
use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::{
    wl_compositor, wl_region, wl_registry, wl_subcompositor, wl_subsurface, wl_surface,
};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

/// The raw handle as the pointer type a libwayland call names (design D19).
/// `raw-window-handle` hands out `c_void` pointers, and the display and proxy
/// types `wayland-sys` names are not this crate's to spell: the call site is
/// what infers the target.
pub(super) fn wayland_pointer<T>(handle: *mut c_void) -> *mut T {
    handle.cast()
}

/// The connection on the window's own `wl_display` (design D8, D9, D19). The
/// connection owns nothing: winit keeps the display, and the caller's queues
/// hold their objects until the caller drops them.
///
/// # Safety
///
/// `display` must be the window's own `wl_display`, from its live raw display
/// handle, and it must outlive the connection and every queue made on it.
pub(super) unsafe fn foreign_connection(display: *mut c_void) -> Connection {
    // SAFETY: the caller upholds this function's contract on `display`.
    let backend = unsafe { Backend::from_foreign_display(wayland_pointer(display)) };
    Connection::from_backend(backend)
}

/// The dispatch state of an event queue on the window's connection (design D8,
/// D9, D19). No object the window binds reports an event the window reads: the
/// registry's contents arrive through [`GlobalListContents`], and the rest
/// answer with nothing.
pub(super) struct NoEvents;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for NoEvents {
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

delegate_noop!(NoEvents: ignore wl_compositor::WlCompositor);
delegate_noop!(NoEvents: ignore wl_subcompositor::WlSubcompositor);
delegate_noop!(NoEvents: ignore wl_surface::WlSurface);
delegate_noop!(NoEvents: ignore wl_region::WlRegion);
delegate_noop!(NoEvents: ignore wl_subsurface::WlSubsurface);
delegate_noop!(NoEvents: ignore wp_viewporter::WpViewporter);
delegate_noop!(NoEvents: ignore wp_viewport::WpViewport);
delegate_noop!(NoEvents: ignore XdgActivationV1);
