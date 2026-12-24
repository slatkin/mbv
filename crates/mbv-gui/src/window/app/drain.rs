//! The window channel's drain (D4): the root's one long-lived future, the
//! contexts it dispatches into, and the batch write and pin facts it applies.
//! The root builds the [`Drain`] and hands it to [`use_window_drain`]; every
//! event from outside the tree dispatches here.

use std::rc::Rc;
use std::sync::Arc;

use blitz_shell::{BlitzShellEvent, BlitzShellProxy};
use dioxus_native::prelude::*;
use dioxus_native::winit::window::Window;
use futures_channel::mpsc::TryRecvError;
use futures_util::StreamExt;

use crate::bridge::sections::GuiSectionBatch;
use crate::gui_core::GuiPinCommand;
use crate::window::activate;
use crate::window::app::views::MiniView;
use crate::window::channel::{CoreLink, EventSlot, WindowEvent};
use crate::window::clock::FiredTimers;
use crate::window::components::art_image::ArtEvents;
use crate::window::launch::{ShellCommand, StartVideoRoute, StopVideoRouteEvent};
use crate::window::library::state::LibraryState;
use crate::window::pin::host::PinAvailability;
use crate::window::pin::request::{redock_event, set_pin_changes};
use crate::window::pin::state::{
    PinState, pinned_collapse_view, pinned_focus_loss_view, pinned_play_view, toggle_pinned_window,
};
use crate::window::pin::visibility::PanelVisibility;
use crate::window::playhead::Playhead;
use crate::window::playhead::mark::MarkPhase;
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::Sections;
use crate::window::tooltip::TooltipStore;

/// Apply one batch the drain task received (D6): the sections write in one
/// pass and the playhead stamps the batch's anchor. The batch's rows and panel
/// states reach the document in this poll's render, and the boxes they resize
/// report through their own `onresize` handlers (D5).
fn apply_batch(sections: &mut Sections, playhead: &mut Playhead, batch: &GuiSectionBatch) {
    sections.apply_batch(batch);
    if let Some(anchor) = &batch.playhead {
        playhead.stamp_if_new(anchor);
    }
}

/// The warning a Pin request shows on a window with no panel host (X11, or a
/// compositor without layer-shell).
const NO_PIN_HOST_REASON: &str = "Pinning needs a Wayland session with layer-shell support";

/// The drain task's state (D4): the contexts the event dispatch reads and
/// writes. The root builds one and hands it to [`use_window_drain`].
#[derive(Clone)]
pub(super) struct Drain {
    pub(super) proxy: BlitzShellProxy,
    pub(super) art_events: ArtEvents,
    pub(super) fired: FiredTimers,
    pub(super) sections: Sections,
    pub(super) playhead: Playhead,
    /// The playing mark's phase: its step timer passes through here.
    pub(super) mark: MarkPhase,
    pub(super) library: LibraryState,
    /// The window-scope pin state. The drain is its only writer: a commit lands
    /// here after the re-create succeeds (`gui-pin-window` design D5).
    pub(super) pin_state: Signal<PinState>,
    /// The core link an accepted pin reports through (design D10).
    pub(super) link: CoreLink,
    /// The panel host the toggle reaches (design D12): the root's own context
    /// value, the one the pin paths read. `None` when no host started.
    pub(super) pin_host: Option<Rc<PinAvailability>>,
    /// The dragged widths a Pin or Unpin request reads for its re-dock options,
    /// as a header press reads them (design D13).
    pub(super) widths: PanelWidthsStore,
    /// The window's hover tooltip (`gui-tooltips` design D3): its reveal and
    /// cool-down timers pass through here, and a consumed id never reaches
    /// `FiredTimers`.
    pub(super) tooltip: TooltipStore,
}

impl Drain {
    /// Re-dock for an Owner pin request (`gui-pin-window` design D13), as a header
    /// press does. Without a panel host a Pin shows a warning toast instead.
    fn request_pin(&mut self, pinned: bool) {
        let available = matches!(
            self.pin_host.as_deref(),
            Some(PinAvailability::Available(_))
        );
        if pinned && !available {
            self.link.pin(GuiPinCommand::Refused {
                reason: NO_PIN_HOST_REASON.to_owned(),
            });
            return;
        }
        let toggles = self.sections.panel.cloned();
        let event = redock_event(pinned, &toggles, &self.widths.dragged());
        self.proxy
            .send_event(BlitzShellEvent::embedder_event(event));
    }

