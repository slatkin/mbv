//! The pin state and the pure width and column rules of the pinned window
//! (design D6). The window-scope `Signal` holds a `PinState`; these functions
//! turn it, with the stored widths and the host's output size, into the
//! columns, the widths, the reserve mode, and the tween the pinned window
//! paints and requests.

use num_traits::ToPrimitive;

use super::host::{Edge, Gutters, PanelError, PinAvailability, Reserve};
use crate::bridge::frame::GuiPanelToggles;
use crate::window::app::views::MiniView;
use crate::window::arrangement::{
    LIBRARY_MINI_MAX_WIDTH_PX, LIBRARY_WIDE_MIN_WIDTH_PX, QUEUE_PANEL_WIDTH_PX, queue_column_width,
};
use crate::window::components::library_top_bar::HeaderPress;
use crate::window::resize::DraggedWidths;

/// Whether the window is pinned, and which view and Queue pick a pinned window
/// shows (design D1 of `gui-pinned-mini-browse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinState {
    Unpinned,
    /// The view, and the Queue view's pick: the Queue column or the Mini
    /// browse. The pick holds while the Full view shows, so a close or a rail
    /// expand shows it again.
    Pinned {
        view: PinnedView,
        pick: MiniView,
    },
}

impl PinState {
    /// The Queue view on `pick`, the state most pin transitions land on.
    #[must_use]
    pub const fn queue_view(pick: MiniView) -> Self {
        Self::Pinned {
            view: PinnedView::Queue,
            pick,
        }
    }

    /// Whether the window is pinned in the Queue view on `pick`.
    #[must_use]
    pub fn is_queue_view_on(self, pick: MiniView) -> bool {
        self == Self::queue_view(pick)
    }
}

/// The view a pinned window shows: the Queue column alone, or the Queue and
/// Library columns together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinnedView {
    Queue,
    Full,
}

/// The columns a pinned window paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinnedColumns {
    pub queue: bool,
    pub library: bool,
}

/// The columns a pinned window paints for `view` and `pick` (design D2 of
/// `gui-pinned-mini-browse`). The Queue view shows the Queue column alone on
/// the Queue pick, and the Library column in its place on the Library pick.
/// The Full view shows both columns on either pick. `collapsed` is the
/// `panel` section's collapse bit: the rail paints the Queue panel's rail
/// whatever the pick, so the Queue column shows alone. `panel_shows` is the
/// Library panel's presence fact: the Library column needs its content, and
/// with none the Queue column shows alone, as the unpinned window's fallback
/// does.
#[must_use]
pub fn pinned_columns(
    view: PinnedView,
    pick: MiniView,
    collapsed: bool,
    panel_shows: bool,
) -> PinnedColumns {
    if collapsed {
        return PinnedColumns {
            queue: true,
            library: false,
        };
    }
    let (queue, library) = match (view, pick) {
        (PinnedView::Queue, MiniView::Queue) => (true, false),
        (PinnedView::Queue, MiniView::Library) => (false, true),
        (PinnedView::Full, _) => (true, true),
    };
    PinnedColumns {
        queue: queue || !panel_shows,
        library: panel_shows && library,
    }
}

/// Whether the window paints the Mini browse (design D9 of
/// `gui-pinned-mini-browse`): the pinned Queue view on the Library pick, with no
/// covering screen over the panel row. The Mini browse paints the Library panel
/// without its summary panel, and the Library key map does not match the panel's
/// list. `screen_open` is whether a screen takes the panel row: the Playlists or
/// Snapcast screen, or the Settings screen.
#[must_use]
pub fn mini_browse(state: PinState, screen_open: bool) -> bool {
    state.is_queue_view_on(MiniView::Library) && !screen_open
}

