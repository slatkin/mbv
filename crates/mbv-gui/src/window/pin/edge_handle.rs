//! The pure math of the pinned window's edge drag handle (design D8). The
//! handle sits on the panel's inner edge; a drag turns the pointer position
//! into a target width. The component that paints the handle and captures the
//! pointer is not here, so these functions run without a window.

use std::rc::Rc;

use dioxus_native::prelude::*;
use num_traits::ToPrimitive;
use tracing::debug;

use super::host::{Edge, Gutters, PanelHost, PinAvailability};
use super::size_effect::{PinnedSizeSettings, size_request};
use super::state::{PinState, PinnedView, full_view_minimum, full_view_width, pinned_reserve};
use crate::bridge::layout::LayoutSize;
use crate::window::arrangement::{QUEUE_PANEL_MAX_WIDTH_PX, QUEUE_PANEL_WIDTH_PX};
use crate::window::channel::CoreLink;
use crate::window::components::panel::{pin_edge_attrs, pin_edge_style};
use crate::window::resize::{DraggedWidths, PanelWidthsStore, saved_width_px, width_px};
use crate::window::sections::Sections;

/// The target width of an edge drag at pointer position `pointer_x` (design D8).
///
/// The drag measures the distance from the docked edge, not the window-relative
/// `x`. A left dock measures `pointer_x`. A right dock measures
/// `window_width - pointer_x`. The distance stays put while a right-docked
/// window grows leftward, but its window-relative `x` shifts.
///
/// `press_offset` is `start_width - distance_at_press`, taken once at the
/// press. The first move at the press point therefore returns `start_width`.
/// A right-docked move must pass the live window width (read at the move),
/// not the width at the press, because the window changes size during the drag.
#[must_use]
pub fn drag_target_width(edge: Edge, pointer_x: f64, window_width: f64, press_offset: f64) -> f32 {
    let distance = match edge {
        Edge::Left => pointer_x,
        Edge::Right => window_width - pointer_x,
    };
    (distance + press_offset).to_f32().unwrap_or(0.0)
}

/// Clamps a live drag `width` for the pinned `view` (design D8).
///
/// A Queue target holds to the Queue panel's 400..800 px range. The pinned
/// Queue view has no Library column, so no container room applies. A Full
/// target uses the Full view's clamp (`state::full_view_width`): at least the
/// expanded Queue width plus the Library's Mini threshold, and at most the
/// host output minus the horizontal gutters when `output` is known.
#[must_use]
pub fn clamp_pinned_drag_width(
    view: PinnedView,
    width: f32,
    dragged: &DraggedWidths,
    output: Option<(u32, u32)>,
    gutters: Gutters,
) -> f32 {
    let width = width.round();
    match view {
        PinnedView::Queue => width.clamp(QUEUE_PANEL_WIDTH_PX, QUEUE_PANEL_MAX_WIDTH_PX),
        PinnedView::Full => full_view_width(Some(width), dragged, output, gutters),
    }
}

/// How far past a clamp's own limit the pointer pulls before the drag switches
/// the pinned view (design D8). Far enough past the limit that a drag to it does
/// not snap by accident, and short enough to read as one pull.
pub const SNAP_PULL_PX: f32 = 48.0;

/// The view a drag on `view` snaps to at the raw pointer width `pointer_width`,
/// or `None` while the drag resizes as usual (design D8).
///
/// A Queue width past the Queue panel's maximum plus the pull snaps to the Full
/// view, and a Full width below the Full view's minimum minus the pull snaps to
/// the Queue view. The Full view's minimum is the low clamp's floor, which a
/// narrow output's ceiling does not lower, so the pull reads the same on every
/// output and the output size and gutters do not enter.
#[must_use]
pub fn pinned_drag_snap(
    view: PinnedView,
    pointer_width: f32,
    dragged: &DraggedWidths,
) -> Option<PinnedView> {
    match view {
        PinnedView::Queue if pointer_width > QUEUE_PANEL_MAX_WIDTH_PX + SNAP_PULL_PX => {
            Some(PinnedView::Full)
        }
        PinnedView::Full if pointer_width < full_view_minimum(dragged) - SNAP_PULL_PX => {
            Some(PinnedView::Queue)
        }
        PinnedView::Queue | PinnedView::Full => None,
    }
}

