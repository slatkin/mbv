//! The window root's pointer forwarding (D4 of `add-tauri-gui-client`, D9 of
//! `gui-component-architecture`): the press, release, motion, wheel, cancel,
//! and leave handlers of the root element. Each hands the window's own gesture
//! stores their event first and then reports the pointer activity the core's
//! prefix disarm reads, in that order — the order the former client `window`
//! listeners kept.

use dioxus_native::prelude::*;

use crate::window::channel::CoreLink;
use crate::window::components::gesture::{DragGesture, DragPoint};
use crate::window::components::panel::DividerDrag;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;

/// A press on the root (design D9, D7, D8, D15): it begins a new gesture, and
/// it closes every pointer-anchored surface the press landed outside of.
pub(super) fn press(
    gesture: &mut DragGesture,
    library: &LibraryState,
    lists: &ListStates,
    anchor: MenuAnchor,
    link: &CoreLink,
) {
    // A press begins a new gesture: the release the last drag took can no
    // longer claim a click (design D9).
    gesture.pointer_down();
    // A press outside the collection dropdown closes it and clears its filter
    // text, a press outside the view popover or the season dropdown closes it,
    // and a press outside the collapsed Search control's panel closes it,
    // wherever in the window the press lands (gui-collection-dropdown design
    // D7, D8; gtds design D15; user request 2026-11-19). The control's own
    // surface stops the root's handler, so a press inside acts on the control.
    // The close changes no pointer fact, so the press still reaches the core.
    library.close_popovers();
    // The neutral header dropdowns keep their open fact in the list map, so the
    // same press closes the one that is open and clears its filter text. The
    // dropdown's own surface stops the root's handler, so a press on it acts on
    // it.
    lists.close_choices();
    // A press anywhere closes the pointer-anchored menu: the press that opens
    // one is its row's own context press, which runs after this handler.
    anchor.close();
    // A press no control claimed lands outside every painted target: the core
    // disarms prefix mode and closes an open overlay, as the point path's
    // outside press did. A control's own press stops the root's handler, so a
    // press inside reaches the core as that control's act instead.
    link.outside_press();
}

/// A release on the root (design D9): a divider drag ends on the same release
/// the core receives, as the window's `window` listener did, and the one drag
/// gesture drops wherever in the window the pointer is.
pub(super) fn up(
    divider: &mut DividerDrag,
    gesture: &mut DragGesture,
    link: &CoreLink,
    event: &PointerEvent,
) {
    divider.end();
    let coordinates = event.data.client_coordinates();
    gesture.pointer_up(DragPoint::from_client(coordinates.x, coordinates.y));
    link.pointer_activity();
}

/// Motion over the root (design D9): a divider drag's moves report through the
/// drag's callback before the move forwards to the core, as the former client
/// `window` listener and the root's forwarder both did. The drag gesture reads
/// the same motion: Blitz has no pointer capture, so a drag that leaves its row
/// still reaches the root by bubbling.
pub(super) fn moved(
    gesture: &mut DragGesture,
    divider: &DividerDrag,
    link: &CoreLink,
    event: &PointerEvent,
) {
    let coordinates = event.data.client_coordinates();
    gesture.pointer_move(DragPoint::from_client(coordinates.x, coordinates.y));
    divider.pointer_move(coordinates.x);
    link.pointer_activity();
}

/// A wheel over the root: the wheel scrolls natively, since the panels scroll
/// their own boxes in CSS pixels, so the window reports only the pointer
/// activity the core's prefix disarm reads.
pub(super) fn wheel(link: &CoreLink) {
    link.pointer_activity();
}

/// A cancelled pointer on the root: the cancelled gesture drops the divider's
/// drag and the drag gesture's too.
pub(super) fn cancel(divider: &mut DividerDrag, gesture: &mut DragGesture, link: &CoreLink) {
    divider.end();
    gesture.cancel();
    link.pointer_activity();
}

/// The pointer leaving the window: the drag gesture ends with no effect, as it
/// does today (design D9).
pub(super) fn leave(gesture: &mut DragGesture, link: &CoreLink) {
    gesture.pointer_leave();
    link.pointer_activity();
}
