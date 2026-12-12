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
use crate::startup_mark;
use crate::window::app::ROOT_ELEMENT_ID;
use crate::window::channel::{CoreLink, EventSlot, WindowEvent, WindowEventSender};
use crate::window::clock::Clock;
use crate::window::layout::{ViewportSize, apply_viewport_size, viewport_layout_size};
use crate::window::net::{MbvNetProvider, NetLoads};
use crate::window::pin::host::{PanelOptions, PinAvailability};
use crate::window::pin::request::apply_pin_request;
use crate::window::pin::start::PinStart;
use crate::window::pin::visibility::{PanelVisibility, apply_frame_gate};
use crate::window::pointer_target::{PointerTargetStore, hover_chain, pointer_target};
use crate::window::video_route::{FrameWake, VideoRoute, VideoStage};
use anyrender::RenderContext as _;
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
use dioxus_native::winit::raw_window_handle::HasDisplayHandle as _;
use dioxus_native::winit::window::WindowId;
use dioxus_native::{
    DeviceHandle, DioxusDocument, DioxusNativeEvent, DioxusNativeWindowRenderer, DocumentConfig,
    RendererOptions,
};
use mbv_client_core::WindowVideoCoreRequest;
use redock_guard::{RedockGuard, focus_lost};

mod attributes;
mod redock_guard;

/// The first window before its attributes are decided (`gui-pin-window` design
/// D10): the document and renderer, and the startup pin context the attributes
/// read. `can_create_surfaces` decides the attributes and opens the window.
struct PendingWindow {
    doc: Box<dyn blitz_dom::Document>,
    renderer: DioxusNativeWindowRenderer,
    start: PinStart,
}

/// The embedder event a Pin or Unpin press sends (`gui-pin-window` design D5).
/// The handler runs the panel host's request first and re-creates the window
/// only after the host accepts it. A Pin carries the options the document
/// computed at the press (design D5 step 1).
#[derive(Debug)]
pub enum RedockEvent {
    /// Pin: open the panel with these options.
    Pin(PanelOptions),
    /// Unpin: release the panel.
    Unpin,
}

impl RedockEvent {
    /// The pinned state the press asks for.
    #[must_use]
    pub fn pinned(&self) -> bool {
        matches!(self, Self::Pin(_))
    }
}

/// An embedder command the drain sends the shell (design D5). `CloseCurrent`
/// names no window: `proxy_wake_up` closes the current one, so a quit after a
/// re-dock still ends the event loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellCommand {
    /// Close the window the application currently holds.
    CloseCurrent,
    /// The panel host accepted a toggle (design D12): the frame gate follows it.
    /// Only a pinned window toggles (`toggle_pinned_window`), so the gate is
    /// always pinned.
    PanelToggled,
}

/// The embedder event libmpv's update callback sends (`add-gui-inline-video`
/// design D9): the run's core has a frame the window can draw. The callback runs
/// on mpv's render thread, so it sends this event and nothing else, and
/// [`MbvApplication::render_video_frame`] draws the frame on the main thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFrameEvent;

impl VideoFrameEvent {
    /// The frame wake the route installs on its render context (design D9).
    #[must_use]
    pub fn wake(proxy: &BlitzShellProxy) -> FrameWake {
        let proxy = proxy.clone();
        Arc::new(move || proxy.send_event(BlitzShellEvent::embedder_event(Self)))
    }
}

/// The embedder event the root's drain sends the shell when the Owner asks the
/// window to host a video run's mpv core (`add-gui-inline-video` design D7). The
/// route starts on the main thread, because the window's device and display are
/// its own and the core and the render context are made there (D9).
#[derive(Debug)]
pub struct StartVideoRoute(pub WindowVideoCoreRequest);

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
    /// The window the application currently holds (design D5): the one the
    /// last re-dock inserted, or the first window. The re-dock replaces it, and
    /// `ShellCommand::CloseCurrent` closes it.
    current_window: Option<WindowId>,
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
}