/// The props of the pinned edge handle: the pinned view it resizes. The dock,
/// the reserve, and the gutters come from the live `[panel]` section at each
/// event, not from the start.
#[derive(Props, Clone, Debug, PartialEq)]
pub struct PinEdgeHandleProps {
    /// The pinned view the handle resizes: the Queue view or the Full view.
    pub view: PinnedView,
    /// The window's measured container. A right dock measures its pointer
    /// distance from this width, which grows while the window grows.
    pub container: Signal<LayoutSize>,
}

/// One drag under way (design D8): the view it resizes, the dock, the press
/// offset, the width the press started from, and the last width the host
/// accepted, which the release saves. A snap spends the drag, so the rest of
/// the press only ends it.
#[derive(Clone, Copy, PartialEq)]
struct ActiveDrag {
    view: PinnedView,
    edge: Edge,
    press_offset: f64,
    start_width: f32,
    last_accepted: f32,
    spent: bool,
}

/// The signals and handles one handle's events read and write. Every field is
/// a handle, so each event closure holds its own clone.
#[derive(Clone)]
struct DragEnv {
    host: Option<Rc<PinAvailability>>,
    sections: Sections,
    widths: PanelWidthsStore,
    container: Signal<LayoutSize>,
    pin: Signal<PinState>,
    drag: Signal<Option<ActiveDrag>>,
    /// The latest raw target a move reported and no `set_size` has taken yet.
    pending: Signal<Option<f32>>,
}

impl DragEnv {
    /// The panel host, when the window has one.
    fn panel_host(&self) -> Option<&dyn PanelHost> {
        match self.host.as_deref()? {
            PinAvailability::Available(host) => Some(&**host),
            PinAvailability::Unavailable => None,
        }
    }

    /// The live `[panel]` settings the pinned size reads.
    fn settings(&self) -> PinnedSizeSettings {
        PinnedSizeSettings::from_panel(&self.sections.panel.peek().config)
    }

    /// The live container width the distance measure reads.
    fn window_width(&self) -> f64 {
        f64::from(self.container.peek().width)
    }

    /// Starts a drag at `pointer_x` on `view`. The start width is the width
    /// the pinned window paints, and the press offset makes the first move at
    /// the press point return that width (design D8).
    fn begin(&self, view: PinnedView, pointer_x: f64) -> Option<ActiveDrag> {
        let host = self.panel_host()?;
        let settings = self.settings();
        let start = {
            let panel = self.sections.panel.peek();
            let request = size_request(
                view,
                &panel,
                &self.widths.dragged(),
                self.widths.full_view(),
                host.output_size(),
                settings,
            );
            saved_width_px(request.px)
        };
        let distance = drag_target_width(settings.edge, pointer_x, self.window_width(), 0.0);
        Some(ActiveDrag {
            view,
            edge: settings.edge,
            press_offset: f64::from(start) - f64::from(distance),
            start_width: start,
            last_accepted: start,
            spent: false,
        })
    }

    /// Writes the drag under way. A signal handle is a copy, so the write
    /// needs no borrow of the env.
    fn set_drag(&self, value: Option<ActiveDrag>) {
        let mut drag = self.drag;
        drag.set(value);
    }

    /// Writes the pending raw target.
    fn set_pending(&self, value: Option<f32>) {
        let mut pending = self.pending;
        pending.set(value);
    }

    /// Takes the pending raw target, leaving none pending.
    fn take_pending(&self) -> Option<f32> {
        let raw = *self.pending.peek();
        if raw.is_some() {
            self.set_pending(None);
        }
        raw
    }

