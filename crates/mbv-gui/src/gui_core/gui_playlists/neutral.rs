//! The Playlists screen's neutral list frame (design D6 of
//! `gui-component-architecture`): the saved playlists and the open playlist's
//! items as one tree [`GuiListFrame`]. The window paints the frame and sends a
//! `GuiListAct` back (design D7); the core resolves each act to the
//! `GuiPlaylistsCommand` the screen runs today.
//!
//! The frame carries every row the screen can paint. The window's open node,
//! its pick, its rename draft, and its filter text pick the rows it paints
//! (design D11), so the frame carries no pick and no draft.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiPlaylistsFrame`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `playlists[].id` | the playlist row's key: the stable Emby id every playlist command addresses |
//! | `playlists[].name` | the row's title cell |
//! | `playlists[].item_count` | the row's trailing cell, typed as a count (today the painter passes the row's `duration` gutter part) |
//! | `open` (the one open playlist) | its `items` become `Leaf` rows at depth one under the open playlist's row |
//! | `open.id` | no neutral field of its own: the open playlist's row already carries it as its key, and it is the row the item rows hang under |
//! | `open.name` | no neutral field: the row it opens carries the same name, and the hero's `In {name}` line is the screen composite's |
//! | `open.items[].id` | the item row's key: the stable Emby id an item command addresses |
//! | `open.items[].name` | the item row's title cell |
//! | `loading` | the list's one notice, `Loading`, while the saved list holds no row: today's painter draws the loading line in place of the rows |
//! | a landed list holding no row | the notice, `Empty`, `No saved playlists` |
//! | the header's title | the header's `Title("Playlists")` |
//! | the header's Refresh control | the header's `refresh`; the glyph's spin while the list's fetch is out is the loading fact's paint |
//! | the tree itself | `shape: Tree`, with `expandable` and a hover toggle on a playlist row |
//! | a playlist row's hover controls | `Play`, `Enqueue`, and `Shuffle`, in the painter's order, with the toggle |
//! | an item row's hover controls | `Play` and `Enqueue` |
//! | the rename draft's row | a `Field` row at depth one, keyed `playlist-rename:{id}`, under each playlist row; the draft's text, its open state, and its focus are window list state (design D11), so the row carries no text |
//! | `open_loading` | no neutral field: no painter reads it today |
//! | no failure fact | the frame carries no `Failed` notice: a failed load paints the empty line today |
//! | the picked row, the right-click menu | no neutral field: both are window list state (design D11) |
//! | the hero band | no neutral field: the screen's hero paints a title, a detail line, and a control row, and it is no HERO BASE frame |
//!
//! The `Field` row rides under every playlist row, not under the open one
//! alone: the Rename control opens a draft on any picked playlist, and today's
//! painter draws the field under a closed playlist too. The window paints the
//! row while its draft names that playlist.

use std::sync::Arc;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListNoticeFrame,
    GuiListNoticeKind, GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiRowActionId,
    GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};

use crate::gui_core::gui_library::neutral_common::child_count_segment;
use crate::gui_core::gui_library::{GuiLayoutList, offered_layout};

use super::{GuiPlaylistItemProjection, GuiPlaylistRowProjection, GuiPlaylistsProjection};

/// The list's identity (design D6): the screen paints one tree.
const LIST_ID: &str = "playlists";

/// The word the list's heading line paints today.
const HEADING: &str = "Playlists";

/// The word the list paints while its saved rows have not landed.
const LOADING_TEXT: &str = "Loading playlists…";

/// The word the list paints while it landed holding no row.
const EMPTY_TEXT: &str = "No saved playlists";

/// The key prefix of the rename field row (design D6): the row a playlist's
/// rename draft paints in, so a press or a commit names the row and not a
/// position.
const FIELD_KEY_PREFIX: &str = "playlist-rename";

/// The rename field row's accessible name (design D6): the level paints it as
/// the draft input's label, so the level words no destination's field itself.
const FIELD_LABEL: &str = "New playlist name";

/// The key of the rename field row under the playlist `id` (design D6): the
/// frame mints it and the resolver reads it back, so the two cannot disagree
/// about the encoding. The screen composite reads it too, when the Rename
/// control opens the draft the row paints.
#[must_use]
pub fn rename_field_key(id: &str) -> GuiRowKey {
    GuiRowKey::new(format!("{FIELD_KEY_PREFIX}:{id}"))
}

/// The playlist a rename field row's key names, `None` for a key of any other
/// shape: the resolver's half of the encoding above.
pub(super) fn rename_field_playlist(key: &GuiRowKey) -> Option<&str> {
    key.as_str()
        .strip_prefix(FIELD_KEY_PREFIX)
        .and_then(|rest| rest.strip_prefix(':'))
}

