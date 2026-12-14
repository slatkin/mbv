//! The GUI Library's own played-state copies (the favourites design D4
//! model): the mark-write landing flips them by id, so a row the mark just
//! changed repaints without waiting for the destination's next refetch. The
//! App's held copies the core helper flips; this is the GUI's own state.

use mbv_emby_model::EmbyItem;

use super::GuiEmbyRootItems;
use super::GuiSectionRequest;
use crate::gui_core::gui_client_state::GuiClientState;

/// Set `played` and clear the resume position on the GUI's own copies of
/// `item_id`: the plain and aggregate root lists, the Shows New section, and
/// the Favourites lists. The server clears the resume position on both a
/// played and an unplayed mark, so the pair is `(played, 0)` either way — a
/// row's derivation shows `Played`, never a stale `Active` resume state. No
/// refetch joins the flip: a played mark never changes a list's membership.
pub(crate) fn apply_played_change(gui: &mut GuiClientState, item_id: &str, played: bool) {
    let flip = |items: &mut [EmbyItem]| {
        for item in items {
            if item.id == item_id {
                item.played = played;
                item.playback_position_ticks = 0;
            }
        }
    };
    for roots in gui.emby_roots.values_mut() {
        if let GuiEmbyRootItems::Loaded(items) = roots {
            flip(items);
        }
    }
    for request in gui.shows_new.values_mut() {
        if let GuiSectionRequest::Landed(items) = request {
            flip(items);
        }
    }
    for request in gui.favourites.values_mut() {
        if let GuiSectionRequest::Landed(items) = request {
            flip(items);
        }
    }
}