    /// Snaps the drag under way to the view `raw` pulls to, when it pulls to one
    /// (design D8). The last accepted width saves for the view the drag resized
    /// before the pin state switches view, so the view that shows next reads the
    /// width the drag reached instead of the width the store held before it. The
    /// pin state switches view with the pick unchanged, and the drag turns
    /// spent, so every later move of the press changes nothing.
    fn snap(&self, active: &mut ActiveDrag, raw: f32, dragged: &DraggedWidths) -> bool {
        let Some(view) = pinned_drag_snap(active.view, raw, dragged) else {
            return false;
        };
        let state = *self.pin.peek();
        let PinState::Pinned { pick, .. } = state else {
            return false;
        };
        self.save_width(*active);
        active.spent = true;
        self.set_drag(Some(*active));
        let mut pin = self.pin;
        pin.set(PinState::Pinned { view, pick });
        true
    }

    /// Saves the drag's last accepted width for the view it resized (design D8),
    /// unless no move changed it. A release saves through here, and so does a
    /// snap, before it switches the view.
    fn save_width(&self, active: ActiveDrag) {
        if active.last_accepted.to_bits() == active.start_width.to_bits() {
            return;
        }
        let mut widths = self.widths.clone();
        match active.view {
            PinnedView::Queue => widths.drag_pinned_queue_width(active.last_accepted),
            PinnedView::Full => widths.drag_full_view_width(active.last_accepted),
        }
    }

    /// Sends one raw target to the host, clamped first (design D8). A target
    /// past a clamp's pull snaps the view instead of resizing. An accepted call
    /// records its width. A refused call keeps the last accepted width and logs
    /// a warning; no toast shows.
    fn send(&self, raw: f32) {
        let Some(mut active) = *self.drag.peek() else {
            return;
        };
        if active.spent {
            return;
        }
        let Some(host) = self.panel_host() else {
            return;
        };
        let dragged = self.widths.dragged();
        if self.snap(&mut active, raw, &dragged) {
            return;
        }
        let settings = self.settings();
        let width = clamp_pinned_drag_width(
            active.view,
            raw,
            &dragged,
            host.output_size(),
            settings.gutters,
        );
        let px = width_px(width);
        // A move that lands on the width already accepted changes nothing on the
        // host or in the view, so it skips the proxy round-trip and the signal write.
        if px == width_px(active.last_accepted) {
            return;
        }
        match host.set_size(px, pinned_reserve(active.view, settings.reserve), Some(0)) {
            Ok(()) => {
                active.last_accepted = width;
                self.set_drag(Some(active));
            }
            Err(error) => {
                tracing::warn!(
                    target: "gui_pin",
                    reason = error.reason(),
                    "the panel host refused set_size"
                );
            }
        }
    }

    /// Ends the drag on a release or a capture the system takes. A target the
    /// moves left pending goes to the host once more, then the last accepted
    /// width saves for the view it resized (design D8). A width no move changed
    /// saves nothing, and a snap already saved its width, so the release saves
    /// it no second time.
    fn finish(&self) {
        if self.drag.peek().is_none() {
            return;
        }
        if let Some(raw) = self.take_pending() {
            self.send(raw);
        }
        let Some(active) = *self.drag.peek() else {
            return;
        };
        if !active.spent {
            self.save_width(active);
        }
        self.set_drag(None);
    }

    /// Drops the drag and any pending target with no save, for an unmount
    /// mid-drag.
    fn cancel(&self) {
        if self.drag.peek().is_some() {
            self.set_drag(None);
        }
        if self.pending.peek().is_some() {
            self.set_pending(None);
        }
    }
}

