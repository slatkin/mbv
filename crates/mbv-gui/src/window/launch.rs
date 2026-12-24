//! The launch copy (D5 of `replace-tauri-with-blitz`): the body of
//! `launch_cfg_with_props` from `dioxus-native` 0.8.0-alpha.4, with this
//! crate's window attributes, the `BlitzShellProxy` as a root context, the
//! window event handler wrapped for `WindowEvent::Viewport` (D9), the net-load
//! frames (D12), and — `This crate:` — the pointer target the window reads from
//! Blitz's hover node after each event (`gui-pointer-target-interaction`
//! design D1). The pinned crate source is the authority
//! for the copy; the spike's launch copy at commit
//! `2a0510d2a` is a reference.
//!
//! [`MbvApplication`] is the copy of `dioxus_application::DioxusNativeApplication`
//! from the same crate, owned here instead of borrowed: the window half has to
//! reach the `DioxusDocument` it drives, because a resize's size must be written
//! into the tree and rendered *before* the frame that resolves at the new size
//! (D9). `DioxusNativeApplication` keeps its `BlitzApplication` private, and a
//! `DioxusDocument` moved into a view cannot be reached from outside. The
//! differences from the pinned source are marked `This crate:` at each site.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use crate::core_thread::CoreInput;
use crate::gui_core::GuiPinCommand;
use crate::window::app::ROOT_ELEMENT_ID;
use crate::window::channel::{CoreLink, EventSlot, WindowEvent, WindowEventSender};
use crate::window::clock::Clock;
use crate::window::layout::{ViewportSize, apply_viewport_size, viewport_layout_size};
use crate::window::net::{MbvNetProvider, NetLoads};
use crate::window::pin::host::PinAvailability;
use crate::window::pin::request::apply_pin_request;
use crate::window::pin::start::PinStart;
use crate::window::pin::visibility::{PanelVisibility, apply_frame_gate};
use crate::window::pointer_target::{PointerTargetStore, hover_chain, pointer_target};
use crate::window::tooltip::{DismissKind, TooltipStore};
use crate::window::video_route::{Dock, VideoRoute, VideoStage};
use crate::{startup_mark, startup_marks};
use attributes::{redock_attributes, startup_attributes};
use blitz_dom::{BaseDocument, Document as _, StyleThreading};
use blitz_shell::{
    BlitzApplication, BlitzShellEvent, BlitzShellProxy, EventLoop, View, WindowConfig,
    create_default_event_loop,
};
use blitz_traits::net::NetProvider;
use dioxus_native::prelude::*;
use dioxus_native::winit::application::ApplicationHandler;
use dioxus_native::winit::dpi::LogicalSize;
use dioxus_native::winit::event::{StartCause, WindowEvent as WinitWindowEvent};
use dioxus_native::winit::event_loop::ActiveEventLoop;
use dioxus_native::winit::window::WindowId;
use dioxus_native::{
    CompositeAlphaMode, DioxusDocument, DioxusNativeEvent, DioxusNativeWindowRenderer,
    DocumentConfig, RendererOptions,
};
use document::{placeholder_document, restore_root_focus};
use mbv_client_core::WindowVideoCoreRequest;
use redock_guard::{RedockGuard, focus_lost};
use renderer::{NO_VIDEO_ROUTE_REASON, device_handle, provide_window_contexts};
use shell_events::{PointerHold, Showing};

pub use embedder::{RedockEvent, ShellCommand};
#[doc(inline)]
pub use window_video::{StartVideoRoute, StopVideoRouteEvent};

mod attributes;
mod document;
mod embedder;
mod redock_guard;
mod renderer;
mod shell_events;
mod video_geometry;
mod window_video;

/// The first window before its attributes are decided (`gui-pin-window` design
/// D10): the document and renderer, and the startup pin context the attributes
/// read. `can_create_surfaces` decides the attributes and opens the window.
struct PendingWindow {
    doc: Box<dyn blitz_dom::Document>,
    renderer: DioxusNativeWindowRenderer,
    start: PinStart,
}

