//! The feed-view tree's row keys (change `homevideos-grouped-tree-view` design
//! D2): one stable string per category band and per video row.
//!
//! A band's key is the group's own vocabulary, so the tree's open control, the
//! frame's `open_seed`, and
//! [`GuiEmbyFeedGroup::from_key`](crate::gui_core::GuiEmbyFeedGroup::from_key)
//! all read one string. A video row's key is branch-scoped — the band it paints
//! under, then the video's stable Service id — so the same video listed in
//! `Incoming` and in its folder is two rows, and a press names the row it
//! landed on.

use super::super::super::emby_feed::{FAVOURITES_KEY, FOLDER_KEY_PREFIX, INCOMING_KEY};

/// The key of the `Spacer` between the `Favourites` band and the folder bands.
const SPACER: &str = "emby-feed-spacer:folders";

/// The prefix `Incoming`'s video rows carry.
const INCOMING_VIDEO: &str = "emby-feed-incoming:";

/// The prefix `Favourites`' video rows carry.
const FAVOURITES_VIDEO: &str = "emby-feed-favourites:";

/// The prefix a folder band's video rows carry.
const FOLDER_VIDEO: &str = "emby-feed-folder:";

/// The `Incoming` band's key.
pub(super) fn incoming() -> String {
    INCOMING_KEY.to_owned()
}

/// The `Favourites` band's key.
pub(super) fn favourites() -> String {
    FAVOURITES_KEY.to_owned()
}

/// The spacer's key.
pub(super) fn spacer() -> String {
    SPACER.to_owned()
}

/// The band key of the root folder `folder_id`.
#[must_use]
pub(super) fn folder(folder_id: &str) -> String {
    format!("{FOLDER_KEY_PREFIX}{folder_id}")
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

/// The video a branch-scoped row key names (design D2, D5): the stable Service
/// id the branch minted the key with, and `None` for a category band, the
/// spacer, and every key no branch mints. A folder band's video is the text
/// after the folder id, which only the folder's own rows carry.
#[must_use]
pub(super) fn video_item(key: &str) -> Option<&str> {
    let rest = key
        .strip_prefix(INCOMING_VIDEO)
        .or_else(|| key.strip_prefix(FAVOURITES_VIDEO))
        .or_else(|| {
            let folder_row = key.strip_prefix(FOLDER_VIDEO)?;
            folder_row.split_once(':').map(|(_, item_id)| item_id)
        })?;
    (!rest.is_empty()).then_some(rest)
}
