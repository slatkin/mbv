//! PANEL BASE's column divider (`gui-component-architecture` design D1, D10; the
//! port of `PanelDivider`, `replace-tauri-with-blitz` task 5.1 / add-gui-library-
//! panel design D4): the Queue panel's column and the Wide arrangement's Hero
//! pane are resized by dragging. The drag reports the sized column's new width
//! in pixels and the session keeps it ([`crate::window::resize`]), so this
//! component holds nothing beyond the drag itself. A double-click reports the
//! reset to the default width, and the pointer affordance is the column-resize
//! cursor over a band that lights while hovered or dragged. The band takes no
//! width in the row: its negative margins lay it over the seam, above both
//! columns, so the two columns meet directly.
//!
//! The divider captures the pointer on its own press (`upgrade-dioxus-alpha4`
//! design D4), through its mounted handle: the drag's moves and its release
//! reach the divider wherever the pointer goes, outside the window included, so
//! no root store and no root routing carry the drag. The sized column sits on
//! one side of the divider, so a drag right widens a column left of the divider
//! and narrows one right of it.

use dioxus_native::prelude::*;

use super::style;

use crate::window::channel::CoreLink;
use crate::window::input::f32_from_f64;
use tracing::debug;

/// The side of the divider the sized column sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DividerSide {
    /// The sized column is left of the divider: a drag right widens it.
    Left,
    /// The sized column is right of the divider: a drag left widens it.
    Right,
}

/// What the divider resizes, for the accessible name and the tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DividerName {
    /// The Queue panel's column.
    Queue,
    /// The Wide arrangement's Hero pane (design D1 of
    /// `gui-library-first-layout`): the pane right of the list.
    Hero,
}

impl DividerName {
    /// The `data-divider` value the band paints.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Queue => "queue",
            Self::Hero => "hero",
        }
    }

    /// The divider's accessible name.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Queue => "Resize the Queue panel",
            Self::Hero => "Resize the Hero pane",
        }
    }
}

/// One drag under way: where it started, the width it started from, which
/// side the sized column sits on, and the callback that reports each new
/// width.
#[derive(Clone, Copy)]
struct ActiveDrag {
    origin_x: f64,
    start_width: f32,
    /// `+1.0` for a `Left` column, `-1.0` for a `Right` one.
    sign: f64,
    on_drag: Callback<f32>,
}

impl ActiveDrag {
    /// The side's sign: a drag right widens a `Left` column and narrows a
    /// `Right` one.
    fn sign(side: DividerSide) -> f64 {
        match side {
            DividerSide::Left => 1.0,
            DividerSide::Right => -1.0,
        }
    }

    /// The sized column's new width: the start width plus the signed drag
    /// distance. The callback's clamp keeps the width in range, so the raw
    /// report may point anywhere.
    fn width(&self, client_x: f64) -> f32 {
        self.start_width + f32_from_f64(self.sign * (client_x - self.origin_x))
    }
}

/// The props of the column divider (the `PanelDivider` props, in
/// order).
#[derive(Props, Clone, PartialEq)]
pub struct PanelDividerProps {
    /// The side of the divider the sized column sits on.
    pub side: DividerSide,
    /// The sized column's width when a drag starts, in pixels.
    pub width: f32,
    /// What the divider resizes, for the accessible name and the tests.
    pub name: DividerName,
    /// A drag's new width for the sized column, in pixels.
    pub on_drag: Callback<f32>,
    /// A double-click: the sized column returns to its default width.
    pub on_reset: Callback<()>,
}

impl std::fmt::Debug for PanelDividerProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The callbacks carry no painted fact; the divider's identity and
        // width do.
        f.debug_struct("PanelDividerProps")
            .field("side", &self.side)
            .field("width", &self.width)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// The column divider (task 5.1). The band paints the column-resize cursor
/// over the drag affordance; the drag is the divider's own, carried by the
/// pointer its press captured.
#[component]
pub fn PanelDivider(props: PanelDividerProps) -> Element {
    // The drag under way, if any: its data and the band's drag look in one
    // fact, since the drag look is the ownership fact — it is `true` only
    // while this divider holds the drag.
    let mut active = use_signal(|| Option::<ActiveDrag>::None);
    // The mounted handle the press captures the pointer through (design D4).
    let mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    // The core link the kept moves report the pointer activity through. The
    // window root reports the activity of every motion it forwards, so this
    // divider reports the activity of the motions it keeps.
    let activity_link = try_consume_context::<CoreLink>();

    // A divider that unmounts mid-drag (a rearrangement or the collapse
    // toggle) leaves no drag armed: the former client `$effect` teardown stopped the
    // window listeners.
    use_drop(move || {
        if active.cloned().is_some() {
            active.set(None);
        }
    });

    let side = props.side;
    let on_drag = props.on_drag;
    let width = props.width;
    let on_pointerdown = move |event: PointerEvent| {
        // Only the primary button drags, as the former client `startDrag`
        // did; the press itself forwards to the core through the root's
        // handler, as every other press does.
        if !matches!(
            event.data.trigger_button(),
            Some(dioxus_html::input_data::MouseButton::Primary)
        ) {
            return;
        }
        event.prevent_default();
        active.set(Some(ActiveDrag {
            origin_x: event.data.client_coordinates().x,
            start_width: width,
            sign: ActiveDrag::sign(side),
            on_drag,
        }));
        // The divider has no child control that needs the click, so the
        // capture starts with the press (design D4): the drag's moves and
        // its release then reach this divider wherever the pointer goes,
        // outside the window included.
        if let Some(mounted) = mounted.cloned() {
            let pending = mounted.set_pointer_capture(event.pointer_id());
            spawn(async move {
                if let Err(error) = pending.await {
                    debug!(?error, "the divider could not capture the pointer");
                }
            });
        }
    };
    let on_pointermove = move |event: PointerEvent| {
        let Some(drag) = active.cloned() else {
            return;
        };
        let client_x = event.data.client_coordinates().x;
        drag.on_drag.call(drag.width(client_x));
        // The captured drag's motion is this divider's to drive (design D4):
        // the capture sends it here wherever the pointer is, and the window
        // root must not report the same motion's activity again.
        if let Some(link) = activity_link.as_ref() {
            link.pointer_activity();
        }
        event.stop_propagation();
    };
    let on_pointerup = move |_: PointerEvent| {
        // The release ends the drag; the last move's callback already
        // clamped and saved the width it reported. The release still
        // bubbles, so the window root reports the pointer activity it
        // always reports.
        if active.cloned().is_some() {
            active.set(None);
        }
    };
    let on_lost_pointer_capture = move |_: PointerEvent| {
        // A capture the system takes away ends the drag with no effect
        // (design D4).
        if active.cloned().is_some() {
            active.set(None);
        }
    };

    rsx! {
        button {
            "type": "button",
            "aria-label": props.name.label(),
            style: style::divider_style(),
            onmounted: move |event: Event<MountedData>| {
                let mut mounted = mounted;
                mounted.set(Some(event));
            },
            onpointerdown: on_pointerdown,
            onpointermove: on_pointermove,
            onpointerup: on_pointerup,
            onlostpointercapture: on_lost_pointer_capture,
            ondoubleclick: move |_| {
                props.on_reset.call(());
            },
            ..style::divider_attrs(props.name.name(), active.cloned().is_some()),
            if props.name == DividerName::Queue {
                span { style: style::divider_line_style() }
            }
        }
    }
}
