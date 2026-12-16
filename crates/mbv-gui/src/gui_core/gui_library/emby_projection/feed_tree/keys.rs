//! The feed-view tree's row keys (change `homevideos-grouped-tree-view` design
//! D2): one stable string for the spacer and for each video row.
//!
//! A band's key is the group's own
//! [`GuiEmbyFeedGroup::row_key`](crate::gui_core::GuiEmbyFeedGroup::row_key).
//! A video row's key is branch-scoped — the band it paints
//! under, then the video's stable Service id — so the same video listed in
//! `Incoming` and in its folder is two rows, and a press names the row it
//! landed on.

/// The key of the `Spacer` between the `Favourites` band and the folder bands.
const SPACER: &str = "emby-feed-spacer:folders";

/// The prefix `Incoming`'s video rows carry.
const INCOMING_VIDEO: &str = "emby-feed-incoming:";

/// The prefix `Favourites`' video rows carry.
const FAVOURITES_VIDEO: &str = "emby-feed-favourites:";

/// The prefix a folder band's video rows carry.
const FOLDER_VIDEO: &str = "emby-feed-folder:";

/// The spacer's key.
pub(super) fn spacer() -> String {
    SPACER.to_owned()
}

/// The row key of one video under the `Incoming` band.
#[must_use]
pub(super) fn incoming_video(item_id: &str) -> String {
    format!("{INCOMING_VIDEO}{item_id}")
}

/// The row key of one video under the `Favourites` band.
#[must_use]
pub(super) fn favourites_video(item_id: &str) -> String {
    format!("{FAVOURITES_VIDEO}{item_id}")
}

/// The row key of one video under the folder band `folder_id`.
#[must_use]
pub(super) fn folder_video(folder_id: &str, item_id: &str) -> String {
    format!("{FOLDER_VIDEO}{folder_id}:{item_id}")
}