/// The root's signal handles the launch hands the window (`This crate:`): each
/// one carries a signal the root provided while its tree built, and the window
/// writes it from outside that tree. They travel as one value so the
/// application's constructor names the window's own facts, not every handle.
struct RootHandles {
    /// The root's layout-size signal, written at every resize before the frame
    /// that resolves at it (D9).
    viewport_size: ViewportSize,
    /// The net answers the document has fetched since the last presented frame
    /// (D7, D12).
    loads: NetLoads,
    /// The root's pointer-target signal (`gui-pointer-target-interaction` D1).
    pointer_target: PointerTargetStore,
    /// The root's tooltip signal and clock (`gui-tooltips` design D3).
    tooltip: TooltipStore,
}

/// The dioxus-native application, owned by this crate (D5): the copy of
/// `DioxusNativeApplication` (`dioxus-native` 0.8.0-alpha.4
/// `src/dioxus_application.rs`), so the window's views are reachable and a
/// resize can be rendered into the tree before the frame that resolves at it.
///
/// Every field and method below is the pinned source's unless the comment says
/// `This crate:`. Those are: the `event_handlers` field (its type,
/// `event_handlers::WindowEventHandlers`, is `pub(crate)` in the pinned crate,
/// and this window registers no winit event handler — nothing here calls
/// `use_window_event` or `use_back_button`), `add_window` (this window opens
/// exactly one, which `new` carries as the pending window), and the hooks the
/// window half adds (D9 size application, D10 frames, and the pointer target of
/// `gui-pointer-target-interaction` D1).
/// The window events the window half consumes report after the shell has
/// handled them (D9, D10).
struct MbvApplication {
    /// The source's `pending_window`, here the first window held until
    /// `can_create_surfaces` decides its attributes (design D10).
    pending_window: Option<PendingWindow>,
    /// The source's `inner`: the Blitz window set, its proxy, and its event
    /// queue. `This crate:` the source keeps it private, and the viewport
    /// handling below reads `inner.windows` directly.
    inner: BlitzApplication<DioxusNativeWindowRenderer>,
    /// The document's id, so a net answer requests the frame it needs (D12).
    doc_id: usize,
    events: WindowEventSender,
    /// `This crate:` the root's layout-size signal, written at every resize
    /// before the frame that resolves at it (D9).
    viewport_size: ViewportSize,
    /// The net answers the document has fetched since the last presented frame
    /// (D7, D12): Blitz applies a font or an image inside a resolve and lays out
    /// again in the same pass, so both change measured rects with no tree change
    /// to read before the resolve. The provider sets this, the frame takes it,
    /// and the loop presents the frame it needs.
    loads: NetLoads,
    /// Whether that frame was already asked for. One ask per pending answer
    /// keeps the idle loop from redrawing again and again until the frame takes
    /// it.
    load_framed: bool,
    /// `This crate:` the root's pointer-target signal
    /// (`gui-pointer-target-interaction` D1), written after each window event
    /// from the node Blitz resolved as hovered, and only when it changed.
    pointer_target: PointerTargetStore,
    /// `This crate:` the window's hover tooltips (`gui-tooltips` design D2): the
    /// store the root hands its tooltip signal and clock to, fed with the
    /// tooltip the pointer rests on after each window event.
    tooltip: TooltipStore,
    /// `This crate:` the primary pointer button's hold (`gui-tooltips` design
    /// D2). A held button is a drag under way, and a drag that captures no
    /// pointer — a scrollbar thumb, a text selection — must not arm a tooltip,
    /// so the hover is read again only once the button is released, and a lost
    /// release drops the hold. A tooltip that is already visible still reads its
    /// hover through the hold, so the item leaving the pointer hides it.
    tooltip_hold: PointerHold,
    /// The window the application currently holds (design D5): the one the
    /// last re-dock inserted, or the first window. The re-dock replaces it, and
    /// `ShellCommand::CloseCurrent` closes it.
    current_window: Option<WindowId>,
    /// `This crate:` the identity of the window `current_window` names
    /// (`add-gui-inline-video` design D9), which every accepted re-dock replaces
    /// with the next one. The video route marks its subsurface with it, because
    /// the new window's `wl_surface` can be given the address the old one had
    /// (recycled-address risk, 2026-12-13).
    dock: Dock,
    /// The re-dock guard (`gui-pin-window` design D5): armed by a re-dock, cleared
    /// by the new window's first presented frame.
    redock_guard: RedockGuard,
    /// The panel host the re-dock drives (`gui-pin-window` design D2).
    /// `Unavailable` makes a press a logged drop.
    pin: Rc<PinAvailability>,
    /// The core link a refused host answer is sent through (design D10).
    core: CoreLink,
    /// The logical size the window had at its last pin. The next unpin restores
    /// it (design D5, step 4).
    restore_size: Option<LogicalSize<f64>>,
    /// Whether the current window is pinned: set when it opens (a born-pinned
    /// window) and at each accepted re-dock. A pin press while pinned is
    /// redundant, so a pinned window's own width never becomes `restore_size`.
    window_pinned: bool,
    /// `This crate:` the panel's visibility after the accepted toggles (design
    /// D12).
    panel_visibility: PanelVisibility,
    /// `This crate:` whether the launch's first presented frame is logged. One
    /// `gui.startup.first_frame` mark per launch, so a re-dock and every later
    /// frame log nothing (`crate::startup`).
    first_frame_logged: bool,
    /// The offer this launch's window made the Owner: whether it can host the
    /// video route (`add-gui-inline-video` design D8, D10), or `None` before it
    /// made one. One offer per launch, made at the first frame the window
    /// presents.
    video_route_offer: Option<bool>,
}