impl MbvApplication {
    /// `This crate:` the source's `new`, over the event slot, viewport size,
    /// net loads, and pointer target the window half adds.
    fn new(
        proxy: BlitzShellProxy,
        event_queue: Receiver<BlitzShellEvent>,
        pending: PendingWindow,
        doc_id: usize,
        events: WindowEventSender,
        viewport_size: ViewportSize,
        loads: NetLoads,
        pointer_target: PointerTargetStore,
        pin: Rc<PinAvailability>,
        core: CoreLink,
    ) -> Self {
        Self {
            pending_window: Some(pending),
            inner: BlitzApplication::new(proxy, event_queue),
            doc_id,
            events,
            viewport_size,
            loads,
            load_framed: false,
            pointer_target,
            current_window: None,
            redock_guard: RedockGuard::default(),
            pin,
            core,
            restore_size: None,
            window_pinned: false,
            panel_visibility: PanelVisibility::default(),
            first_frame_logged: false,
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
        view.request_redraw();
        self.inner.windows.insert(window_id, view);
        self.current_window = Some(window_id);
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
            // The startup pinned fact (row 12.5 of `add-gui-pin-window`): the pin
            // state the host accepted, sent once. A refused or unsaved pin sends
            // `false`, so the core never reports a saved pin the host did not take.
            self.core
                .pin(GuiPinCommand::Pinned(pending.start.accepted()));
            self.window_pinned = pending.start.accepted();
            let config = WindowConfig::with_attributes(pending.doc, pending.renderer, attributes);
            startup_mark!("gui.startup.window", "the first window opens");
            let mut window = View::init(config, event_loop, &self.inner.proxy);
            // The surface, the GPU device, and the renderer's pipelines are up:
            // this mark is what a cold driver cache stretches.
            startup_mark!(
                "gui.startup.renderer",
                "the window surface and renderer are ready"
            );
            let winit_window = Arc::clone(&window.window);
            let renderer = window.renderer.clone();
            let window_id = window.window_id();
            // The route's availability (`add-gui-inline-video` design D8, D10):
            // the renderer is up, and the window hosts a video run's mpv core
            // only on wgpu's GL backend — a user override to another backend
            // keeps the video in mpv's own window.
            self.core
                .video_route_available(renders_on_gl(&window.renderer));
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

        self.inner.can_create_surfaces(event_loop);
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
        // The source's `event_handlers.apply_event` would run here; this copy
        // holds no handlers (see the struct's note).
        self.inner.window_event(event_loop, window_id, event);
        // The current window's first presented frame ends the re-dock guard
        // (D5): the shell's handler above has painted it. The launch's first
        // frame is also the last startup mark: the pixels are on the
        // compositor, so a launch that took seconds is now fully accounted for.
        if redraw && self.current_window == Some(window_id) {
            self.redock_guard.clear();
            if !self.first_frame_logged {
                self.first_frame_logged = true;
                startup_mark!("gui.startup.first_frame", "the first frame is presented");
            }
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
                    } else if event.downcast_ref::<VideoFrameEvent>().is_some() {
                        self.render_video_frame();
                    } else if let Some(start) = event.downcast_ref::<StartVideoRoute>() {
                        self.start_video_route(&start.0);
                    }
                }
                event => self.inner.handle_blitz_shell_event(event_loop, event),
            }
        }
    }
}

impl MbvApplication {
    /// Render the frame the core announced (`add-gui-inline-video` design D9).
    ///
    /// The route sits in the root scope, which a re-dock keeps, and the window's
    /// device comes from its renderer's own context. The route renders the frame
    /// into its texture — the mpv calls, the adapter-context lock and the bind of
    /// framebuffer 0 are its own — and answers `true` only when a stage widget
    /// shows that texture, so an unmounted stage costs the window no frame.
    fn render_video_frame(&mut self) {
        let Some(window_id) = self.current_window else {
            return;
        };
        let Some(view) = self.inner.windows.get_mut(&window_id) else {
            return;
        };
        // `None` while the renderer is suspended, which a re-dock's old window
        // is: the frame arrives again once the new one resumes.
        let Some(device) = device_handle(&view.renderer) else {
            return;
        };
        let vdom = &mut view.downcast_doc_mut::<DioxusDocument>().vdom;
        // Both root-scope values (design D8, D11): the route that hosts the run
        // and the signal the stage's fact is written through.
        let facts = vdom.in_scope(ScopeId::ROOT, || {
            Some((
                try_consume_context::<VideoRoute>()?,
                try_consume_context::<VideoStage>()?,
            ))
        });
        let Some((route, stage)) = facts else {
            return;
        };
        // The worker's reports are this event's to drain (design D8, D11): a new
        // display size, or the run's end, changes the stage's fact, and the
        // write is what swaps the still for the frame and the frame for the
        // still.
        if route.poll() {
            stage.set(vdom, route.aspect());
        }
        if route.frame(&device) {
            view.request_redraw();
        }
    }