    /// Toggle the panel for the Owner (`gui-pin-window` design D12). A pinned
    /// window hides or shows its panel; an unpinned one ignores it. A refusal
    /// logs one warning and shows no toast, because the window that would show
    /// it is the one that is hidden.
    fn toggle_panel(&mut self) {
        let state = *self.pin_state.peek();
        tracing::info!(target: "gui_pin", ?state, "the pinned window toggle arrives");
        match toggle_pinned_window(state, self.pin_host.as_deref()) {
            // The shell stops or restarts the frames with the panel.
            Some(Ok(())) => {
                tracing::info!(target: "gui_pin", "the panel host accepted the toggle");
                self.proxy
                    .send_event(BlitzShellEvent::embedder_event(ShellCommand::PanelToggled));
            }
            Some(Err(error)) => tracing::warn!(
                target: "gui_pin",
                reason = error.reason(),
                "the pinned window toggle was refused"
            ),
            None => {}
        }
    }

    /// Bring the window forward in place (`add-gui-inline-video` design D19).
    /// The window is never re-created, so the video route, the document, and
    /// every window fact continue.
    fn come_forward(&mut self, token: Option<&str>, window: &dyn Window, hidden: bool) {
        let pinned = matches!(*self.pin_state.peek(), PinState::Pinned { .. });
        tracing::info!(
            target: "gui_window",
            pinned,
            hidden,
            activation = token.is_some(),
            "the Owner asked this window to come forward"
        );
        // A pinned window shows its panel through the one toggle path, so the
        // shell flips the frame gate with it.
        activate::come_forward(window, pinned, hidden, token, || self.toggle_panel());
    }

    /// Dispatch one drained event (D4). `visibility` is the panel's hidden fact
    /// as the accepted toggles left it, which a focus request reads (design
    /// D19).
    fn dispatch(&mut self, event: WindowEvent, visibility: &mut PanelVisibility) {
        match event {
            // The quit names no window: the shell closes the window the
            // application holds current (`gui-pin-window` design D5).
            WindowEvent::Quit => {
                self.proxy
                    .send_event(BlitzShellEvent::embedder_event(ShellCommand::CloseCurrent));
            }
            // A viewport change needs no drain work. The layout size does not
            // arrive here: the launch copy writes it into the tree before the
            // frame that resolves at the new size (D9), so this event would be
            // a turn late for it.
            WindowEvent::Viewport => {}
            // A focus loss the re-dock guard did not cause sets the Queue view
            // when the window is pinned in the Full view, keeping its pick
            // (`gui-pinned-mini-browse` design D6).
            WindowEvent::FocusLost { guarded } => {
                let state = *self.pin_state.peek();
                if let Some(next) = pinned_focus_loss_view(state, guarded) {
                    self.pin_state.set(next);
                }
            }
            // A re-dock the host accepted and the shell re-created commits the
            // pin state (design D5, step 4), then tells the core.
            WindowEvent::PinCommitted { pinned } => {
                let state = if pinned {
                    PinState::queue_view(MiniView::Queue)
                } else {
                    PinState::Unpinned
                };
                self.pin_state.set(state);
                self.link.pin(GuiPinCommand::Pinned(pinned));
            }
            // The panel's hidden state after the window's show or hide: the core holds
            // it and reports it to the Owner with the pinned fact. The drain keeps its
            // own copy for the focus request (`add-gui-inline-video` design D19), and
            // this write is its only source, so it matches the shell's frame gate.
            WindowEvent::PanelVisibility { hidden } => {
                if visibility.hidden() != hidden {
                    visibility.toggle();
                }
                self.link.pin(GuiPinCommand::PanelHidden(hidden));
            }
            // The Owner's toggle, forwarded by the core (`gui-pin-window` design D12).
            WindowEvent::TogglePinnedWindow => self.toggle_panel(),
            // The Owner's pin request (`gui-pin-window` design D13): the same re-dock
            // a header press sends, with the options computed from the state now. A
            // request the window already satisfies sends nothing.
            WindowEvent::SetPinnedWindow { pinned } => {
                let state = *self.pin_state.peek();
                if set_pin_changes(state, pinned) {
                    self.request_pin(pinned);
                }
            }
            // The Owner's request that this window host a video run's mpv core
            // (`add-gui-inline-video` design D7): the shell starts the route,
            // because the route's core and its surface are the window's own and
            // are made on the main thread.
            WindowEvent::WindowVideoCoreRequest(request) => {
                self.proxy
                    .send_event(BlitzShellEvent::embedder_event(StartVideoRoute(request)));
            }
            // The daemon-lost edge (`add-gui-inline-video` design D7): the
            // Owner link is gone, so the route stops and the stage returns
            // to the still. The shell handles it on the main thread.
            WindowEvent::StopVideoRoute => {
                self.proxy
                    .send_event(BlitzShellEvent::embedder_event(StopVideoRouteEvent));
            }
            // The Owner's request that this window come forward
            // (`add-gui-inline-video` design D19): a pinned window shows its
            // hidden panel through the toggle path, an unpinned one activates
            // its own surface with the launch's token, and without a token it
            // asks for attention. The window is read here, at the request: a
            // re-dock replaces the context, and a copy the drain held would
            // keep the old toplevel and its surface alive.
            WindowEvent::FocusWindow { activation_token } => {
                let window = consume_context::<Arc<dyn Window>>();
                self.come_forward(activation_token.as_deref(), &*window, visibility.hidden());
            }
            // An art answer reaches its `ArtImage` through the store (D7).
            WindowEvent::Art(event) => self.art_events.push(event),
            // A passed timer reaches the surface that armed it (D10). The
            // playhead's clocks, the playing mark's step, and the Search
            // query's debounce consume their own ids here, so only an id none
            // of them owns waits in `FiredTimers`; a consumed id left there
            // would never be taken.
            WindowEvent::Timer(timer) => {
                let tooltip_timer = self.tooltip.on_timer(timer);
                let playhead_timer = self.playhead.on_timer(timer);
                let mark_timer = self.mark.on_timer(timer);
                let search_timer = self.library.on_search_timer(timer);
                if !tooltip_timer && !playhead_timer && !mark_timer && !search_timer {
                    self.fired.push(timer);
                }
            }
            // A section batch writes the stores (D6). A user play the batch
            // carries shows the Queue in the Queue view, on the Queue pick
            // (`gui-pinned-mini-browse` design D5): the epoch compares before
            // and after the write. A collapse the batch turns on moves a pinned
            // Full view to the Queue view, keeping the pick (design D6), so
            // every collapse route, and the render that follows it, meets the
            // Queue view.
            WindowEvent::Batch(batch) => {
                let epoch_before = self.sections.panel.peek().user_play_epoch;
                let collapsed_before = self.sections.panel.peek().collapsed;
                apply_batch(&mut self.sections, &mut self.playhead, &batch);
                let played = self.sections.panel.peek().user_play_epoch != epoch_before;
                let collapsed = self.sections.panel.peek().collapsed;
                let state = *self.pin_state.peek();
                let next = pinned_play_view(state, played)
                    .or_else(|| pinned_collapse_view(state, collapsed_before, collapsed));
                if let Some(next) = next {
                    self.pin_state.set(next);
                }
            }
        }
    }
}

