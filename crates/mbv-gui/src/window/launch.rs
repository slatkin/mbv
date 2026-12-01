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
use crate::window::pin::host::{PanelOptions, PinAvailability};
use crate::window::pin::request::{apply_pin_request, pin_host_request};
use crate::window::pin::start::{PinStart, open_startup_pin};
use crate::window::pin::visibility::{PanelVisibility, apply_frame_gate};
use crate::window::pointer_target::{PointerTargetStore, hover_chain, pointer_target};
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
use dioxus_native::winit::platform::wayland::WindowAttributesWayland;
use dioxus_native::winit::window::{WindowAttributes, WindowId};
use dioxus_native::{
    DioxusDocument, DioxusNativeEvent, DioxusNativeWindowRenderer, DocumentConfig, RendererOptions,
};
use redock_guard::{RedockGuard, focus_lost};

mod redock_guard;

/// The Wayland app id of the window (D5). It is the GUI's current id, so the
/// desktop entry still matches.
const APP_ID: &str = "io.github.slatkin.mbv-gui";

/// The minimum surface width, in logical pixels (D5). The window sets
/// `minWidth` 400, so a floating window cannot shrink below the width where
/// the compact strip lays out.
const MIN_SURFACE_WIDTH: f64 = 400.0;

/// The minimum surface height, in logical pixels (D5). The window sets
/// `minHeight` 200.
const MIN_SURFACE_HEIGHT: f64 = 200.0;

/// The attributes every window the launch copy opens carries: the title and
/// the Wayland app id.
fn base_attributes() -> WindowAttributes {
    WindowAttributes::default()
        .with_title("mbv")
        .with_platform_attributes(Box::new(
            WindowAttributesWayland::default().with_name(APP_ID, "mbv"),
        ))
}

/// The layout of the window the launch copy opens (D5): the title, the
/// minimum surface size the earlier window carried, and the Wayland app id.
/// Pure, so the attributes are checkable without a window.
fn window_attributes() -> WindowAttributes {
    with_minimum_size(base_attributes())
}

/// The attributes of a re-dock (`gui-pin-window` design D5, step 3). A pinned
/// window has no minimum surface size, so the 72 px rail fits, and its size is
/// the panel host's to set. An unpinned window has the minimum of
/// [`window_attributes`] and the logical size it had before the pin,
/// `restore_size`. With no remembered size (a window born pinned), it sets no
/// surface size and the compositor picks one. Pure, so the attributes are
/// checkable without a window.
fn redock_attributes(pinned: bool, restore_size: Option<LogicalSize<f64>>) -> WindowAttributes {
    if pinned {
        base_attributes()
    } else {
        let attributes = with_minimum_size(base_attributes());
        match restore_size {
            Some(size) => attributes.with_surface_size(size),
            None => attributes,
        }
    }
}

/// The minimum surface size of a normal window (D5) on `attributes`.
fn with_minimum_size(attributes: WindowAttributes) -> WindowAttributes {
    attributes.with_min_surface_size(LogicalSize::new(MIN_SURFACE_WIDTH, MIN_SURFACE_HEIGHT))
}

/// The attributes of the first window (`gui-pin-window` design D10), decided in
/// `can_create_surfaces` before `View::init`. A saved pin that the panel host
/// accepts opens the window with no minimum surface size, because the host owns
/// its size. A refusal opens a normal window, and so does an unavailable host,
/// which logs a warning when a pin was saved. The helper sends no core command.
fn startup_attributes(start: &PinStart, pin: &PinAvailability) -> WindowAttributes {
    let pinned = match pin {
        PinAvailability::Available(host) => open_startup_pin(start, &**host),
        PinAvailability::Unavailable => {
            if start.saved_pinned() {
                tracing::warn!(
                    target: "gui_pin",
                    "pinning is unavailable; the window opens unpinned"
                );
            }
            false
        }
    };
    if pinned {
        base_attributes()
    } else {
        window_attributes()
    }
}

/// The first window before its attributes are decided (`gui-pin-window` design
/// D10): the document and renderer, and the startup pin context the attributes
/// read. `can_create_surfaces` decides the attributes and opens the window.
struct PendingWindow {
    doc: Box<dyn blitz_dom::Document>,
    renderer: DioxusNativeWindowRenderer,
    start: PinStart,
}

