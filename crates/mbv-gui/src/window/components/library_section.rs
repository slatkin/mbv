//! The Library's section presses (`add-miniview-navigation-rail` design D3): the
//! one path a press on the Queue, a presented destination, or the Playlists
//! screen takes. The Library top bar's Home route, its destination tabs, and the
//! Mini arrangement's destination dropdown press through here today, and the
//! navigation rail presses through the same functions from this change on, so
//! the two lists cannot drift apart while both are mounted. The dropdown's own
//! code goes when the rail's mounts land (row 4.5); these functions stay the one
//! section-press path.
//!
//! A press shows its section and reports it to the root, which shows the Library
//! in place of the Queue while the Mini arrangement holds (design D8). The
//! report carries what the root's answer reads: a destination's position, and
//! the Playlists screen's state before the press. No function here opens a menu,
//! a panel, or a list beside the section it shows.

use dioxus_native::prelude::*;

use super::library_top_bar::HeaderPress;
use crate::bridge::playlists::GuiPlaylistsCommand;
use crate::window::library::state::LibraryState;

/// Show the Queue column. A destination press would open the destination over
/// the Playlists screen, so this press closes the screen first (a close with the
/// screen shut changes nothing). The root hears the press with no fact of its
/// own, because the Queue column is one fact.
pub(in crate::window::components) fn open_queue(
    library: &LibraryState,
    on_destination_opened: Option<Callback<HeaderPress>>,
) {
    library.link.playlists(GuiPlaylistsCommand::Close);
    if let Some(on_destination_opened) = on_destination_opened {
        on_destination_opened.call(HeaderPress::Queue);
    }
}

/// Open the destination tab at `position`: the Home route opens position 0. The
/// command follows a close of the Playlists screen, which a destination opens
/// over, and the window's own report carries the pressed position (design D8).
pub(in crate::window::components) fn open_destination(
    library: &LibraryState,
    position: usize,
    on_destination_opened: Option<Callback<HeaderPress>>,
) {
    library.link.playlists(GuiPlaylistsCommand::Close);
    library.open_destination(position);
    if let Some(on_destination_opened) = on_destination_opened {
        on_destination_opened.call(HeaderPress::Destination(position));
    }
}

/// Open the Playlists screen, and close it while it shows — the
/// `playlists_open` action's toggle: the top bar's icon beside Home is the
/// screen's route. `screen_shows` is the state before the press, so the root
/// hears the screen's state as it was.
pub(in crate::window::components) fn open_playlists(
    library: &LibraryState,
    screen_shows: bool,
    on_destination_opened: Option<Callback<HeaderPress>>,
) {
    library.link.playlists(GuiPlaylistsCommand::Toggle);
    if let Some(on_destination_opened) = on_destination_opened {
        on_destination_opened.call(HeaderPress::Playlists { screen_shows });
    }
}
