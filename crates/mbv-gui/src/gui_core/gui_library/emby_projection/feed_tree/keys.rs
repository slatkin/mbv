//! The feed-view destination's row keys (change `homevideos-grouped-tree-view`
//! design D2; change `library-summary-panel` design D4): one stable string for
//! each video under a folder band, and one for each summary panel card.
//!
//! A folder band's key is the group's own
//! [`GuiEmbyFeedGroup::row_key`](crate::gui_core::GuiEmbyFeedGroup::row_key).
//! A video row's key is branch-scoped — the band it paints under, then the
//! video's stable Service id — so the same video listed under two folder bands
//! is two rows, and a press names the row it landed on.
//!
//! The summary panel's cards keep the prefixes the bands they replaced minted,
//! so a pick an earlier build saved still names its video (change
//! `library-summary-panel` design D6).

/// The prefix a folder band's video rows carry.
const FOLDER_VIDEO: &str = "emby-feed-folder:";

/// The prefix the summary panel's `Recent` cards carry: the string the
/// `Incoming` band's rows carried while the band was a tree row.
const RECENT_VIDEO: &str = "emby-feed-incoming:";

/// The prefix the summary panel's `Favourites` cards carry: the string the
/// `Favourites` band's rows carried while the band was a tree row.
const FAVOURITES_VIDEO: &str = "emby-feed-favourites:";

/// The row key of one video under the folder band `folder_id`.
#[must_use]
pub(in crate::gui_core::gui_library) fn folder_video(folder_id: &str, item_id: &str) -> String {
    format!("{FOLDER_VIDEO}{folder_id}:{item_id}")
}

/// The row key of one video on the summary panel's `Recent` card.
#[must_use]
pub(super) fn recent_video(item_id: &str) -> String {
    format!("{RECENT_VIDEO}{item_id}")
}

/// The row key of one video on the summary panel's `Favourites` card.
#[must_use]
pub(super) fn favourites_video(item_id: &str) -> String {
    format!("{FAVOURITES_VIDEO}{item_id}")
}

/// The video a summary panel card's key names, `None` for every other row key:
/// the bridge that keeps the Hero pick stable across the panel and the tree,
/// and that lets a card's press, menu, hover control, and in-view report name
/// the video the panel paints.
#[must_use]
pub(in crate::gui_core::gui_library) fn summary_video(row: &str) -> Option<&str> {
    row.strip_prefix(RECENT_VIDEO)
        .or_else(|| row.strip_prefix(FAVOURITES_VIDEO))
}