    /// The window goes away (`add-gui-inline-video` design D8): the route offer
    /// is withdrawn, so the Owner releases the route before this process ends
    /// and the next video run plays in an `mpv` child again.
    fn withdraw_video_route(&mut self) {
        self.core.video_route_available(false);
    }

    /// Host the run the Owner asked this window for (`add-gui-inline-video`
    /// design D7).
    ///
    /// The route sits in the root scope, and the window's device and display are
    /// its renderer's and its winit window's own. The frame wake is the window's
    /// frame event, so the core's update callback redraws the stage without a
    /// poll, and the answer names the request's run and crosses back on
    /// `CoreLink`. A window with no renderer, no display, or no route answers
    /// `failed` with the reason, so the Owner fails the run instead of waiting.
    fn start_video_route(&mut self, request: &WindowVideoCoreRequest) {
        let route = self.current_window.and_then(|window_id| {
            let view = self.inner.windows.get_mut(&window_id)?;
            let device = device_handle(&view.renderer)?;
            let display = view
                .window
                .display_handle()
                .ok()
                .map(|handle| handle.as_raw())?;
            let route = view
                .downcast_doc_mut::<DioxusDocument>()
                .vdom
                .in_scope(ScopeId::ROOT, try_consume_context::<VideoRoute>)?;
            Some((device, display, route))
        });
        let Some((device, display, route)) = route else {
            tracing::warn!(
                target: "gui_video",
                run = request.run,
                "the window holds no route; the run fails"
            );
            self.core
                .reply_window_video_core(request.run, Err(NO_VIDEO_ROUTE_REASON.to_owned()));
            return;
        };
        let core = self.core.clone();
        let wake = VideoFrameEvent::wake(&self.inner.proxy);
        let reply = move |run: u64, result: Result<(), String>| {
            core.reply_window_video_core(run, result);
        };
        route.start(request, &device, display, wake, &reply);
    }
}

/// Why a run asked for on a window that cannot host it fails
/// (`add-gui-inline-video` design D7): the Owner shows it as the run's error.
const NO_VIDEO_ROUTE_REASON: &str = "the window has no video route to host the run";

/// Provides the window-bound root contexts: the shell provider, the renderer
/// and the winit window.
fn provide_window_contexts(
    doc: &mut DioxusDocument,
    renderer: DioxusNativeWindowRenderer,
    winit_window: Arc<dyn dioxus_native::winit::window::Window>,
) {
    let shell_provider =
        Arc::<dyn blitz_traits::shell::ShellProvider>::clone(&doc.inner.borrow().shell_provider);
    doc.vdom
        .in_scope(ScopeId::ROOT, move || provide_context(shell_provider));
    doc.vdom
        .in_scope(ScopeId::ROOT, move || provide_context(renderer));
    doc.vdom
        .in_scope(ScopeId::ROOT, move || provide_context(winit_window));
}

/// The window's device, as its renderer carries it (`add-gui-inline-video`
/// design D9): the renderer's own context is the `DeviceHandle` the video
/// route's render context and frame texture are made on. `None` while the
/// renderer is suspended (a window a re-dock replaced) or on a backend that
/// hands out none.
fn device_handle(renderer: &DioxusNativeWindowRenderer) -> Option<DeviceHandle> {
    renderer
        .renderer_specific_context()?
        .downcast::<DeviceHandle>()
        .ok()
        .map(|device| *device)
}

/// Whether the window renders on wgpu's GL backend (`add-gui-inline-video`
/// design D10): the route's frames arrive as GL textures, so the route is
/// offered only when the adapter's backend is GL. A user's `WGPU_BACKEND`
/// override to another backend leaves the setting with no effect and the video
/// in mpv's own window.
fn renders_on_gl(renderer: &DioxusNativeWindowRenderer) -> bool {
    device_handle(renderer)
        .is_some_and(|device| device.adapter.get_info().backend == wgpu::Backend::Gl)
}

