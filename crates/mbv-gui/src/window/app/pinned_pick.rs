//! The pinned Queue view's pick effects (design D4, D7 of
//! `gui-pinned-mini-browse`): the screens that open into and close out of the
//! Library slot, and the Find in Library reveal. The root calls
//! [`use_pinned_pick_effects`]; the decisions are the pure functions beside it,
//! which the tests read without a window.
//!
//! Two rules keep the effects from fighting. The open rule moves the pick only
//! on the open transition, so a screen that stays open moves nothing and the
//! second Playlists press closes it with the Queue showing. The close rule
//! fires only while the Queue pick holds, and a press under that pick takes the
//! Library pick (design D3) before it sends its `Toggle`, so a screen the user
//! opens is never the screen the close rule closes.

use dioxus_native::prelude::*;

use crate::bridge::playlists::GuiPlaylistsCommand;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::app::render::SlotScreen;
use crate::window::app::views::MiniView;
use crate::window::channel::CoreLink;
use crate::window::pin::state::{PinState, PinnedView};
use crate::window::sections::Sections;

/// The screens that take the Library slot, as one pass reads them (design D4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ScreensOpen {
    playlists: bool,
    snapcast: bool,
}

impl ScreensOpen {
    /// Whether a screen opened since `before`: only that transition moves the
    /// pick.
    fn any_opened(self, before: Self) -> bool {
        (self.playlists && !before.playlists) || (self.snapcast && !before.snapcast)
    }
}

/// The pin state a screen's open leaves (design D4): while the Queue view
/// shows, the screen takes the Library slot, so the view takes the Library
/// pick. The Full view shows the screen in its own column already, and an
/// unpinned window shows it through `painted_view`, so neither moves.
#[must_use]
fn pick_on_open(state: PinState, opened: bool) -> Option<PinState> {
    match state {
        PinState::Pinned {
            view: PinnedView::Queue,
            pick: MiniView::Queue,
        } if opened => Some(PinState::Pinned {
            view: PinnedView::Queue,
            pick: MiniView::Library,
        }),
        _ => None,
    }
}

/// The screen the pinned window closes this pass (design D4): the Queue view
/// with the Queue pick paints no screen, so a screen that shows there stays
/// hidden, the header still marks it active, and its next press would close it
/// invisibly. The Library pick paints the screen, and the Full view keeps it.
/// A screen that just opened belongs to [`pick_on_open`], which shows it, so
/// the close rule leaves it alone here: the two effects agree whichever runs
/// first.
#[must_use]
fn screen_close_needed(
    state: PinState,
    screens: ScreensOpen,
    before: ScreensOpen,
) -> Option<SlotScreen> {
    if screens.any_opened(before) {
        return None;
    }
    match state {
        PinState::Pinned {
            view: PinnedView::Queue,
            pick: MiniView::Queue,
        } => {
            if screens.playlists {
                Some(SlotScreen::Playlists)
            } else if screens.snapcast {
                Some(SlotScreen::Snapcast)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Mount the pinned Queue view's pick effects (design D4, D7).
pub(super) fn use_pinned_pick_effects(
    sections: &Sections,
    pin_state: Signal<PinState>,
    mini_view: Signal<MiniView>,
    link: CoreLink,
) {
    // Find in Library browses in place (design D7): the Queue view takes the
    // Library pick, so the destination's list shows in the Mini browse instead
    // of the Full view opening. A pinned Full view already shows the Library,
    // and the unpinned window keeps its own `MiniView` rule.
    let mut last_reveal_panel = use_signal(|| 0u64);
    let reveal_library = sections.library;
    let mut reveal_pin = pin_state;
    let mut reveal_mini = mini_view;
    use_effect(move || {
        let Some(next) = reveal_library
            .read()
            .as_deref()
            .map(|section| section.reveal_panel)
        else {
            return;
        };
        if next <= *last_reveal_panel.peek() {
            return;
        }
        last_reveal_panel.set(next);
        if let PinState::Pinned {
            view: PinnedView::Queue,
            pick: MiniView::Queue,
        } = reveal_pin.cloned()
        {
            reveal_pin.set(PinState::Pinned {
                view: PinnedView::Queue,
                pick: MiniView::Library,
            });
        }
        if *reveal_mini.peek() == MiniView::Queue {
            reveal_mini.set(MiniView::Library);
        }
    });

    // A screen that opens shows in the Library slot (design D4): while the
    // Queue view shows, its open takes the Library pick, so the Playlists icon,
    // the dropdown's Playlists row, and the Snapcast right-click reach it with
    // one rule. Only the open transition counts, so the second Playlists press
    // closes the screen with the Queue showing.
    let mut screens_before = use_signal(ScreensOpen::default);
    let mut open_pin = pin_state;
    let open_playlists = sections.playlists;
    let open_snapcast = sections.snapcast;
    use_effect(move || {
        let now = ScreensOpen {
            playlists: open_playlists.read().is_some(),
            snapcast: open_snapcast.read().screen_open,
        };
        let before = *screens_before.peek();
        if now == before {
            return;
        }
        screens_before.set(now);
        if let Some(next) = pick_on_open(open_pin.cloned(), now.any_opened(before)) {
            open_pin.set(next);
        }
    });

    // A screen the Queue pick hides closes (design D4): the Queue view paints
    // the Queue column alone, so the screen would stay open and unpainted. One
    // effect on the pin state and the screens' open facts covers the Queue row,
    // a play, and each close of the Full view.
    let close_pin = pin_state;
    let close_before = screens_before;
    let close_playlists = sections.playlists;
    let close_snapcast = sections.snapcast;
    use_effect(move || {
        let now = ScreensOpen {
            playlists: close_playlists.read().is_some(),
            snapcast: close_snapcast.read().screen_open,
        };
        let screen = screen_close_needed(close_pin.cloned(), now, *close_before.peek());
        match screen {
            Some(SlotScreen::Playlists) => link.playlists(GuiPlaylistsCommand::Close),
            // The Snapcast screen has no `Close` of its own: its `Toggle` opens
            // and closes, and this effect reads the open fact, so it closes.
            Some(SlotScreen::Snapcast) => link.snapcast(GuiSnapcastCommand::Toggle),
            None => {}
        }
    });
}

#[cfg(test)]
mod tests;
