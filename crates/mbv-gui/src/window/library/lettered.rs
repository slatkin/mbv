//! The lettered destinations' item half (`gui-tech-debt-simplification` design
//! D4; `gui-component-architecture` task 6.4c): the carried detail, the item a
//! surviving Hero's controls name, and the destination's own play and queue
//! commands.
//!
//! Every lettered destination's list paints through LIBRARY LIST now (tasks
//! 6.4b and 6.4c), so no list body, row model, filter, or scroll helper lives
//! here. A destination keeps this half until HERO BASE takes its Hero (task
//! 8.3), because the surviving Hero reads the carried detail and the
//! destination's commands, and the row painter is the level's.
//!
//! An adapter is a zero-sized type a Hero names as its type parameter. The
//! adapters compare and copy, so a Hero holds one without state, and the
//! commands live on the adapter so no Hero maps a destination id of its own.

use super::state::LibraryState;
use crate::bridge::frame::library::{
    GuiAudiobooksDetail, GuiEmbyDetail, GuiFeedsDetail, GuiLibraryDetail, GuiPodcastsDetail,
};
use crate::window::library::parts::{
    library_audiobooks_detail, library_emby_detail, library_feeds_detail, library_podcasts_detail,
};

/// One lettered destination whose Hero still paints (design D4): the carried
/// detail, the item a Hero's controls name, and the two item commands.
pub trait LetteredItem: Sized + Copy + PartialEq + 'static {
    /// The destination's detail part: the carried selection and its Hero.
    type Detail;

    /// The active destination's detail part, or `None` while another
    /// destination holds the window.
    fn detail(detail: Option<&GuiLibraryDetail>) -> Option<&Self::Detail>;

    /// The row the list paints raised: the core's selected row in `detail`, as
    /// the frame painted it.
    fn selected(detail: &Self::Detail) -> Option<&str>;

    /// Whether the detail part carries a Hero (design D12): the Hero's actions
    /// send only while the frame holds both the selection and a Hero.
    fn hero_present(detail: &Self::Detail) -> bool;

    /// Play the item `item_id` names: the Hero's Play control.
    fn play(state: &LibraryState, item_id: &str);

    /// Add the item `item_id` names to the queue's tail: the Hero's Add to
    /// queue.
    fn queue(state: &LibraryState, item_id: &str);
}

/// The plain Emby-library destination's item adapter (task 6.4b): its list
/// paints through LIBRARY LIST, and its Hero (task 8.3) still reads the detail
/// and the destination's own play and queue commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmbyList;

impl LetteredItem for EmbyList {
    type Detail = GuiEmbyDetail;

    fn detail(detail: Option<&GuiLibraryDetail>) -> Option<&Self::Detail> {
        library_emby_detail(detail)
    }

    fn selected(detail: &Self::Detail) -> Option<&str> {
        detail.selected.as_deref()
    }

    fn hero_present(detail: &Self::Detail) -> bool {
        detail.hero.is_some()
    }

    fn play(state: &LibraryState, item_id: &str) {
        state.play_emby_row(item_id);
    }

    fn queue(state: &LibraryState, item_id: &str) {
        state.queue_emby_row(item_id);
    }
}

/// The Audiobooks destination's item adapter (task 6.4b): its list paints
/// through LIBRARY LIST, and its Hero (task 8.3) still reads the detail and the
/// destination's play and queue commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudiobooksList;

impl LetteredItem for AudiobooksList {
    type Detail = GuiAudiobooksDetail;

    fn detail(detail: Option<&GuiLibraryDetail>) -> Option<&Self::Detail> {
        library_audiobooks_detail(detail)
    }

    fn selected(detail: &Self::Detail) -> Option<&str> {
        detail.selected.as_deref()
    }

    fn hero_present(detail: &Self::Detail) -> bool {
        detail.hero.is_some()
    }

    fn play(state: &LibraryState, item_id: &str) {
        state.play_audiobooks_row(item_id);
    }

    fn queue(state: &LibraryState, item_id: &str) {
        state.queue_audiobooks_row(item_id);
    }
}

/// The Podcasts destination's item adapter (task 6.4b): its list paints through
/// LIBRARY LIST, and its Hero (task 8.3) still reads the detail and the
/// destination's play and queue commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PodcastsList;

impl LetteredItem for PodcastsList {
    type Detail = GuiPodcastsDetail;

    fn detail(detail: Option<&GuiLibraryDetail>) -> Option<&Self::Detail> {
        library_podcasts_detail(detail)
    }

    fn selected(detail: &Self::Detail) -> Option<&str> {
        detail.selected.as_deref()
    }

    fn hero_present(detail: &Self::Detail) -> bool {
        detail.hero.is_some()
    }

    fn play(state: &LibraryState, item_id: &str) {
        state.play_podcasts_row(item_id);
    }

    fn queue(state: &LibraryState, item_id: &str) {
        state.queue_podcasts_row(item_id);
    }
}

/// The Feeds destination's item adapter (task 6.4c): its list paints through
/// LIBRARY LIST, and its Hero reads the detail and the destination's own play
/// and queue commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedsList;

impl LetteredItem for FeedsList {
    type Detail = GuiFeedsDetail;

    fn detail(detail: Option<&GuiLibraryDetail>) -> Option<&Self::Detail> {
        library_feeds_detail(detail)
    }

    fn selected(detail: &Self::Detail) -> Option<&str> {
        detail.selected.as_deref()
    }

    fn hero_present(detail: &Self::Detail) -> bool {
        detail.hero.is_some()
    }

    fn play(state: &LibraryState, item_id: &str) {
        state.play_feeds_row(item_id);
    }

    fn queue(state: &LibraryState, item_id: &str) {
        state.queue_feeds_row(item_id);
    }
}