/// Give the root element the DOM focus back when it sits outside the window's
/// tree ([`ROOT_ELEMENT_ID`], D8).
///
/// The shell delivers a keydown to the document's focused node, and the
/// window's one `keydown` handler lives on the root. Blitz clears the focus
/// after a click that matches no text input, checkbox, radio, summary, label
/// or link (blitz-dom's `handle_click`'s `if !matched { clear_focus() }`) —
/// a press on a queue row is such a click — and the focus then lands on the
/// document's `<html>` element, which carries no Dioxus id: the keydown
/// reaches no handler and every key in the window is dead from the first row
/// click on (live run of `replace-tauri-with-blitz`). A focused node the
/// click removed (a closed search field) leaves the focus the same way. A
/// node inside the root — a text input a click landed on, a field a shortcut
/// armed — keeps the focus, so only the outside ones are answered here.
fn restore_root_focus(document: &mut BaseDocument) {
    let Some(root) = document.get_element_by_id(ROOT_ELEMENT_ID) else {
        return;
    };
    if focus_within(document, root) {
        return;
    }
    document.set_focus_to(root);
}

/// Whether the document's focus sits inside `root`, the window's own tree: the
/// focused node or one of its ancestors is `root`. Focus on the document's
/// `<html>` (`NodeId` 2 in a document built by `blitz-dom`) is not inside it,
/// and neither is no focus at all.
fn focus_within(document: &BaseDocument, root: blitz_dom::NodeId) -> bool {
    let mut candidate = document.get_focussed_node_id();
    while let Some(node) = candidate {
        if node == root {
            return true;
        }
        candidate = document.get_node(node).and_then(|node| node.parent);
    }
    false
}

impl MbvApplication {
    /// `This crate:` the pointer target (`gui-pointer-target-interaction` D1).
    ///
    /// The node under the pointer is Blitz's own: `BaseDocument::resolve`
    /// refreshes the hovered node from the last pointer position, so the walk
    /// below reads the row that shows the `:hover` look even after a scroll
    /// under a still pointer. The chain is read from the window's document, and
    /// the value is written from the vdom's runtime only when it changed, as a
    /// resize writes the viewport size (D9).
    fn apply_pointer_target(&mut self, window_id: WindowId) {
        let Some(view) = self.inner.windows.get_mut(&window_id) else {
            return;
        };
        let target = pointer_target(&hover_chain(&view.doc.inner()));
        let doc = view.downcast_doc_mut::<DioxusDocument>();
        self.pointer_target.set(&doc.vdom, target);
    }

    /// `This crate:` apply a resize to the window's tree (D9).
    ///
    /// The shell has already put the new size on the document's viewport
    /// (`blitz_shell::View::handle_winit_event`), without touching the tree, so
    /// the size has to reach the tree here: the size signal is written from the
    /// vdom's runtime and the tree is rendered, all before the redraw the
    /// resize asked for resolves. That frame then lays out the arrangement,
    /// panel state, and column widths the new size picks, and a continuous drag
    /// presents every frame instead of holding them for a channel hop that lands
    /// a turn late.
    fn apply_viewport(&mut self, window_id: WindowId) {
        if let Some(view) = self.inner.windows.get_mut(&window_id) {
            let size = viewport_layout_size(view.doc.inner().viewport());
            let doc = view.downcast_doc_mut::<DioxusDocument>();
            apply_viewport_size(doc, self.viewport_size.clone(), size);
        }
        // The art caps divide by the scale factor (D7), which the drain writes
        // from the window on this event. The layout size does not travel here;
        // it reached the tree above.
        let _ = self.events.unbounded_send(WindowEvent::Viewport);
    }
}

/// The document a moved-out view keeps in its place until it drops (design D5,
/// step 2): an empty tree that nothing rebuilds.
fn placeholder_document() -> DioxusDocument {
    DioxusDocument::new(VirtualDom::new(placeholder_app), DocumentConfig::default())
}

fn placeholder_app() -> Element {
    rsx! {}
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
    let net_provider: Arc<dyn NetProvider> =
        Arc::new(MbvNetProvider::new(core, events.clone(), loads.clone()));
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
    // The stage's video fact (`add-gui-inline-video` design D11) is handed back
    // the same way: the root provides its signal, and the frame event writes it
    // when the route's worker reports a display size or the run's end.
    let video_stage = VideoStage::new();
    vdom.provide_root_context(video_stage.clone());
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
    let renderer = DioxusNativeWindowRenderer::with_options(RendererOptions {
        base_color: None,
        alpha_mode: None,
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
        viewport_size,
        loads,
        pointer_target_store,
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