impl MbvApplication {
    /// `This crate:` the source's `new`, over the event slot and the root's
    /// signal handles (`root`) the window half adds.
    fn new(
        proxy: BlitzShellProxy,
        event_queue: Receiver<BlitzShellEvent>,
        pending: PendingWindow,
        doc_id: usize,
        events: WindowEventSender,
        root: RootHandles,
        pin: Rc<PinAvailability>,
        core: CoreLink,
    ) -> Self {
        Self {
            pending_window: Some(pending),
            inner: BlitzApplication::new(proxy, event_queue),
            doc_id,
            events,
            viewport_size: root.viewport_size,
            loads: root.loads,
            load_framed: false,
            pointer_target: root.pointer_target,
            tooltip: root.tooltip,
            tooltip_hold: PointerHold::default(),
            current_window: None,
            dock: Dock::default(),
            redock_guard: RedockGuard::default(),
            pin,
            core,
            restore_size: None,
            window_pinned: false,
            panel_visibility: PanelVisibility::default(),
            first_frame_logged: false,
            video_route_offer: None,
        }
    }

    /// Present the frame a net answer needs (D12): the answer arrives outside
    /// any frame, and the frame that takes it resolves the layout it changed.
    /// One frame per answer; the frame takes the flag.
    fn present_load_frame(&mut self) {
        if !self.loads.pending() {
            self.load_framed = false;
            return;
        }
        if self.load_framed {
            return;
        }
        self.load_framed = true;
        self.inner.proxy.send_event(BlitzShellEvent::RequestRedraw {
            doc_id: self.doc_id,
        });
    }

