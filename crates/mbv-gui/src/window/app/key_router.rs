//! The window content's key router (D8, tasks 6.2 and 8.1): the one router the
//! root's keydown installs, built from the handles the root holds and over the
//! window's screen gates and the Library panel's key steps. It sits beside the
//! root because it is the composition itself; the steps it runs stay in their
//! own modules.

use dioxus_native::prelude::*;

use crate::bridge::keys::DomKey;
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::components::snapcast::SnapcastControls;
use crate::window::input::KeyOutcome;
use crate::window::library::keys::{core_target, route_library_key};
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::pointer_target::PointerTarget;
use crate::window::screen_gate::route_screen_key;
use crate::window::sections::Sections;
use crate::window::settings::state::SettingsState;

/// The window content's key router (D8, tasks 6.2 and 8.1): the Settings
/// steps and the Library steps answer a keydown before the forwarder sends
/// the key to the core, in that order — the window's screen gates run first
/// ([`route_screen_key`]: the Settings and Playlists screens paint in place of
/// the panels while their frame section is present, so their steps run first).
/// The router owns its section stores and interaction stores, so the
/// handler's `move` closure can hand the trait object up; the routing steps
/// read the sections through `peek`, so a keydown copies none of their
/// values. The arrangement is the frame's own value — the one the Library
/// panel paints (design D4) — so the keys close the Narrow Hero overlay on
/// the fact the panel shows. The pointer target (design D1 of
/// `gui-pointer-target-interaction`) is read at key time through `peek`: no
/// component subscribes to it, so a hover change re-renders nothing.
pub(super) fn window_key_router(
    library: LibraryState,
    settings: SettingsState,
    snapcast: SnapcastControls,
    sections: Sections,
    lists: ListStates,
    link: CoreLink,
    menu_anchor: MenuAnchor,
    arrangement: GuiArrangement,
    mini_browse: bool,
    pointer_target: Signal<PointerTarget>,
) -> impl Fn(&DomKey) -> KeyOutcome + 'static {
    move |key| {
        let pointer = pointer_target.peek();
        if let Some(outcome) = route_screen_key(
            key,
            &sections,
            &library,
            Some(&settings),
            Some(&snapcast),
            &lists,
            menu_anchor,
            arrangement,
            core_target(&pointer),
        ) {
            return outcome;
        }
        route_library_key(
            key,
            Some(&sections),
            &library,
            &lists,
            &link,
            menu_anchor,
            arrangement,
            mini_browse,
            &pointer,
        )
    }
}
