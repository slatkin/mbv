//! The window root's pointer forwarding (D4 of `add-tauri-gui-client`, D9 of
//! `gui-component-architecture`): the press handler that begins a gesture and
//! closes the pointer-anchored surfaces, and the one activity report the other
//! pointer events make. The root's own drag handlers sit beside this module
//! ([`drag`](super::drag), design D2 of `gui-native-drag-and-drop`): the list drag
//! belongs to the root, which captures the pointer for it, and every other drag
//! belongs to the element that captured the pointer, which receives the motion,
//! the release, and the lost capture itself.

use crate::window::channel::CoreLink;
use crate::window::components::gesture::DragGesture;
use crate::window::components::list_drag::ListDragSession;
use crate::window::components::snapcast::SnapcastControls;
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;

/// A press on the root (design D9, D7, D8, D15): it begins a new gesture, and
/// it closes every pointer-anchored surface the press landed outside of.
pub(super) fn press(
    gesture: &mut DragGesture,
    session: ListDragSession,
    lists: &ListStates,
    anchor: MenuAnchor,
    snapcast: &SnapcastControls,
    library: &LibraryState,
    link: &CoreLink,
) {
    // A press begins a new gesture: the release the last drag took can no
    // longer claim a click (design D9).
    gesture.pointer_down();
    // A press that lands while the list drag holds the pointer cancels that drag
    // (`gui-native-drag-and-drop` design D1, D2): the press is a new gesture, and
    // the drag it interrupts has no effect. A press on a row arms the next drag
    // before this handler runs, and arming captures nothing, so this cancels only
    // a drag already under way.
    let mut session = session;
    if gesture.captured() && session.armed() {
        // A started drag holds the capture, so the press ends it. An arm that
        // never started holds none: the capture belongs to another drag (the
        // scrubber captures on its own press), so the press retires the stale
        // arm and leaves that drag alone.
        if gesture.started() {
            gesture.cancel();
        }
        session.cancel();
    }
    // A press outside the collection dropdown closes it and clears its filter
    // text, a press outside the view popover closes it,
    // wherever in the window the press lands (gui-collection-dropdown design
    // D7, D8; gtds design D15). The neutral header dropdowns keep their open
    // fact in the list map, so the same press closes the one that is open and
    // clears its filter text; the dropdown's own surface stops the root's
    // handler, so a press on it acts on it. The Search control's expansion is
    // no popover, so an outside press leaves it as it is (user request
    // 2026-11-30) — only the scope menu it opens closes below — and the close
    // changes no pointer fact: the press still reaches the core.
    lists.close_choices();
    // The Search control's scope menu is a popover of its own: a press outside
    // it closes the menu, and collapses the combo when the field is empty and
    // holds no keyboard (change `expand-global-search-services` design D5).
    // The trigger's own press stops this handler, so the press that opens the
    // menu never closes it.
    library.close_search_scope_menu();
    // The top bar's "+N" menu closes on a press outside it. Its button stops
    // this handler, so the press that opens the menu never closes it.
    library.close_tabs_menu();
    // A press anywhere closes the pointer-anchored menu: the press that opens
    // one is its row's own context press, which runs after this handler.
    anchor.close();
    // The Snapcast screen's row menu and stream pick close on the same press
    // wherever in the window it lands — the sidebar and the other Settings
    // cards included (user request 2026-12-03). The cards' own surface stops
    // this handler, so a press inside one keeps it open.
    snapcast.close_open_cards();
    // A press no control claimed lands outside every painted target: the core
    // disarms prefix mode and closes an open overlay, as the point path's
    // outside press did. A control's own press stops the root's handler, so a
    // press inside reaches the core as that control's act instead.
    link.outside_press();
}

/// The pointer's activity over the root, in any of its pointer events: a
/// motion, a release, the wheel, a cancelled pointer, or the pointer leaving
/// the window. The core's prefix disarm reads it. The report says nothing about
/// a drag under way: its capture keeps the drag receiving the pointer wherever
/// the pointer goes, so a pointer that leaves the window leaves the drag alive.
pub(super) fn activity(link: &CoreLink) {
    link.pointer_activity();
}