    /// The re-dock (`gui-pin-window` design D5): the panel host runs first, and
    /// the window moves only when it accepts. A refusal goes to the core and
    /// leaves the window and the pin state as they were. An accepted request
    /// moves the current window's doc and renderer into a new toplevel, with the
    /// pinned or the normal attributes. The `VirtualDom` and its signals live in
    /// the doc, so they survive. The pin state changes later, when the drain
    /// receives [`WindowEvent::PinCommitted`].
    fn redock(&mut self, event_loop: &dyn ActiveEventLoop, redock: &RedockEvent) {
        let Some(old_id) = self.current_window else {
            return;
        };
        if !self.inner.windows.contains_key(&old_id) {
            return;
        }
        // A Pin press that arrives while the window is already pinned has nothing
        // to re-dock. Its width is the pinned width, so recording it as the normal
        // size would make the next unpin restore a narrow window.
        let pinned = redock.pinned();
        if pinned && self.window_pinned {
            return;
        }
        let answer = match &*self.pin {
            PinAvailability::Available(host) => {
                if pinned {
                    self.panel_visibility.show_before_pin(&**host);
                    let _ = self.events.unbounded_send(WindowEvent::PanelVisibility {
                        hidden: self.panel_visibility.hidden(),
                    });
                }
                apply_pin_request(&**host, redock)
            }
            PinAvailability::Unavailable => {
                tracing::debug!(target: "gui_pin", "no panel host; the press drops");
                return;
            }
        };
        if let Err(refusal) = answer {
            self.core.pin(refusal);
            return;
        }
        let Some(mut old) = self.inner.windows.remove(&old_id) else {
            return;
        };
        self.redock_guard.arm();
        // A pin remembers the logical size the old window has now, and an unpin
        // restores it. An unpin with no remembered size (a window born pinned)
        // passes `None`, so the normal window does not reopen at the narrow
        // pinned size.
        let restore_size = if pinned {
            let scale = old.window.scale_factor();
            let surface = old.window.surface_size();
            self.restore_size = Some(LogicalSize::new(
                f64::from(surface.width) / scale,
                f64::from(surface.height) / scale,
            ));
            None
        } else {
            self.restore_size.take()
        };
        // `View::suspend`, not only the renderer suspend `View::drop` does: it
        // also tells the document's custom widgets that their surfaces are
        // gone, so no widget's surface state outlives the window that made it.
        old.suspend();
        let doc = std::mem::replace(&mut old.doc, Box::new(placeholder_document()) as _);
        let renderer = old.renderer.clone();
        // Dropping the old view suspends the renderer (blitz-shell `View::drop`),
        // so the clone above is the one the new view resumes.
        drop(old);
        let attributes = redock_attributes(pinned, restore_size);
        let config = WindowConfig::with_attributes(doc, renderer, attributes);
        let mut view = View::init(config, event_loop, &self.inner.proxy);
        view.resume();
        let window_id = view.window_id();
        let winit_window = Arc::clone(&view.window);
        let renderer = view.renderer.clone();
        let doc = view.downcast_doc_mut::<DioxusDocument>();
        // Re-provide the window-bound contexts. The new window replaces the
        // old ones, which drops the last `Arc` of the old toplevel here. No
        // `initial_build`: the tree is already built.
        provide_window_contexts(doc, renderer, winit_window);
        // The new window has no hover yet (`gui-tooltips` design D2), so the
        // tooltip the old window showed does not re-arm from the stale one. The
        // press that re-docked is over for the new window, which sees no release
        // of it: a hold carried over would stop every later hover read.
        doc.inner_mut().clear_hover();
        self.tooltip.dismiss(&doc.vdom, DismissKind::Clear, None);
        self.tooltip_hold = PointerHold::Released;
        view.request_redraw();
        self.inner.windows.insert(window_id, view);
        self.current_window = Some(window_id);
        // The window that replaced the old one (`add-gui-inline-video` design
        // D9): the video surface sees a new dock, not the address the old window
        // had and this one may have been given again.
        self.dock = self.dock.next();
        self.window_pinned = pinned;
        apply_frame_gate(
            self.panel_visibility,
            pinned,
            self.inner.windows.get_mut(&window_id),
        );
        let _ = self
            .events
            .unbounded_send(WindowEvent::PinCommitted { pinned });
    }

    /// The shell resumes the window here, and the call blocks: the surface, the
    /// GPU adapter and device, and the renderer's pipelines.
    fn resume_shell_windows(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.inner.can_create_surfaces(event_loop);
        if !self.first_frame_logged {
            startup_mark!("gui.startup.renderer", "the GPU renderer is started");
        }
    }

    fn mark_first_redraw(&self) {
        if !self.first_frame_logged {
            startup_mark!("gui.startup.redraw", "the first redraw request arrived");
        }
    }

    fn mark_first_frame(&mut self) {
        if !self.first_frame_logged {
            self.first_frame_logged = true;
            startup_mark!("gui.startup.first_frame", "the first frame is presented");
            startup_marks::presented();
        }
    }

    /// The shell's own events. It paints the window once when the renderer is
    /// ready, before any redraw request, so that paint has its own mark.
    fn handle_shell_event(&mut self, event_loop: &dyn ActiveEventLoop, event: BlitzShellEvent) {
        let resumed = matches!(event, BlitzShellEvent::ResumeReady { .. });
        self.inner.handle_blitz_shell_event(event_loop, event);
        if resumed && !self.first_frame_logged {
            startup_mark!("gui.startup.first_paint", "the first paint is submitted");
        }
    }