/// The controls a playlist row offers on hover, in paint order (design D3,
/// D7): the three whole-row actions, as the screen orders them today.
const PLAYLIST_HOVER: [GuiRowActionId; 3] = [
    GuiRowActionId::Play,
    GuiRowActionId::Enqueue,
    GuiRowActionId::Shuffle,
];

/// The controls an item row offers on hover: Play and Enqueue. The screen's own
/// item control set keeps its Shuffle for the hero and the menu, while the item
/// row's hover leaves it out.
const ITEM_HOVER: [GuiRowActionId; 2] = [GuiRowActionId::Play, GuiRowActionId::Enqueue];

/// The screen's list identity (design D6): the screen paints one tree, and the
/// act it sends names that tree.
pub(crate) fn list_id() -> GuiListId {
    GuiListId::new(LIST_ID)
}

/// The Playlists screen's neutral list frame (design D6): the saved playlists
/// as a tree, the open playlist's items under it, the rename field's row under
/// each playlist, the header facts, and the one notice.
pub(crate) fn list_frame(
    projection: &GuiPlaylistsProjection,
    playing: Option<&str>,
) -> GuiListFrame {
    GuiListFrame {
        id: list_id(),
        shape: GuiListShape::Tree,
        selected: projection.selected.as_deref().map(GuiRowKey::new),
        header: Box::new(list_header(projection)),
        rows: Arc::from(list_rows(projection, playing)),
        letters: None,
        notice: list_notice(projection),
        open_seed: None,
        reveal: None,
    }
}

/// The list header's facts (design D6): the screen's own title and its Refresh
/// control, whose glyph spins while the saved list's fetch is out — the
/// loading fact's paint. The screen paints no sort, no List layout, no
/// selector, and no tree control.
fn list_header(frame: &GuiPlaylistsProjection) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title(HEADING.to_owned()),
        sort: None,
        layout: offered_layout(GuiLayoutList::Playlists),
        columns: Vec::new(),
        choices: Vec::new(),
        filter: None,
        refresh: GuiListRefreshFrame::Idle.with_refreshing(frame.loading),
    }
}

/// The tree's rows in paint order (design D6): each playlist, its rename
/// field's row, and the items of the playlist the core holds open.
fn list_rows(frame: &GuiPlaylistsProjection, playing: Option<&str>) -> Vec<GuiListRowFrame> {
    let mut rows = Vec::new();
    for playlist in &frame.playlists {
        rows.push(playlist_row(playlist));
        rows.push(rename_field_row(&playlist.id));
        let open = frame.open.as_ref().filter(|open| open.id == playlist.id);
        rows.extend(
            open.into_iter()
                .flat_map(|open| open.items.iter().map(|item| item_row(item, playing))),
        );
    }
    rows
}

/// One playlist row (design D6): the tree's top-level row, which opens to show
/// its items and whose item count paints the trailing cell.
fn playlist_row(playlist: &GuiPlaylistRowProjection) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(playlist.id.clone()),
        role: GuiRowRole::Root,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: playlist.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: Some(child_count_segment(
                usize::try_from(playlist.item_count).unwrap_or(usize::MAX),
                "item",
            )),
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: true,
        letter_group: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: PLAYLIST_HOVER.to_vec(),
            toggle: true,
        },
    }
}

/// One item row of the open playlist (design D6): a leaf at the first depth,
/// which paints no art and carries no play state.
fn item_row(item: &GuiPlaylistItemProjection, playing: Option<&str>) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(item.id.clone()),
        role: GuiRowRole::Leaf,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: item.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: playing == Some(item.id.as_str()),
        span: None,
        art: None,
        expandable: false,
        letter_group: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: ITEM_HOVER.to_vec(),
            toggle: false,
        },
    }
}

/// The rename draft's row under the playlist `id` names (design D6): a `Field`
/// row at the item depth, which paints no cell, no press, and no hover control.
/// Its title is the draft input's accessible name, which the level reads from
/// the frame. The window paints it while its draft names that playlist, and the
/// draft's text is that state's (design D11).
fn rename_field_row(id: &str) -> GuiListRowFrame {
    GuiListRowFrame {
        key: rename_field_key(id),
        role: GuiRowRole::Field,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: FIELD_LABEL.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        letter_group: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The one notice the list paints (design D6): the load line while the saved
/// list holds no row, else the empty line. Today's painter draws both in place
/// of the rows, so a list holding a row paints no notice.
fn list_notice(frame: &GuiPlaylistsProjection) -> Option<GuiListNoticeFrame> {
    if !frame.playlists.is_empty() {
        return None;
    }
    let (kind, text) = if frame.loading {
        (GuiListNoticeKind::Loading, LOADING_TEXT)
    } else {
        (GuiListNoticeKind::Empty, EMPTY_TEXT)
    };
    Some(GuiListNoticeFrame {
        kind,
        text: text.to_owned(),
    })
}

#[cfg(test)]
mod tests;
