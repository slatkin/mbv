//! The projection an Emby library paints, resolved once per section build or
//! act. Each site matches on the result rather than re-asking which of the
//! feed tree, the Movies grouped tree, or the flat list the library shows.

use mbv_client_core::App;

use super::movies_projection::{GuiMoviesViewMode, is_movies_library, movies_view_mode};
use crate::gui_core::GuiClientState;

/// What an Emby library paints in its Library panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::gui_core::gui_library) enum LibraryPresentation {
    /// The plain flat list.
    Flat,
    /// The feed-view `homevideos` group tree (change `homevideos-grouped-tree-view`).
    FeedTree,
    /// The Movies grouped tree (change `movies-grouped-tree-view` design D2).
    MoviesTree,
    /// A Movies library whose view switch shows the flat list.
    MoviesFlat,
}

/// Resolve what `lib_idx` paints. The feed check comes first, as a feed-view
/// library is never a Movies library; the view-mode lookup runs only for a
/// Movies library.
pub(in crate::gui_core::gui_library) fn library_presentation(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> LibraryPresentation {
    if app.is_feed_home_video_library(lib_idx) {
        LibraryPresentation::FeedTree
    } else if !is_movies_library(app, lib_idx) {
        LibraryPresentation::Flat
    } else if movies_view_mode(app, gui, lib_idx) == GuiMoviesViewMode::Grouped {
        LibraryPresentation::MoviesTree
    } else {
        LibraryPresentation::MoviesFlat
    }
}