    /// Answer a `ShellCommand` (design D5): `CloseCurrent` closes the current
    /// window through the shell's own `CloseWindow`, which exits the loop when
    /// no window remains.
    fn handle_shell_command(&mut self, event_loop: &dyn ActiveEventLoop, command: ShellCommand) {
        match command {
            ShellCommand::CloseCurrent => {
                if let Some(window_id) = self.current_window {
                    self.withdraw_video_route();
                    self.inner.handle_blitz_shell_event(
                        event_loop,
                        BlitzShellEvent::CloseWindow { window_id },
                    );
                }
            }
            ShellCommand::PanelToggled => {
                self.panel_visibility.toggle();
                let _ = self.events.unbounded_send(WindowEvent::PanelVisibility {
                    hidden: self.panel_visibility.hidden(),
                });
                let view = self
                    .current_window
                    .and_then(|id| self.inner.windows.get_mut(&id));
                apply_frame_gate(self.panel_visibility, true, view);
            }
        }
    }

    /// The source's `handle_dioxus_native_event`, with one arm: `This crate:`
    /// the source's devtools arm is `#[cfg(feature = "hot-reload")]`, and this
    /// crate enables neither that feature nor devtools, so only the head
    /// element route remains.
    fn handle_dioxus_native_event(
        &mut self,
        _event_loop: &dyn ActiveEventLoop,
        event: &DioxusNativeEvent,
    ) {
        match event {
            DioxusNativeEvent::CreateHeadElement {
                name,
                attributes,
                contents,
                window,
            } => {
                if let Some(window) = self.inner.windows.get_mut(window) {
                    let doc = window.downcast_doc_mut::<DioxusDocument>();
                    doc.create_head_element(name, attributes, contents);
                    window.poll();
                }
            }
        }
    }
}

impl ApplicationHandler for MbvApplication {
    /// The source's `macos_handler`: the shell's own.
    #[cfg(target_os = "macos")]
    fn macos_handler(&mut self) -> Option<&mut dyn ApplicationHandlerExtMacOS> {
        self.inner.macos_handler()
    }

    fn resumed(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.inner.resumed(event_loop);
    }

    fn suspended(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.inner.suspended(event_loop);
    }

