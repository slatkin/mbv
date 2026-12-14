//! The route's video surface (`add-gui-inline-video` design D9): the
//! `wl_surface` mpv presents the video on, below the window's own surface.
//!
//! The window is transparent over the stage box, so the video shows through it
//! and the stage overlay paints over it. The surface is made on winit's own
//! connection, as [`activate`](crate::window::activate) binds on it:
//! `Backend::from_foreign_display` takes the window's `wl_display`, its own
//! event queue holds its own objects, and the window's `wl_surface` is wrapped
//! with `ObjectId::from_ptr` as the parent the subsurface sits on. Everything
//! here is logical, in window-surface coordinates; the buffer's physical pixels
//! are the render thread's (task 14.4).
//!
//! What the surface holds: a `wl_surface` of its own (via `wl_compositor`), a
//! `wp_viewport` that sizes it to the stage box (via `wp_viewporter`), an empty
//! input region, so the pointer stays the window's (via `wl_region`), and a
//! `wl_subsurface` of it on the window surface (via `wl_subcompositor`), placed
//! below the parent in desync mode. It is unmapped by destroying the
//! subsurface, and mapped again — on a new window surface after a Pin/Unpin
//! re-dock — by making a new one, at the last position.
//!
//! The box's destination is set here, on the main thread, and committed here
//! (design D11). The render thread never sets it: a resize leaves the subsurface
//! in sync mode, so the compositor applies this commit with the window's own
//! next commit, and the buffer the surface has then is scaled to the new box in
//! the frame that moves the hole. The window waits for no frame.
//!
//! The decisions are [`step`], a pure function of the facts the window holds at
//! each redraw, so every outcome is testable without a display.

use std::ffi::c_void;

use wayland_client::backend::ObjectId;
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{
    wl_compositor, wl_region, wl_subcompositor, wl_subsurface, wl_surface,
};
use wayland_client::{Connection, EventQueue, Proxy as _};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};

use super::Extent;
use super::RouteError;
use super::present::{Display, Target};
use crate::window::wayland::{NoEvents, foreign_connection, wayland_pointer};

/// Where the video surface's subsurface sits against the window surface the
/// window holds now (design D9). A Pin/Unpin re-dock makes a new window surface,
/// so the subsurface is on one the window has replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    /// The video surface has no subsurface: nothing shows it.
    Unmapped,
    /// The subsurface sits on the window surface the window holds now.
    Current,
    /// The subsurface sits on a window surface the window has replaced.
    Replaced,
}

/// Which window a video surface is mapped on (design D9): the count of accepted
/// Pin/Unpin re-docks this launch has made.
///
/// The identity is a count and not an address, because an address repeats. A
/// re-dock drops the old window before it makes the new one, so the new
/// `wl_surface` can be given the address the old one had (found on 2026-12-13);
/// a video keyed by that address would stay on the dead parent instead of
/// mapping again on the new window. winit's own `WindowId` is that address on
/// Wayland — its backend builds it with `WindowId::from_raw(surface.id().as_ptr()
/// as usize)` — so it repeats with it and cannot name a window here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Dock(u64);

impl Dock {
    /// The dock of the window that replaces this one, which no later window
    /// repeats.
    #[must_use]
    pub(crate) fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

/// The window the video surface maps into (design D9): what the wayland
/// requests need, and which window it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WindowSurface {
    /// The window's own `wl_surface`, from its raw window handle. Only the
    /// wayland requests take it: it is no identity, because a new window can be
    /// given the address the old one had.
    pub(crate) surface: *mut c_void,
    /// The window's [`Dock`], which no other window of this process repeats.
    pub(crate) dock: Dock,
}

/// The facts the window holds at each redraw (design D9, D11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Facts {
    /// A stage widget is mounted. The stage unmounts often: the Queue column's
    /// subtree is dropped, not hidden (design D11).
    pub(crate) mounted: bool,
    /// The panel is fully shown, so pinwin's slide covers none of the box
    /// (design D9; task 14.6 supplies it).
    pub(crate) panel_shown: bool,
    /// Where the video surface's subsurface sits (design D9).
    pub(crate) placement: Placement,
    /// The stage box's size changed since the last redraw (design D11).
    pub(crate) resized: bool,
}

/// What one redraw does to the video surface (design D9, D11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Make the subsurface on the window surface the window holds now.
    Map,
    /// Destroy the subsurface, which unmaps the video surface.
    Unmap,
    /// Put the subsurface in sync mode, so the resize's commit waits for the
    /// window's own commit (design D11).
    Sync,
    /// Return the subsurface to desync mode.
    Desync,
    /// Leave the subsurface as it is.
    Nothing,
}

/// The step a redraw takes (design D9, D11).
///
/// A video that is not shown is unmapped, and so is one whose panel is only
/// part shown: pinwin crops the panel surface, which does not cut a child
/// surface. A shown video is mapped, and a video on a replaced window surface is
/// mapped again on the new one. Its box's size decides the mode of a video
/// already on the window: a resize enters sync mode, and an unchanged box returns
/// to desync.
#[must_use]
pub(crate) fn step(facts: Facts) -> Step {
    let shown = facts.mounted && facts.panel_shown;
    match (shown, facts.placement) {
        (false, Placement::Unmapped) => Step::Nothing,
        (false, _) => Step::Unmap,
        (true, Placement::Unmapped | Placement::Replaced) => Step::Map,
        (true, Placement::Current) if facts.resized => Step::Sync,
        (true, Placement::Current) => Step::Desync,
    }
}