/// The pinned window's inner-edge handle (design D8, tasks 6.1 and 6.2): a
/// band on the panel row's edge away from the dock, mounted only while the
/// window is pinned in the Queue or the Full view. Its drag captures the
/// pointer on the press, as `PanelDivider` does. A move records a pending
/// target, and the effect sends at most one `set_size` per render. A target
/// past the clamp's pull snaps the pin state to the other view and spends the
/// drag, so the rest of that press changes no width. The release saves the last
/// width the host accepted, for the view the drag started in.
#[component]
pub fn PinEdgeHandle(props: PinEdgeHandleProps) -> Element {
    let view = props.view;
    let drag = use_signal(|| Option::<ActiveDrag>::None);
    let pending = use_signal(|| Option::<f32>::None);
    // The mounted handle the press captures the pointer through.
    let mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let env = DragEnv {
        host: use_hook(try_consume_context::<Rc<PinAvailability>>),
        sections: use_hook(consume_context::<Sections>),
        widths: use_hook(consume_context::<PanelWidthsStore>),
        // The window-scope pin state the drag snaps (design D8), the same one
        // the size effect sends the view's width from.
        pin: use_hook(consume_context::<Signal<PinState>>),
        container: props.container,
        drag,
        pending,
    };
    // The core link the kept moves report the pointer activity through, as
    // `PanelDivider` does.
    let activity_link = try_consume_context::<CoreLink>();

    // A handle that unmounts mid-drag ends the drag with no save, as
    // `PanelDivider` ends its own.
    let drop_env = env.clone();
    use_drop(move || drop_env.cancel());

    // The drain: at most one `set_size` per render, from the latest pending
    // target. The effect reads `pending` alone, so its own writes do not
    // re-queue a send it already made.
    let effect_env = env.clone();
    use_effect(move || {
        if let Some(raw) = effect_env.pending.cloned() {
            effect_env.set_pending(None);
            effect_env.send(raw);
        }
    });

    let dock = PinnedSizeSettings::from_panel(&env.sections.panel.read().config).edge;
    let dragging = drag.read().is_some();

    let press_env = env.clone();
    let on_pointerdown = move |event: PointerEvent| {
        // Only the primary button drags, as `PanelDivider`'s press does.
        if !matches!(
            event.data.trigger_button(),
            Some(dioxus_html::input_data::MouseButton::Primary)
        ) {
            return;
        }
        event.prevent_default();
        let Some(active) = press_env.begin(view, event.data.client_coordinates().x) else {
            return;
        };
        press_env.set_drag(Some(active));
        // The capture starts with the press, so the drag's moves and its
        // release reach the handle wherever the pointer goes.
        if let Some(mounted) = mounted.cloned() {
            let pending = mounted.set_pointer_capture(event.pointer_id());
            spawn(async move {
                if let Err(error) = pending.await {
                    debug!(
                        ?error,
                        "the pinned edge handle could not capture the pointer"
                    );
                }
            });
        }
    };
    let move_env = env.clone();
    let on_pointermove = move |event: PointerEvent| {
        let Some(active) = *move_env.drag.peek() else {
            return;
        };
        let target = drag_target_width(
            active.edge,
            event.data.client_coordinates().x,
            move_env.window_width(),
            active.press_offset,
        );
        move_env.set_pending(Some(target));
        // The captured move is this handle's to report (design D4 of the
        // divider), so the window root does not report it again.
        if let Some(link) = activity_link.as_ref() {
            link.pointer_activity();
        }
        event.stop_propagation();
    };
    let up_env = env.clone();
    let on_pointerup = move |_: PointerEvent| up_env.finish();
    let lost_env = env.clone();
    let on_lost_pointer_capture = move |_: PointerEvent| lost_env.finish();

    rsx! {
        button {
            "type": "button",
            "aria-label": "Resize the pinned panel",
            style: pin_edge_style(dock == Edge::Left),
            onmounted: move |event: Event<MountedData>| {
                let mut mounted = mounted;
                mounted.set(Some(event));
            },
            onpointerdown: on_pointerdown,
            onpointermove: on_pointermove,
            onpointerup: on_pointerup,
            onlostpointercapture: on_lost_pointer_capture,
            ..pin_edge_attrs(dragging),
        }
    }
}
