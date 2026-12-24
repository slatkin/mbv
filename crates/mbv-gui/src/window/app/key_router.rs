//! The window content's key router (D8, tasks 6.2 and 8.1): the one router the
//! root's keydown installs, built from the handles the root holds and over the
//! window's screen gates and the Library panel's key steps. It sits beside the
//! root because it is the composition itself; the steps it runs stay in their
//! own modules.

use dioxus_native::prelude::*;

use crate::bridge::keys::DomKey;
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::components::reader::{ReaderKeys, route_reader_key};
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

/// The window's own key-time stores: the panel the pointer names, which a core
/// answer carries (design D1 of `gui-pointer-target-interaction`), and the
/// reader's state, which the reader paints and this router moves while a book is
/// open (design D9 of `add-opds-ebook-reader`). Both are read through `peek`, so a
/// keydown copies none of their values and no component subscribes to them from
/// here.
#[derive(Clone, Copy)]
pub(super) struct KeyStores {
    /// The pointer's zone: the panel a core answer names.
    pub(super) pointer: Signal<PointerTarget>,
    /// The reader's own state: where a book is open, its shape.
    pub(super) reader: Signal<ReaderKeys>,
}

/// The window content's key router (D8, tasks 6.2, 8.1, and 8.3): the window's
/// screen gates answer a keydown first ([`route_screen_key`]: the Settings and
/// Playlists screens and the Snapcast screen paint in place of the panels while
/// their frame section is present, so their steps run first), then the open
/// reader ([`route_reader_key`]), and last the Library steps — so a reader key
/// acts on the reader and never leaks to a Queue or Library shortcut (design D9
/// of `add-opds-ebook-reader`). A key no step named goes to the core.
/// The router owns its section stores and interaction stores, so the
/// handler's `move` closure can hand the trait object up; the routing steps
/// read the sections through `peek`, so a keydown copies none of their
/// values. The arrangement is the frame's own value — the one the Library
/// panel paints (design D4) — so the keys close the Narrow Hero overlay on
/// the fact the panel shows. The pointer target (design D1 of
/// `gui-pointer-target-interaction`) is read at key time through `peek`: no
/// component subscribes to it, so a hover change re-renders nothing. The reader
/// keys are the window's own state too ([`ReaderKeys`]), which the reader
/// paints and this router moves, through `peek` for the same reason.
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
    stores: KeyStores,
) -> impl Fn(&DomKey) -> KeyOutcome + 'static {
    move |key| {
        let pointer = stores.pointer.peek();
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
        // The reader holds the Library panel's slot, so its keys run before the
        // Library panel's steps: a book that is open takes `j`, `[`, `Esc`, and
        // their siblings, and the Queue and Library shortcuts never see them
        // (design D9 of `add-opds-ebook-reader`). The gate is the reader
        // section, the same fact the slot paints the reader from. The key routes
        // on a copy and commits only when it moved the reader, so a key the
        // reader binds nothing to writes nothing and paints nothing.
        let mut keys = stores.reader;
        let mut routing = keys.peek().clone();
        let outcome = route_reader_key(key, sections.reader.peek().is_some(), &mut routing);
        if routing != *keys.peek() {
            *keys.write() = routing;
        }
        if let Some(outcome) = outcome {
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