/// The video surface (design D9), made on the window's own connection and
/// mapped below the window's surface.
pub(crate) struct VideoSurface {
    /// The window's own `wl_display`, which the render thread's EGL display and
    /// mpv's render context are made from (task 14.4).
    display: *mut c_void,
    /// The window's connection, wrapped. It owns nothing, and winit keeps it.
    conn: Connection,
    /// The event queue this surface's objects report on (design D9).
    queue: EventQueue<NoEvents>,
    /// The video surface itself: what the render thread draws the video on.
    surface: wl_surface::WlSurface,
    /// The viewport that sizes the surface to the stage box.
    viewport: wp_viewport::WpViewport,
    /// The empty input region, so the pointer stays the window's.
    region: wl_region::WlRegion,
    /// The compositor's subcompositor, kept for the subsurface a map makes.
    subcompositor: wl_subcompositor::WlSubcompositor,
    /// The subsurface and the window it sits on, while the video is mapped.
    mapped: Option<Mapping>,
    /// The position the subsurface is placed at, so a new one keeps it (design
    /// D9).
    position: (i32, i32),
}

/// A mapped video surface (design D9, D11): the subsurface that shows it, the
/// window it sits on, and whether it is in sync mode.
struct Mapping {
    /// The subsurface that shows the video surface in the window.
    subsurface: wl_subsurface::WlSubsurface,
    /// The window the subsurface sits on (design D9): its [`Dock`], so a re-dock
    /// is seen as a new window. Never the window's surface address: a new window
    /// can be given the old address, and the video would stay on the dead parent
    /// (recycled-address risk, 2026-12-13).
    dock: Dock,
    /// Whether the subsurface is in sync mode (design D11).
    synced: bool,
}

impl VideoSurface {
    /// Make the video surface on the window's connection, unmapped (design D9).
    /// `display` is the window's own `wl_display`, from its raw display handle.
    /// The render thread makes its EGL window on the surface before anything is
    /// shown (task 14.4), and the redraw's step maps the subsurface on the
    /// window surface the window holds then (task 14.5).
    pub(crate) fn create(display: *mut c_void) -> Result<Self, RouteError> {
        // SAFETY: `display` is the window's own live `wl_display` from its raw
        // display handle, so it outlives this surface.
        let conn = unsafe { foreign_connection(display) };
        let (globals, queue) = registry_queue_init::<NoEvents>(&conn).map_err(|error| {
            RouteError::new(format!("the window's registry could not be read: {error}"))
        })?;
        // Every bind is version 1: the surface, the region, the subsurface and
        // the viewport are all made at the compositor's lowest version (design
        // D9).
        let compositor = globals
            .bind::<wl_compositor::WlCompositor, NoEvents, ()>(&queue.handle(), 1..=1, ())
            .map_err(|error| {
                RouteError::new(format!("no wl_compositor to make the surface: {error}"))
            })?;
        let subcompositor = globals
            .bind::<wl_subcompositor::WlSubcompositor, NoEvents, ()>(&queue.handle(), 1..=1, ())
            .map_err(|error| {
                RouteError::new(format!("no wl_subcompositor for the subsurface: {error}"))
            })?;
        let viewporter = globals
            .bind::<wp_viewporter::WpViewporter, NoEvents, ()>(&queue.handle(), 1..=1, ())
            .map_err(|error| {
                RouteError::new(format!("no wp_viewporter to size the surface: {error}"))
            })?;
        let surface = compositor.create_surface(&queue.handle(), ());
        let viewport = viewporter.get_viewport(&surface, &queue.handle(), ());
        let region = compositor.create_region(&queue.handle(), ());
        surface.set_input_region(Some(&region));
        let video = Self {
            display,
            conn,
            queue,
            surface,
            viewport,
            region,
            subcompositor,
            mapped: None,
            position: (0, 0),
        };
        Ok(video)
    }

    /// The render thread's target (design D9): the surface's own id and the
    /// window's `wl_display` (task 14.4). The destination stays here, on the main
    /// thread (design D11).
    pub(crate) fn target(&self) -> Target {
        Target {
            display: Display::new(self.display),
            surface: self.surface.id(),
        }
    }

    /// Show the video surface in the window (design D9): a new subsurface on
    /// `window`, below it, at the last position, in desync mode. The same call
    /// re-parents after a re-dock, which makes a new window surface.
    pub(crate) fn map(&mut self, window: WindowSurface) -> Result<(), RouteError> {
        let parent = self.parent_proxy(window.surface)?;
        // The old subsurface goes before the new one is made: its parent is the
        // surface the re-dock destroyed. Nothing is sent on that dead parent —
        // the surface keeps the dock, never a parent proxy, and both requests
        // below name the new window.
        self.destroy_subsurface();
        let subsurface =
            self.subcompositor
                .get_subsurface(&self.surface, &parent, &self.queue.handle(), ());
        subsurface.place_below(&parent);
        subsurface.set_position(self.position.0, self.position.1);
        subsurface.set_desync();
        self.mapped = Some(Mapping {
            subsurface,
            dock: window.dock,
            synced: false,
        });
        self.flush();
        Ok(())
    }