/// The view and the pick a pinned window takes after a header press (design D3
/// of `gui-pinned-mini-browse`). In the Queue view every press browses in
/// place: a destination press shows the Library in the Mini browse, except on
/// the destination already browsed, which shows the Queue again; the Playlists
/// icon shows the Queue when its own press closes the screen, and the Library
/// otherwise; the dropdown's Queue row shows the Queue. The Full view closes to
/// the Queue view on a press on its active destination, or on the Playlists
/// icon closing its screen, and keeps the pick; any other press keeps the Full
/// view. `already_active` is the press's own active fact: the destination's, or
/// the Playlists screen's.
#[must_use]
pub fn pinned_header_press(
    view: PinnedView,
    pick: MiniView,
    press: HeaderPress,
    already_active: bool,
) -> (PinnedView, MiniView) {
    match (view, press) {
        (PinnedView::Queue, HeaderPress::Destination(_)) => (
            PinnedView::Queue,
            if already_active && pick == MiniView::Library {
                MiniView::Queue
            } else {
                MiniView::Library
            },
        ),
        (PinnedView::Queue, HeaderPress::Playlists { screen_shows }) => (
            PinnedView::Queue,
            if screen_shows {
                MiniView::Queue
            } else {
                MiniView::Library
            },
        ),
        (PinnedView::Full, HeaderPress::Destination(_)) => (closed_view(already_active), pick),
        (PinnedView::Full, HeaderPress::Playlists { screen_shows }) => {
            (closed_view(screen_shows), pick)
        }
        // The Queue row shows the Queue. It cannot come from the Full view,
        // which is never Mini, but the arm answers with what the row means
        // anyway.
        (PinnedView::Queue | PinnedView::Full, HeaderPress::Queue) => {
            (PinnedView::Queue, MiniView::Queue)
        }
    }
}

/// The view the Full view takes on a press whose own control is active: the
/// Queue view when the press closes it, and the Full view otherwise.
fn closed_view(active: bool) -> PinnedView {
    if active {
        PinnedView::Queue
    } else {
        PinnedView::Full
    }
}

/// The state a pinned window takes after an accepted user play (design D5 of
/// `gui-pinned-mini-browse`). A play shows the Queue: the Full view closes to
/// the Queue view and the Mini browse gives way to the Queue column, so both
/// land on the Queue view's Queue pick. The Queue view already on the Queue
/// pick writes nothing, and so does an unpinned window. `played` is whether the
/// `panel` section's `user_play_epoch` moved in the batch.
#[must_use]
pub fn pinned_play_view(state: PinState, played: bool) -> Option<PinState> {
    match state {
        PinState::Pinned {
            view: PinnedView::Full,
            ..
        }
        | PinState::Pinned {
            pick: MiniView::Library,
            ..
        } => played.then_some(PinState::queue_view(MiniView::Queue)),
        PinState::Pinned {
            view: PinnedView::Queue,
            pick: MiniView::Queue,
        }
        | PinState::Unpinned => None,
    }
}

/// The state a pinned window takes when the panel's collapse turns on (design
/// D6 of `gui-pinned-mini-browse`). The Full view takes the Queue view first,
/// so the rail paints beside the Queue alone, and keeps its pick. The Queue
/// view writes nothing, and so does an expand. `collapsed_before` and
/// `collapsed_after` are the `panel` section's `collapsed` bit around the
/// batch's write, so every collapse route counts.
#[must_use]
pub fn pinned_collapse_view(
    state: PinState,
    collapsed_before: bool,
    collapsed_after: bool,
) -> Option<PinState> {
    queue_view_keeping_pick(state, !collapsed_before && collapsed_after)
}

/// The state a pinned window takes after a focus loss (design D6 of
/// `gui-pinned-mini-browse`). The Full view takes the Queue view, keeping its
/// pick, on a loss the re-dock guard did not cause; the Queue view and a
/// guarded loss write nothing.
#[must_use]
pub fn pinned_focus_loss_view(state: PinState, guarded: bool) -> Option<PinState> {
    queue_view_keeping_pick(state, !guarded)
}

/// The Queue view, keeping `state`'s pick, when a pinned window shows the Full
/// view and `when` holds.
fn queue_view_keeping_pick(state: PinState, when: bool) -> Option<PinState> {
    match state {
        PinState::Pinned {
            view: PinnedView::Full,
            pick,
        } if when => Some(PinState::queue_view(pick)),
        _ => None,
    }
}

