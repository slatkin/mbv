//! Tests of the pinned Queue view's pick rules (design D4, D7 of
//! `gui-pinned-mini-browse`; spec `gui-pin-window` "The header browses in
//! place"). The effects that run them need a live window, so the rules
//! themselves are the subject here.

use rstest::rstest;

use super::{ScreensOpen, mini_pick_on_reveal, pick_on_open, screen_close_needed};
use crate::window::app::render::SlotScreen;
use crate::window::app::views::MiniView;
use crate::window::pin::state::{PinState, PinnedView};

/// The Queue view with the Queue showing.
fn queue_view() -> PinState {
    PinState::Pinned {
        view: PinnedView::Queue,
        pick: MiniView::Queue,
    }
}

/// The Full view.
fn full_view() -> PinState {
    PinState::Pinned {
        view: PinnedView::Full,
        pick: MiniView::Queue,
    }
}

/// The facts of a Playlists screen that was already open in the pass before.
fn playlists_open() -> ScreensOpen {
    ScreensOpen {
        playlists: true,
        snapcast: false,
    }
}

/// The facts of a Snapcast screen that was already open in the pass before.
fn snapcast_open() -> ScreensOpen {
    ScreensOpen {
        playlists: false,
        snapcast: true,
    }
}

/// Contract (design D4): the open rule moves the pick on the open transition
/// only, so the second Playlists press closes the screen with the Queue showing.
#[test]
fn only_an_open_transition_counts() {
    let both = ScreensOpen {
        playlists: true,
        snapcast: true,
    };
    assert!(playlists_open().any_opened(ScreensOpen::default()));
    assert!(snapcast_open().any_opened(ScreensOpen::default()));
    assert!(!both.any_opened(both));
}

/// Contract (design D4, spec `gui-pin-window` "The Playlists icon browses in
/// place"): a screen that opens while the Queue view shows the Queue takes the
/// Library pick, so it shows in the Library slot and the window keeps its
/// width.
#[test]
fn a_screen_opening_takes_the_library_pick() {
    assert_eq!(
        pick_on_open(queue_view(), true),
        Some(PinState::Pinned {
            view: PinnedView::Queue,
            pick: MiniView::Library,
        })
    );
}

/// Contract (design D4): the Full view shows the screen in its own column, so
/// an open leaves its pick alone.
#[test]
fn the_full_view_keeps_its_pick_on_an_open() {
    assert_eq!(pick_on_open(full_view(), true), None);
}

/// Contract (design D4): the Queue view with the Queue pick paints no screen,
/// so an open screen closes there; the Library pick paints it and keeps it.
#[rstest]
#[case::the_queue_pick_closes_the_playlists_screen(
    queue_view(),
    playlists_open(),
    playlists_open(),
    Some(SlotScreen::Playlists)
)]
#[case::the_queue_pick_closes_the_snapcast_screen(
    queue_view(),
    snapcast_open(),
    snapcast_open(),
    Some(SlotScreen::Snapcast)
)]
#[case::the_library_pick_keeps_the_screen(
    PinState::Pinned {
        view: PinnedView::Queue,
        pick: MiniView::Library,
    },
    playlists_open(),
    playlists_open(),
    None
)]
fn the_queue_pick_closes_the_open_screen(
    #[case] state: PinState,
    #[case] screens: ScreensOpen,
    #[case] before: ScreensOpen,
    #[case] expected: Option<SlotScreen>,
) {
    assert_eq!(screen_close_needed(state, screens, before), expected);
}

/// Contract (design D4): a screen that just opened belongs to the open rule,
/// which shows it, so the close rule never fights it — the two effects agree
/// whichever runs first.
#[test]
fn a_screen_that_just_opened_belongs_to_the_open_rule() {
    assert_eq!(
        screen_close_needed(queue_view(), playlists_open(), ScreensOpen::default()),
        None
    );
}

/// Contract (design D4): the Full view shows the screen beside the Queue, so it
/// closes nothing.
#[test]
fn the_full_view_keeps_the_open_screen() {
    assert_eq!(
        screen_close_needed(full_view(), playlists_open(), playlists_open()),
        None
    );
}

/// Contract (design D7): a Find in Library reveal moves the unpinned window's
/// `MiniView` pick, and leaves the signal untouched while pinned, so the pick
/// the window held before the pin returns on unpin (code review of PR 1150,
/// finding 4).
#[rstest]
#[case::the_unpinned_window_takes_the_library_pick(PinState::Unpinned, Some(MiniView::Library))]
#[case::the_pinned_window_leaves_the_mini_pick_alone(queue_view(), None)]
fn a_reveal_moves_the_mini_pick_while_unpinned_only(
    #[case] state: PinState,
    #[case] expected: Option<MiniView>,
) {
    assert_eq!(mini_pick_on_reveal(state, MiniView::Queue), expected);
}