/// The embedder event a Pin or Unpin press sends (`gui-pin-window` design D5).
/// `pinned` is the state the press asks for. The handler runs the panel host's
/// request first and re-creates the window only after the host accepts it.
#[derive(Debug)]
pub struct RedockEvent {
    /// Whether the press asks for the pinned state.
    pub pinned: bool,
    /// The options a pinned re-dock opens the panel with, computed by the
    /// document at the press (design D5 step 1): `Some` for a Pin, `None` for an
    /// Unpin.
    pub options: Option<PanelOptions>,
}

/// An embedder command the drain sends the shell (design D5). `CloseCurrent`
/// names no window: `proxy_wake_up` closes the current one, so a quit after a
/// re-dock still ends the event loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellCommand {
    /// Close the window the application currently holds.
    CloseCurrent,
    /// The panel host accepted a toggle (design D12): the frame gate follows it.
    PanelToggled,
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
    /// The panel's visibility after the accepted toggles (design D12).
    panel_visibility: PanelVisibility,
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
        if redock.pinned && self.window_pinned {
            return;
        }
        let Some(request) = pin_host_request(redock.pinned, redock.options) else {
            tracing::warn!(
                target: "gui_pin",
                "a Pin press carries no panel options; the press drops"
            );
            return;
        };
        let answer = match &*self.pin {
            PinAvailability::Available(host) => {
                if redock.pinned {
                    self.panel_visibility.show_before_pin(&**host);
                    let _ = self.events.unbounded_send(WindowEvent::PanelVisibility {
                        hidden: self.panel_visibility.hidden(),
                    });
                }
                apply_pin_request(&**host, request)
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
        let restore_size = if redock.pinned {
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
        let attributes = redock_attributes(redock.pinned, restore_size);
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
        let shell_provider = Arc::<dyn blitz_traits::shell::ShellProvider>::clone(
            &doc.inner.borrow().shell_provider,
        );
        doc.vdom
            .in_scope(ScopeId::ROOT, move || provide_context(shell_provider));
        doc.vdom
            .in_scope(ScopeId::ROOT, move || provide_context(renderer));
        doc.vdom
            .in_scope(ScopeId::ROOT, move || provide_context(winit_window));
        view.request_redraw();
        self.inner.windows.insert(window_id, view);
        self.current_window = Some(window_id);
        self.window_pinned = redock.pinned;
        apply_frame_gate(
            self.panel_visibility,
            redock.pinned,
            self.inner.windows.get_mut(&window_id),
        );
        let _ = self.events.unbounded_send(WindowEvent::PinCommitted {
            pinned: redock.pinned,
        });
    }

    /// Answer a `ShellCommand` (design D5): `CloseCurrent` closes the current
    /// window through the shell's own `CloseWindow`, which exits the loop when
    /// no window remains.
    fn handle_shell_command(&mut self, event_loop: &dyn ActiveEventLoop, command: ShellCommand) {
        match command {
            ShellCommand::CloseCurrent => {
                if let Some(window_id) = self.current_window {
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
                apply_frame_gate(self.panel_visibility, self.window_pinned, view);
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
            let mut window = View::init(config, event_loop, &self.inner.proxy);
            let winit_window = Arc::clone(&window.window);
            let renderer = window.renderer.clone();
            let window_id = window.window_id();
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

            // Add shell provider
            let shell_provider = Arc::<dyn blitz_traits::shell::ShellProvider>::clone(
                &doc.inner.borrow().shell_provider,
            );
            doc.vdom
                .in_scope(ScopeId::ROOT, move || provide_context(shell_provider));

            // Add renderer
            doc.vdom
                .in_scope(ScopeId::ROOT, move || provide_context(renderer));

            // Add winit window
            doc.vdom
                .in_scope(ScopeId::ROOT, move || provide_context(winit_window));

            // Queue rebuild
            doc.initial_build();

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
        // The source's `event_handlers.apply_event` would run here; this copy
        // holds no handlers (see the struct's note).
        self.inner.window_event(event_loop, window_id, event);
        // The current window's first presented frame ends the re-dock guard
        // (D5): the shell's handler above has painted it.
        if redraw && self.current_window == Some(window_id) {
            self.redock_guard.clear();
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
                            pinned = redock.pinned,
                            "the window re-docks"
                        );
                        self.redock(event_loop, redock);
                    } else if let Some(command) = event.downcast_ref::<ShellCommand>() {
                        self.handle_shell_command(event_loop, *command);
                    }
                }
                event => self.inner.handle_blitz_shell_event(event_loop, event),
            }
        }
    }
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
    event_loop
        .run_app(application)
        .expect("the window event loop runs");
}

#[cfg(test)]
mod tests;