    fn destroy_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.inner.destroy_surfaces(event_loop);
    }

    fn new_events(&mut self, event_loop: &dyn ActiveEventLoop, cause: StartCause) {
        self.inner.new_events(event_loop, cause);
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.inner.about_to_wait(event_loop);
        // `This crate:` the loop is idle, so a net answer that landed since the
        // last frame needs one more presented frame (D12).
        self.present_load_frame();
    }

    /// The source's `can_create_surfaces`, over this crate's root contexts.
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if let Some(pending) = self.pending_window.take() {
            // The attributes are decided before `View::init` and `initial_build`,
            // so a startup pin opens the panel before the first build (D10).
            let attributes = startup_attributes(&pending.start, &self.pin);
            // The startup pinned fact (row 12.5 of `add-gui-pin-window`): the accepted
            // pin state, sent once before the window exists. The core keeps the seed
            // unreported until it arrives; a refused or unsaved pin sends `false`.
            self.core
                .pin(GuiPinCommand::Pinned(pending.start.accepted()));
            self.window_pinned = pending.start.accepted();
            let config = WindowConfig::with_attributes(pending.doc, pending.renderer, attributes);
            startup_mark!("gui.startup.window", "the first window opens");
            let mut window = View::init(config, event_loop, &self.inner.proxy);
            startup_mark!("gui.startup.window_created", "the window is created");
            let winit_window = Arc::clone(&window.window);
            let renderer = window.renderer.clone();
            let window_id = window.window_id();
            // The route's availability (design D8, D10) is offered later, by
            // `offer_video_route_when_ready`: the first frame the window
            // presents is where the offer is made, once.
            let doc = window.downcast_doc_mut::<DioxusDocument>();

            // `This crate:` the source provides the `dioxus_document::Document`
            // context and its winit event handlers here. Both types are
            // `pub(crate)` in the pinned crate (`contexts::DioxusNativeDocument::new`
            // and `event_handlers::WindowEventHandlers`), so this copy cannot
            // build them; the window consumes neither (it asks no document for a
            // head element and registers no winit event handler). The source's
            // history context is absent too: nothing in this window routes, and
            // `dioxus-history` is not a dependency here. The source's `tracing`
            // debug line above this block is omitted with them.

            provide_window_contexts(doc, renderer, winit_window);

            // Queue rebuild
            doc.initial_build();
            // The first build is styled and laid out: this mark is what a large
            // restored view or an unoptimized profile stretches.
            startup_mark!(
                "gui.startup.initial_build",
                "the first build is styled and laid out"
            );

            // And then request redraw
            window.request_redraw();

            self.current_window = Some(window_id);
            self.inner.windows.insert(window_id, window);
        }

        self.resume_shell_windows(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        event: WinitWindowEvent,
    ) {
        // D5: send after the shell has handled the event, so the window's
        // layout reads the size it now has (D9).
        let viewport = matches!(
            &event,
            WinitWindowEvent::SurfaceResized(_) | WinitWindowEvent::ScaleFactorChanged { .. }
        );
        let redraw = matches!(event, WinitWindowEvent::RedrawRequested);
        let focused_out = matches!(event, WinitWindowEvent::Focused(false));
        // `This crate:` the hover tooltip's dismissal (`gui-tooltips` design
        // D2), read before the shell takes the event.
        let tooltip_kind = shell_events::tooltip_kind(&event);
        // The frame takes the pending net answer before the shell resolves
        // (D12): that resolve applies the answer and lays out again, and the
        // take lets the next answer request its own frame.
        if redraw {
            let _ = self.loads.take();
        }
        // The user closes the window: the route is withdrawn before the shell
        // drops the window and the loop ends (`add-gui-inline-video` design D8).
        if matches!(event, WinitWindowEvent::CloseRequested) {
            self.withdraw_video_route();
        }
        // `This crate:` the video stage's geometry step runs before the shell's
        // own redraw of the current window (`add-gui-inline-video` design D11):
        // it resolves the layout the redraw paints, reads the stage box, and
        // moves, sizes, or hides the video surface, so the box and the video
        // change in the frame the redraw presents.
        if redraw && self.current_window == Some(window_id) {
            self.mark_first_redraw();
            self.follow_video_stage(window_id);
        }
        // The source's `event_handlers.apply_event` would run here; this copy
        // holds no handlers (see the struct's note).
        self.inner.window_event(event_loop, window_id, event);
        // The current window's first presented frame ends the re-dock guard
        // (D5): the shell's handler above has painted it. The launch's first
        // frame is also the last startup mark: the pixels are on the
        // compositor, so a launch that took seconds is now fully accounted for.
        if redraw && self.current_window == Some(window_id) {
            self.redock_guard.clear();
            self.offer_video_route_when_ready();
            self.mark_first_frame();
        }
        if focused_out {
            let _ = self.events.unbounded_send(focus_lost(self.redock_guard));
        }
        // `This crate:` D8. A click Blitz clears the DOM focus of, and the
        // removal of a focused node, would otherwise leave the window with no
        // keyboard at all (see [`restore_root_focus`]).
        if let Some(view) = self.inner.windows.get_mut(&window_id) {
            restore_root_focus(&mut view.doc.inner_mut());
        }
        // `This crate:` `gui-pointer-target-interaction` D1. Blitz resolved the
        // hovered node inside the shell's handler (a frame resolves and
        // refreshes it, a scroll too), so the pointer target is read after it
        // and written into the root's signal while the window still paints the
        // node it names.
        self.apply_pointer_target(window_id);
        // `This crate:` `gui-tooltips` design D2. The step says what the event
        // asks of the tooltip: a tooltip that is painted stays until the pointer
        // leaves its item, so its own dismissal only cancels a reveal that has
        // not shown yet (the machine holds that rule) and the event still reads
        // the hover for it, so a label that changes under a still pointer — a
        // press on Play — updates in place. A tooltip that is not painted reads
        // its hover only from an event that dismisses nothing, and not while the
        // primary button is held: a held button is a drag under way, and the
        // surfaces that drag without capturing the pointer — a scrollbar thumb,
        // a text selection — must not arm a tooltip mid-drag. The reveal comes
        // back with the release.
        let showing = if self.tooltip.showing() {
            Showing::Shown
        } else {
            Showing::Hidden
        };
        let tooltip = shell_events::tooltip_step(tooltip_kind, self.tooltip_hold, showing);
        self.tooltip_hold = tooltip.hold;
        match tooltip.dismiss {
            Some(kind) => self.dismiss_tooltip(window_id, kind),
            None if tooltip.read_hover => self.apply_tooltip_hover(window_id),
            None => {}
        }
        if viewport {
            self.apply_viewport(window_id);
        }
    }

    /// The source's `proxy_wake_up`, over the shell's own events (`This crate:`
    /// the embedder route is the source's).
    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        while let Ok(event) = self.inner.event_queue.try_recv() {
            match event {
                BlitzShellEvent::Embedder(event) => {
                    if let Some(event) = event.downcast_ref::<DioxusNativeEvent>() {
                        self.handle_dioxus_native_event(event_loop, event);
                    } else if let Some(redock) = event.downcast_ref::<RedockEvent>() {
                        tracing::debug!(
                            target: "gui_pin",
                            pinned = redock.pinned(),
                            "the window re-docks"
                        );
                        self.redock(event_loop, redock);
                    } else if let Some(command) = event.downcast_ref::<ShellCommand>() {
                        self.handle_shell_command(event_loop, *command);
                    } else if let Some(start) = event.downcast_ref::<StartVideoRoute>() {
                        self.start_video_route(&start.0);
                    } else if event.downcast_ref::<StopVideoRouteEvent>().is_some() {
                        self.stop_video_route_on_daemon_lost();
                    }
                }
                event => self.handle_shell_event(event_loop, event),
            }
        }
    }
}