/// The window's answer to a toggle the core forwarded (`gui-pin-window` design
/// D12). A pinned window with a host calls the host's toggle and returns its
/// answer. `None` means the window ignores the toggle: it is unpinned, or no
/// host is present.
#[must_use]
pub fn toggle_pinned_window(
    state: PinState,
    host: Option<&PinAvailability>,
) -> Option<Result<(), PanelError>> {
    match (state, host) {
        (PinState::Pinned { .. }, Some(PinAvailability::Available(panel))) => Some(panel.toggle()),
        _ => None,
    }
}

/// The width of the Queue view: the Queue column's painted width, computed
/// from the stored dragged width rather than the clamped `panel_widths` value,
/// so the pinned window can grow past the container it sits in. The rail
/// width holds while the collapse toggle is on.
#[must_use]
pub fn queue_view_width(toggles: &GuiPanelToggles, dragged: &DraggedWidths) -> f32 {
    queue_column_width(toggles, expanded_queue_width(dragged))
}

/// The narrowest width the Full view takes (design D6): the expanded Queue
/// width plus the Library's Mini threshold. It is the low clamp of
/// `full_view_width`, so an output narrower than it does not lower it.
#[must_use]
pub fn full_view_minimum(dragged: &DraggedWidths) -> f32 {
    expanded_queue_width(dragged) + LIBRARY_MINI_MAX_WIDTH_PX
}

/// The width of the Full view (design D6). A saved Full view width wins; the
/// default is the expanded Queue width plus the Library's wide threshold. The
/// result stays at least the expanded Queue width plus the Library's Mini
/// threshold, and at most the host output width minus the horizontal
/// gutters. The host bound wins when the two conflict on a narrow output.
/// Without a known output size, no upper bound applies.
#[must_use]
pub fn full_view_width(
    saved: Option<f32>,
    dragged: &DraggedWidths,
    output: Option<(u32, u32)>,
    gutters: Gutters,
) -> f32 {
    let expanded = expanded_queue_width(dragged);
    let wanted = saved.unwrap_or(expanded + LIBRARY_WIDE_MIN_WIDTH_PX);
    let clamped = wanted.max(full_view_minimum(dragged));
    match output {
        Some((width, _)) => clamped.min(output_ceiling(width, gutters)),
        None => clamped,
    }
}

/// The reserve mode a pinned request uses (design D6). With `[panel] reserve`
/// on, the Queue view pushes its width and the Full view covers so the strip
/// the Queue view reserved stays put. With `reserve` off, both views use
/// `Reserve::None` so the panel draws over tiled windows and releases any
/// strip an earlier push held.
#[must_use]
pub fn pinned_reserve(view: PinnedView, reserve: bool) -> Reserve {
    match (view, reserve) {
        (PinnedView::Queue, true) => Reserve::Push,
        (PinnedView::Full, true) => Reserve::Cover,
        (_, false) => Reserve::None,
    }
}

/// The tween length a pinned request uses (design D6). A left dock snaps, so
/// the Queue column stays put while the Library appears or leaves. A right
/// dock keeps the panel's default tween.
#[must_use]
pub fn pinned_tween(edge: Edge) -> Option<u32> {
    match edge {
        Edge::Left => Some(0),
        Edge::Right => None,
    }
}

/// The expanded Queue width: the stored dragged width, or the canvas default.
/// It ignores the collapse toggle, so the Full view keeps its size across a
/// collapse.
fn expanded_queue_width(dragged: &DraggedWidths) -> f32 {
    dragged.queue.unwrap_or(QUEUE_PANEL_WIDTH_PX)
}

/// The widest a panel may be on an output of `width` logical pixels, after
/// the horizontal gutters.
fn output_ceiling(width: u32, gutters: Gutters) -> f32 {
    let output = num_traits::cast::<u32, f32>(width).unwrap_or(0.0);
    let gap = gutter_px(gutters.left) + gutter_px(gutters.right);
    output - gap
}

fn gutter_px(value: i32) -> f32 {
    value.to_f32().unwrap_or(0.0)
}
