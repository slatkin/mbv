//! The pin state and the pure width and column rules of the pinned window
//! (design D6). The window-scope `Signal` holds a `PinState`; these functions
//! turn it, with the stored widths and the host's output size, into the
//! columns, the widths, the reserve mode, and the tween the pinned window
//! paints and requests.

use num_traits::ToPrimitive;

use super::host::{Edge, Gutters, Reserve};
use crate::bridge::frame::GuiPanelToggles;
use crate::window::arrangement::{
    LIBRARY_MINI_MAX_WIDTH_PX, LIBRARY_WIDE_MIN_WIDTH_PX, QUEUE_PANEL_WIDTH_PX, queue_column_width,
};
use crate::window::resize::DraggedWidths;

/// Whether the window is pinned, and which view a pinned window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinState {
    Unpinned,
    Pinned { view: PinnedView },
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

/// The columns a pinned window paints for `view` (design D6). `MiniView` and
/// the Playlists screen do not change the pick.
#[must_use]
pub fn pinned_columns(view: PinnedView) -> PinnedColumns {
    PinnedColumns {
        queue: true,
        library: view == PinnedView::Full,
    }
}

/// The view a pinned window takes after a header destination press (design D7
/// *Header*). The Queue view takes the Full view once the destination
/// activates; the Full view takes the Queue view on a press on the already
/// active destination, and keeps the Full view on any other.
#[must_use]
pub fn pinned_destination_view(view: PinnedView, already_active: bool) -> PinnedView {
    match (view, already_active) {
        (PinnedView::Queue, _) | (PinnedView::Full, false) => PinnedView::Full,
        (PinnedView::Full, true) => PinnedView::Queue,
    }
}

/// The view a pinned window takes after a Playlists icon press (design D7
/// *Playlists*). The Queue view opens or toggles the screen and takes the Full
/// view. The Full view takes the Queue view when the press closes a shown
/// screen, and keeps the Full view when it opens one. `screen_shows` is the
/// screen's state before the press.
#[must_use]
pub fn pinned_playlists_view(view: PinnedView, screen_shows: bool) -> PinnedView {
    match (view, screen_shows) {
        (PinnedView::Queue, _) | (PinnedView::Full, false) => PinnedView::Full,
        (PinnedView::Full, true) => PinnedView::Queue,
    }
}

/// The view a pinned window takes after an accepted user play (design D7
/// *Play*). The Full view takes the Queue view; the Queue view writes nothing.
/// `played` is whether the `panel` section's `user_play_epoch` moved in the
/// batch. An unpinned window writes nothing.
#[must_use]
pub fn pinned_play_view(state: PinState, played: bool) -> Option<PinnedView> {
    match (state, played) {
        (
            PinState::Pinned {
                view: PinnedView::Full,
            },
            true,
        ) => Some(PinnedView::Queue),
        _ => None,
    }
}

/// The view a pinned window takes when the panel's collapse turns on (design D7
/// *Rail*). The Full view takes the Queue view first, so the rail paints beside
/// the Queue alone. The Queue view writes nothing, and so does an expand.
/// `collapsed_before` and `collapsed_after` are the `panel` section's
/// `collapsed` bit around the batch's write, so every collapse route counts.
#[must_use]
pub fn pinned_collapse_view(
    state: PinState,
    collapsed_before: bool,
    collapsed_after: bool,
) -> Option<PinnedView> {
    match (state, collapsed_before, collapsed_after) {
        (
            PinState::Pinned {
                view: PinnedView::Full,
            },
            false,
            true,
        ) => Some(PinnedView::Queue),
        _ => None,
    }
}

/// The view a pinned window takes after a focus loss (design D7 *Drawer*). The
/// Full view takes the Queue view on a loss the re-dock guard did not cause;
/// the Queue view and a guarded loss write nothing.
#[must_use]
pub fn pinned_focus_loss_view(state: PinState, guarded: bool) -> Option<PinnedView> {
    match (state, guarded) {
        (
            PinState::Pinned {
                view: PinnedView::Full,
            },
            false,
        ) => Some(PinnedView::Queue),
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
    let floor = expanded + LIBRARY_MINI_MAX_WIDTH_PX;
    let wanted = saved.unwrap_or(expanded + LIBRARY_WIDE_MIN_WIDTH_PX);
    let clamped = wanted.max(floor);
    match output {
        Some((width, _)) => clamped.min(output_ceiling(width, gutters)),
        None => clamped,
    }
}

/// The reserve mode a pinned request uses (design D6). The Queue view follows
/// the `[panel]` reserve setting, pushing when it is on and covering when it is
/// off. The Full view always covers, as the TUI does (`collapsed_reserve`).
#[must_use]
pub fn pinned_reserve(view: PinnedView, reserve: bool) -> Reserve {
    match (view, reserve) {
        (PinnedView::Queue, true) => Reserve::Push,
        (PinnedView::Queue, false) | (PinnedView::Full, _) => Reserve::Cover,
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