/// Create the window's event loop (D4 step 6). The window creates it before the
/// core thread spawns: winit removes `WAYLAND_SOCKET`, and the proxy thread
/// answers the roundtrip.
#[must_use]
pub fn create_event_loop() -> EventLoop {
    create_default_event_loop()
}

/// Open the window on `event_loop` and run it until the window closes (D5).
/// `app` is the root component, `event_loop` comes from [`create_event_loop`],
/// `core` is the core thread's channel (D4), and
/// `events` with `event_receiver` are the window channel's two ends: every
/// producer pushes through the sender, and the root drains the receiver.
/// `pin` is the panel host the root context carries (`gui-pin-window` design
/// D2); `PinAvailability::Unavailable` hides the Pin control. `start` is the
/// startup pin context (design D10): the root context carries it, and the first
/// window's attributes read it.
///
/// # Panics
///
/// Panics when the window event loop fails to run (surface creation failed,
/// for example a host with no GPU, gap G14).
pub fn launch(
    app: fn() -> Element,
    event_loop: EventLoop,
    core: Sender<CoreInput>,
    events: WindowEventSender,
    event_receiver: UnboundedReceiver<WindowEvent>,
    clock: Arc<dyn Clock>,
    pin: PinAvailability,
    start: PinStart,
) {
    let winit_proxy = event_loop.create_proxy();
    let (proxy, event_queue) = BlitzShellProxy::new(winit_proxy);

    // Build the virtual DOM first; the window-bound contexts attach as root
    // contexts, as the original copy does. The net provider is this crate's
    // (D7), and the root's context copy lets the document's fetch paths find
    // it, as the original copy's provider context does.
    let vdom = VirtualDom::new(app);
    // The core link is shared by the root context and the shell's redock, which
    // answers a refused host request through it (`gui-pin-window` design D10).
    let link = CoreLink::new(core.clone());
    // The net answers the document fetches (D7, D12): the provider sets the
    // flag and this loop presents the frame whose report resolves and measures
    // them.
    let loads = NetLoads::new();
    let provider = MbvNetProvider::new(core, events.clone(), loads.clone());
    // The reader opens the book it paints through the same host this provider
    // answers `mbv-book://` requests from (design D6 of
    // `add-opds-ebook-reader`): the window's reader wiring reads it from this
    // context, so the session the reader paints is the one the net answers.
    vdom.provide_root_context(provider.book().clone());
    let net_provider: Arc<dyn NetProvider> = Arc::new(provider);
    vdom.provide_root_context(link.clone());
    vdom.provide_root_context(Arc::clone(&net_provider));
    vdom.provide_root_context(clock);
    vdom.provide_root_context(EventSlot::new(event_receiver));
    // The root hands its layout-size signal back through this handle; a resize
    // writes the new size into it before the frame that resolves at it (D9).
    let viewport_size = ViewportSize::new();
    vdom.provide_root_context(viewport_size.clone());
    // The root hands its pointer-target signal back through this handle; the
    // window writes the hovered node's target into it after each event
    // (`gui-pointer-target-interaction` D1).
    let pointer_target_store = PointerTargetStore::new();
    vdom.provide_root_context(pointer_target_store.clone());
    // The root hands its tooltip signal and clock to this store while its tree
    // builds, and the window feeds it the tooltip the pointer rests on after
    // each event (`gui-tooltips` design D2, D3).
    let tooltip_store = TooltipStore::new();
    vdom.provide_root_context(tooltip_store.clone());
    // The stage's video fact (`add-gui-inline-video` design D11) is handed back
    // the same way: the root provides its signal, and the window writes it when
    // the route's worker reports a display size or the run's end.
    let video_stage = VideoStage::default();
    vdom.provide_root_context(video_stage.clone());
    // The route is a root context too: the window reads it from the root scope
    // to host a run, and a component scope is out of that lookup's reach.
    vdom.provide_root_context(VideoRoute::new());
    vdom.provide_root_context(proxy.clone());
    // The host is shared the same way: the root's size effect and Pin control
    // read it, and the shell's redock drives it.
    let pin = Rc::new(pin);
    vdom.provide_root_context(Rc::clone(&pin));
    vdom.provide_root_context(start.clone());

    let doc = DioxusDocument::new(
        vdom,
        DocumentConfig {
            net_provider: Some(net_provider), // D7
            navigation_provider: None,        // D5: no navigation provider
            font_ctx: None,                   // D5
            style_threading: StyleThreading::Parallel,
            ..Default::default()
        },
    );
    let doc_id = doc.id();
    // pinwin's crop (`add-gui-inline-video` design D9): a width tween crops the
    // panel surface, and a crop does not cut the video's subsurface. Nothing
    // else redraws this window while the crop runs, so the listener asks for
    // the redraw whose geometry step unmaps the video, and for the one whose
    // step maps it again at the crop's end. It registers here, where the
    // window's proxy exists to be the wake, and it runs on pinwin's panel
    // thread: it sends that one event and reads nothing of the host, which the
    // step reads itself.
    if let PinAvailability::Available(host) = &*pin {
        let proxy = proxy.clone();
        host.on_crop_change(Box::new(move |cropped| {
            tracing::debug!(
                target: "gui_video",
                cropped,
                "pinwin's crop changed; the window redraws"
            );
            proxy.send_event(BlitzShellEvent::RequestRedraw { doc_id });
        }));
    }
    let renderer = DioxusNativeWindowRenderer::with_options(RendererOptions {
        base_color: None,
        // The video route's subsurface shows through this window
        // (`add-gui-inline-video` design D8, D10), so the surface takes
        // pre-multiplied alpha: `anyrender_vello_gpu` 0.12.1 `resume`
        // (`src/wgpu/window_renderer.rs`) maps `Transparent` to wgpu's
        // `PreMultiplied` off Apple. The window still paints opaque:
        // `blitz_paint::paint_scene` fills the whole window with the canvas
        // background color, and that color is opaque.
        alpha_mode: Some(CompositeAlphaMode::Transparent),
        features: None,
        limits: None,
    });
    let pending = PendingWindow {
        doc: Box::new(doc) as _,
        renderer,
        start,
    };

    let application = MbvApplication::new(
        proxy,
        event_queue,
        pending,
        doc_id,
        events,
        RootHandles {
            viewport_size,
            loads,
            pointer_target: pointer_target_store,
            tooltip: tooltip_store,
        },
        pin,
        link,
    );
    startup_mark!(
        "gui.startup.run_app",
        "the window application is built and the event loop runs"
    );
    event_loop
        .run_app(application)
        .expect("the window event loop runs");
}

#[cfg(test)]
mod tests;
