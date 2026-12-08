//! `Msg` and its request payloads (design D4).
//!
//! `Msg` carries cross-authority requests. Local state changes mutate the
//! component in `on`/`update`; a component may additionally return the
//! framework-local `TerminalObserverEvent::MouseClaimed` marker when a mouse
//! event was consumed after such a mutation. Request payloads are placeholder scaffolds
//! filled in as each surface converts (see per-type TODOs).
//!
//! Task 8.3 split the per-family request/intent enums into submodules so
//! this file stays below the 800-line cap. Re-exports preserve the
//! `crate::TypeName` import path used throughout the
//! codebase; nothing else had to change.

use crate::key::KeyEvent as NeutralKeyEvent;

mod component_id;
mod hit_regions;
mod home;
mod intents;
mod key;
mod playback;
mod pointer;
mod queue;
mod selection;
mod service;
mod shell;
mod tv_tree_target;
mod user_event;

#[doc(inline)]
pub use self::component_id::{ComponentId, ModalId, OverlayId, PopupId};
#[doc(inline)]
pub use self::hit_regions::TvHit;
#[doc(inline)]
pub use self::home::HomeRequest;
#[doc(inline)]
pub use self::intents::{
    AlbumCursorKind, AudiobookshelfBookIntent, AudiobookshelfBookMove, BookChapterTarget,
    ConfirmIntent, ContextMenuIntent, DaemonLostIntent, FeedsManageIntent, MusicTreeAction,
    PlaylistsTarget, PodcastEpisodeIntent, PodcastEpisodeTarget, SavePlaylistIntent,
    SettingsIntent, TwitchUrlIntent,
};
#[doc(inline)]
pub use self::key::{Key, KeyEvent, KeyModifiers};
#[doc(inline)]
pub use self::playback::{PlaybackRequest, TrackChipKind};
#[doc(inline)]
pub use self::pointer::{PointerEvent, PointerKind, Position};
#[doc(inline)]
pub use self::queue::{QueueColumnResize, QueueInsertAt, QueueIntent, QueueMove, QueueRequest};
#[doc(inline)]
pub use self::selection::SelectionSummary;
#[doc(inline)]
pub use self::service::ServiceRequest;
#[doc(inline)]
pub use self::shell::ShellRequest;
#[doc(inline)]
pub use self::tv_tree_target::TvTreeTarget;
#[doc(inline)]
pub use self::user_event::UserEvent;

/// Result of handling a key at a leaf component.  The disposition is
/// independent from an optional cross-authority request: local mutations can
/// consume a key without emitting a request.
#[derive(Debug, Clone, PartialEq)]
pub enum LeafKeyResult {
    Unhandled,
    Consumed(Option<Box<Msg>>),
}

#[cfg(test)]
mod leaf_key_tests {
    use super::*;

    #[test]
    fn leaf_disposition_conversion_distinguishes_claims() {
        assert_eq!(LeafKeyResult::Unhandled.into_option(), None);
        assert!(matches!(
            LeafKeyResult::Consumed(None).into_option(),
            Some(Msg::TerminalEvent(TerminalObserverEvent::KeyClaimed))
        ));
        let request = Msg::Shell(Box::new(ShellRequest::LibraryRoutesEnter));
        assert_eq!(
            LeafKeyResult::Consumed(Some(Box::new(request.clone()))).into_option(),
            Some(request)
        );
    }
}

impl LeafKeyResult {
    #[must_use]
    pub fn into_option(self) -> Option<Msg> {
        match self {
            Self::Unhandled => None,
            Self::Consumed(message) => message
                .map(|message| *message)
                .or(Some(Msg::TerminalEvent(TerminalObserverEvent::KeyClaimed))),
        }
    }
}

/// The single `TuiRealm` outbound type, grouping surface output enums (design
/// D4). `Application` requires `Msg: PartialEq`; convenience `Debug`/`Clone`
/// derives aid diagnostics and follow-on message cascades.
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Playback(PlaybackRequest),
    Queue(QueueRequest),
    Service(ServiceRequest),
    Shell(Box<ShellRequest>),
    /// Terminal event observed by the permanent `UiRoot` subscription. The
    /// shell uses this as a redraw signal and the router resolves observed
    /// keyboard events centrally.
    TerminalEvent(TerminalObserverEvent),
}

/// Self-contained payload emitted by the permanent `UiRoot` terminal observer.
/// Otherwise unhandled events are represented without carrying a
/// framework-specific event payload because they only participate in redraw
/// accounting at the shell boundary. Mouse events are no longer observed here:
/// they reach components through `mouse_sub()` subscriptions and are arbitrated
/// by `sync_mouse_subscriptions` before delivery (ADR 0024).
#[derive(Debug, Clone, PartialEq)]
pub enum TerminalObserverEvent {
    Key(NeutralKeyEvent),
    Resize {
        width: u16,
        height: u16,
    },
    FocusGained,
    FocusLost,
    /// A left mouse button press, carried through so the shell can resolve
    /// it against shell-painted chrome (e.g. the tab bar, task 6.5) that has
    /// no mounted component of its own to claim it via `mouse_sub()`. Not a
    /// mouse-fold "claim" (it stays wrapped in `TerminalEvent`), so it never
    /// competes with a mounted component's own claim for the same click.
    MouseClick {
        column: u16,
        row: u16,
    },
    /// A right mouse button press. The shell records the cell as the
    /// context-menu pointer (`Model::menu_pointer`), so a right-click menu
    /// anchors where the user clicked while the core carries no cell (design
    /// D6). Like [`Self::MouseClick`] it is not a mouse-fold claim.
    MouseRightClick {
        column: u16,
        row: u16,
    },
    /// Any other mouse event (move, drag, release, scroll): the shell's
    /// silent prefix-mode disarm signal (change
    /// `add-configurable-keybinds`, design D6, task 6.1). It is a marker,
    /// not a claim — delivery to mouse-subscribed components is unchanged.
    Mouse,
    /// Framework-local redraw marker emitted by the root observer.
    NoOp,
    /// A mounted component consumed a key without emitting a request.
    KeyClaimed,
    /// A mounted component consumed a mouse event after mutating local state.
    /// This is a claim marker, not a shell relay.
    MouseClaimed,
}