    /// Unmap the video surface (design D9): the subsurface goes, and the surface
    /// itself, its viewport and its EGL objects stay for the next map.
    pub(crate) fn unmap(&mut self) {
        self.destroy_subsurface();
        self.flush();
    }

    /// Place the video surface's box in window-surface coordinates (design D9,
    /// D11). A moved box takes effect with the window's own commit.
    pub(crate) fn set_position(&mut self, x: i32, y: i32) {
        self.position = (x, y);
        if let Some(mapped) = self.mapped.as_ref() {
            mapped.subsurface.set_position(x, y);
            self.flush();
        }
    }

    /// Size the video to the stage box (design D11): the viewport's destination
    /// in surface coordinates, then the surface's own commit. The subsurface is
    /// in sync mode on a resize, so the compositor applies that commit with the
    /// window's next one: the buffer the surface holds then is scaled to the new
    /// box in the frame that moves the hole. A freshly mapped surface takes its
    /// destination here too, in desync mode, before the window presents.
    pub(crate) fn set_destination(&mut self, logical: Extent) {
        self.viewport.set_destination(logical.width, logical.height);
        self.surface.commit();
        self.flush();
    }

    /// Put the subsurface in sync mode for a resize, or back in desync mode
    /// (design D11). A subsurface that is not mapped has no mode to change.
    pub(crate) fn set_sync(&mut self, sync: bool) {
        let Some(mapped) = self.mapped.as_mut() else {
            return;
        };
        if mapped.synced == sync {
            return;
        }
        if sync {
            mapped.subsurface.set_sync();
        } else {
            mapped.subsurface.set_desync();
        }
        mapped.synced = sync;
        self.flush();
    }

    /// Whether the compositor shows the video surface in a window (design D9,
    /// D11): the subsurface that maps it is still there, so the picture is under
    /// the stage box.
    pub(crate) fn is_mapped(&self) -> bool {
        self.mapped.is_some()
    }

    /// Where the subsurface sits against the window the redraw presents (design
    /// D9): whether the dock it was mapped on is this window's, which holds
    /// however the two windows' surface addresses fall.
    pub(crate) fn placement(&self, window: WindowSurface) -> Placement {
        match self.mapped.as_ref() {
            None => Placement::Unmapped,
            Some(mapped) if mapped.dock == window.dock => Placement::Current,
            Some(_) => Placement::Replaced,
        }
    }

    /// Dispatch the events the compositor sent this surface without waiting for
    /// any (design D9). The queue is the main thread's — the render thread never
    /// touches it — and its [`NoEvents`] state answers every event with nothing,
    /// so this is what keeps an unmapped surface's callbacks from piling up.
    pub(crate) fn drain(&mut self) {
        if let Err(error) = self.queue.dispatch_pending(&mut NoEvents) {
            tracing::debug!(
                target: "gui_video",
                error = %error,
                "the video surface's events were not dispatched"
            );
        }
    }

    /// Destroy the subsurface, which unmaps the video surface (design D9).
    fn destroy_subsurface(&mut self) {
        if let Some(mapped) = self.mapped.take() {
            mapped.subsurface.destroy();
        }
    }

    /// The window's own `wl_surface` as a proxy on this connection (design D9).
    /// The proxy wraps the object the window already has: it is dropped without
    /// a `destroy` request, so the window keeps its surface.
    fn parent_proxy(&self, window: *mut c_void) -> Result<wl_surface::WlSurface, RouteError> {
        // SAFETY: `window` is the window's own live `wl_surface` from its raw
        // window handle, and it outlives this call.
        let id = unsafe {
            ObjectId::from_ptr(wl_surface::WlSurface::interface(), wayland_pointer(window))
        }
        .map_err(|_error| RouteError::new("the window's surface is not a wl_surface"))?;
        wl_surface::WlSurface::from_id(&self.conn, id)
            .map_err(|_error| RouteError::new("the window's surface is not this connection's"))
    }

    /// Send the requests the window does not commit itself (design D9). A
    /// connection that has gone is no fault of the surface's: the compositor's
    /// answer arrives on the window's own dispatch.
    fn flush(&self) {
        if let Err(error) = self.conn.flush() {
            tracing::debug!(
                target: "gui_video",
                error = %error,
                "the video surface could not flush its requests"
            );
        }
    }
}

impl Drop for VideoSurface {
    fn drop(&mut self) {
        // The subsurface goes first: a subsurface on a destroyed parent surface
        // is an unmapped one the compositor still holds.
        self.destroy_subsurface();
        self.viewport.destroy();
        self.region.destroy();
        self.surface.destroy();
        self.flush();
    }
}

#[cfg(test)]
mod tests;
