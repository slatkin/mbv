//! The window root's list drag (`gui-native-drag-and-drop` design D2, D7): the
//! one capture site, the handlers that drive the window's list drag session, and
//! the cursor a started drag shows.
//!
//! A source list can unmount during a drag — a Hero overlay that closes, a
//! destination refresh, a Workspace a new pick replaces — and a capture on a
//! removed node is lost with it. The root never unmounts, so the drag captures
//! the pointer here, at the motion that crosses the threshold. Before the
//! capture, the motion bubbles from the row to the root, so the root sees the
//! crossing motion.
//!
//! The root drives only the drag the session holds (design D1): the scrubber
//! arms the window's gesture directly and drives it from its own element, so the
//! root leaves that drag alone. The activity report every pointer event makes
//! stays in [`pointer`](super::pointer); these handlers add the drag on top.

use dioxus_html::input_data::MouseButton;
use dioxus_native::prelude::*;

use crate::window::clock::FiredTimers;
use crate::window::components::gesture::{DragGesture, DragPoint};
use crate::window::components::list_drag::{DragKind, ListDragSession};

/// Whether the armed drag is the session's: a source level armed it through
/// the session, and no drop, cancel, or release has ended it. The scrubber
/// arms the window's one gesture directly, so the root drives no drag that this
/// session does not hold.
fn drives(gesture: &DragGesture, session: &ListDragSession) -> bool {
    gesture.armed() && session.armed()
}

/// The cursor a started list drag shows (design D7): `grabbing` over a
/// `Reorder` target, `copy` over the target an `Enqueue` drag lands on, and
/// `no-drop` while the pointer names no target. A drag that has not started
/// shows none, so a press that stays a click keeps the control's own cursor.
#[must_use]
pub(super) fn cursor(
    started: bool,
    kind: Option<DragKind>,
    over_target: bool,
) -> Option<&'static str> {
    if !started {
        return None;
    }
    match (kind, over_target) {
        (Some(DragKind::Reorder), true) => Some("grabbing"),
        (Some(DragKind::Enqueue), true) => Some("copy"),
        _ => Some("no-drop"),
    }
}

/// The root's inline `style` for the cursor (design D7): the started drag's
/// cursor, and no declaration while no drag has started. The capture target's
/// cursor applies wherever the pointer is, so the root's style is the one the
/// window shows for the whole drag.
#[must_use]
pub(super) fn cursor_style(started: bool, kind: Option<DragKind>, over_target: bool) -> String {
    cursor(started, kind, over_target).map_or_else(String::new, |value| format!("cursor: {value};"))
}

/// The root's `onpointermove`: start the drag once the pointer is past the
/// threshold — capturing the pointer here, on the element that sees the
/// crossing motion — then report the motion to the session. The session's own
/// steps run through the gesture's handlers, so the threshold, the release, and
/// the cancel causes keep one implementation.
pub(super) fn motion(
    mut session: ListDragSession,
    mut gesture: DragGesture,
    mounted: Option<Event<MountedData>>,
    event: &PointerEvent,
) {
    if !drives(&gesture, &session) {
        return;
    }
    // A motion with no primary button held means the release never reached the
    // root (a fast flick out of the window before the drag threshold): the arm
    // is stale, so the root ends it. Without this, the next ordinary hover
    // motion would start a drag with no button held.
    if !event.data.held_buttons().contains(MouseButton::Primary) {
        gesture.cancel();
        session.cancel();
        return;
    }
    let at = DragPoint::from_event(event);
    let starts = gesture.starts_at(at);
    gesture.pointer_move(at);
    if starts && let Some(mounted) = mounted {
        gesture.capture(mounted, event.pointer_id());
    }
}

/// The root's `onpointerup`: the release that ends the drag. A release that ends
/// a started drag reports the session's drop through the gesture; a release off
/// a press that never moved ends the arm and sends nothing.
pub(super) fn release(
    mut session: ListDragSession,
    mut gesture: DragGesture,
    event: &PointerEvent,
) {
    if !drives(&gesture, &session) {
        return;
    }
    let at = DragPoint::from_event(event);
    gesture.pointer_up(at);
    // A started drag's drop already took the payload; a press with no drag
    // behind it leaves the session holding one, so the release clears it.
    session.pointer_up(at);
}

/// The root's `onlostpointercapture`: the capture ended under the drag, so the
/// drag ends with it and nothing is sent.
pub(super) fn lost_capture(mut session: ListDragSession, mut gesture: DragGesture) {
    if !drives(&gesture, &session) {
        return;
    }
    gesture.cancel();
    session.cancel();
}

/// The root's `onclick`: the release that ended a drag raises its click on the
/// capture's target, this root, and the drag's click is not the root's, so the
/// root keeps it from reaching anything behind the release.
pub(super) fn click(gesture: DragGesture, event: &MouseEvent) {
    if gesture.took_release() {
        event.stop_propagation();
    }
}

/// The root's autoscroll effect (design D9): a fired tick of the session's timer
/// steps the list the pointer rests in, moves the insertion position with it, and
/// arms the next tick. The effect reads the armed timer, so the session's arm —
/// a write to its state — re-runs it and subscribes it to the fired timers, and a
/// tick that leaves none armed unsubscribes it. A drag that ends, a pointer that
/// leaves the band, and a target that unmounts all clear the timer, so the effect
/// then reads nothing.
pub(super) fn use_autoscroll(session: ListDragSession) {
    let mut session = session;
    let mut fired = use_hook(consume_context::<FiredTimers>);
    use_effect(move || {
        let Some(timer) = session.autoscroll_timer() else {
            return;
        };
        session.autoscroll(timer, &mut fired);
    });
}

#[cfg(test)]
mod tests;