/// The window channel's drain (D4): the root's one long-lived future. The
/// receiver is taken once; the drain lives for the window's life.
///
/// One drain cycle dispatches the awaited event and every event already
/// queued behind it in one task poll, so Dioxus renders the cycle's writes
/// once. A landing batch that queues while the previous batch's render is
/// still running applies in the same poll as that batch's successors, so
/// closely-spaced landings (the progressive per-album track landings, the
/// clustered restore fetches) produce one projection update, not one per
/// landing. The painted end state is unchanged — a batch carries the full
/// present value of every section it names — only the number of
/// intermediate re-renders shrinks.
pub(super) fn use_window_drain(drain: Drain, slot: EventSlot) {
    use_future(move || {
        let mut drain = drain.clone();
        let slot = slot.clone();
        async move {
            let Some(mut events) = slot.take() else {
                return;
            };
            // The panel's hidden fact as the accepted toggles left it, the one
            // a pinned focus request reads (`add-gui-inline-video` design D19).
            let mut visibility = PanelVisibility::default();
            loop {
                let Some(event) = events.next().await else {
                    return;
                };
                drain.dispatch(event, &mut visibility);
                if drain_queued(&mut events, &mut |event| {
                    drain.dispatch(event, &mut visibility);
                }) {
                    return;
                }
            }
        }
    });
}

/// Dispatch the events already queued behind the one the caller dispatched,
/// in the caller's poll. Returns whether the channel ended, which ends the
/// drain: a closed-and-empty receiver yields no further event.
pub(super) fn drain_queued(
    events: &mut UnboundedReceiver<WindowEvent>,
    dispatch: &mut impl FnMut(WindowEvent),
) -> bool {
    loop {
        match events.try_recv() {
            Ok(event) => dispatch(event),
            // Open and empty: back to the awaited receive.
            Err(TryRecvError::Empty) => return false,
            // Closed and drained: the stream is over.
            Err(TryRecvError::Closed) => return true,
        }
    }
}
