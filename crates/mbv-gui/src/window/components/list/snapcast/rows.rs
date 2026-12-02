//! SNAPCAST LIST's rows (`add-snapcast-service` tasks 7.5, 7.6; Snapcast
//! fidelity pass 2026-12-02): the screen's frame as LIST BASE rows, in paint
//! order. Each group's head and its connected Snapclients share one card, and
//! the rows state their place in it; the 14 px gap between two cards is the
//! base's spacer row. After the groups come the Streams heading and the card
//! the stream rows share, then the Offline section's header and, while the
//! window opened it, one row per disconnected Snapclient.
//!
//! The row's text cells carry what the base reads as data — a row's name — and
//! the level's own cells carry the typed frame row and the screen's controls,
//! which the painter reads. Every key is the frame's, so a press addresses the
//! row the frame minted. The section headings, the gaps, and the Offline
//! section's header are the rows the frame mints no data for except the
//! header's own key.

use dioxus_native::prelude::ReadableExt;

use crate::bridge::frame::list::{
    GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::frame::snapcast::{GuiSnapcastFrame, GuiSnapcastOfflineFrame};
use crate::window::components::list::ListRow;
use crate::window::components::snapcast::SnapcastControls;
use crate::window::components::snapcast::last_seen::last_seen_label;

use super::card::CardPlace;
use super::source::{SnapcastCells, SnapcastRowData};

/// The Streams heading's row key: a section heading the frame mints no data
/// for, so the level names it.
const STREAMS_HEADING_KEY: &str = "snapcast-streams-heading";

/// The Groups heading's row key, named by the level as the Streams one is.
const GROUPS_HEADING_KEY: &str = "snapcast-groups-heading";

/// The Groups heading's text, as the mockup's section label reads.
const GROUPS_HEADING: &str = "GROUPS";

/// The Streams heading's text, as the mockup's section label reads.
const STREAMS_HEADING: &str = "STREAMS";

/// The Offline section's header text.
const OFFLINE_HEADING: &str = "OFFLINE";

/// The extra height a stream row takes over its role's, in logical pixels: the
/// mockup's stream band is the group head plus one art line, which the role's
/// height cannot say on its own.
const STREAM_ROW_EXTRA_PX: f32 = 8.0;

/// The Offline header's extra height over its role's, in logical pixels: the
/// mockup's band is the client band less a few pixels.
const OFFLINE_HEADER_EXTRA_PX: f32 = -4.0;

/// The screen's rows, in paint order: the Groups label and the groups' cards,
/// the Streams label and the streams' card, then the Offline section.
pub(super) fn snapcast_rows(
    frame: &GuiSnapcastFrame,
    controls: &SnapcastControls,
    selected: Option<&GuiRowKey>,
    now_secs: u64,
) -> Vec<ListRow<GuiRowKey, SnapcastCells>> {
    let mut rows = Vec::new();
    rows.push(heading_row(GROUPS_HEADING_KEY, GROUPS_HEADING, controls));
    rows.push(gap_row("groups", controls));
    for group in &frame.groups {
        let picked = selected.is_some_and(|key| {
            &group.key == key || group.clients.iter().any(|client| &client.key == key)
        });
        let stream_playing = group
            .stream_id
            .as_deref()
            .and_then(|id| frame.streams.iter().find(|stream| stream.id == id))
            .and_then(|stream| stream.status.as_deref())
            == Some("playing");
        let card_len = group.clients.len().saturating_add(1);
        rows.push(row(
            title_row(group.key.clone(), GuiRowRole::Root, 0, &group.name, None),
            SnapcastRowData::Group {
                group: group.clone(),
                place: CardPlace::of(0, card_len),
                picked,
                stream_playing,
            },
            controls,
        ));
        for (index, client) in group.clients.iter().enumerate() {
            rows.push(row(
                title_row(client.key.clone(), GuiRowRole::Leaf, 1, &client.name, None),
                SnapcastRowData::Client {
                    client: client.clone(),
                    offline: false,
                    last_seen: None,
                    place: Some(CardPlace::of(index.saturating_add(1), card_len)),
                },
                controls,
            ));
        }
        rows.push(gap_row(&group.key.to_string(), controls));
    }
    if !frame.streams.is_empty() {
        rows.push(heading_row(STREAMS_HEADING_KEY, STREAMS_HEADING, controls));
        rows.push(gap_row("streams", controls));
        for (index, stream) in frame.streams.iter().enumerate() {
            let mut stream_row = row(
                title_row(
                    stream.key.clone(),
                    GuiRowRole::Root,
                    0,
                    &stream.id,
                    stream.status.clone(),
                ),
                SnapcastRowData::Stream {
                    stream: stream.clone(),
                    place: CardPlace::of(index, frame.streams.len()),
                },
                controls,
            );
            stream_row.extra_height = STREAM_ROW_EXTRA_PX;
            rows.push(stream_row);
        }
        if frame.offline.count > 0 {
            rows.push(gap_row("offline", controls));
        }
    }
    if frame.offline.count > 0 {
        let open = *controls.offline_open.peek();
        rows.push(offline_header_row(&frame.offline, open, controls));
        if open {
            for client in &frame.offline.clients {
                rows.push(row(
                    title_row(client.key.clone(), GuiRowRole::Leaf, 1, &client.name, None),
                    SnapcastRowData::Client {
                        client: client.clone(),
                        offline: true,
                        last_seen: Some(last_seen_label(client.last_seen_sec, now_secs)),
                        place: None,
                    },
                    controls,
                ));
            }
        }
    }
    rows
}

/// A section label: the mockup's mono line over its rows. A heading paints no
/// press, so only a key and the text are set.
fn heading_row(
    key: &str,
    text: &str,
    controls: &SnapcastControls,
) -> ListRow<GuiRowKey, SnapcastCells> {
    let frame = GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: text.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    };
    ListRow::from_frame(
        frame,
        SnapcastCells {
            data: SnapcastRowData::Heading,
            controls: controls.clone(),
        },
    )
}

/// The 14 px gap between two cards: the base's spacer row, which paints no cell
/// and takes no press. `anchor` names the row the gap follows, so the key stays
/// stable while the cards around it change.
fn gap_row(anchor: &str, controls: &SnapcastControls) -> ListRow<GuiRowKey, SnapcastCells> {
    let frame = GuiListRowFrame {
        key: GuiRowKey::new(format!("snapcast-gap-{anchor}")),
        role: GuiRowRole::Spacer,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: String::new(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    };
    ListRow::from_frame(
        frame,
        SnapcastCells {
            data: SnapcastRowData::Gap,
            controls: controls.clone(),
        },
    )
}

/// The Offline section's header: the row the window presses and opens, with
/// the count it shows while closed.
fn offline_header_row(
    offline: &GuiSnapcastOfflineFrame,
    open: bool,
    controls: &SnapcastControls,
) -> ListRow<GuiRowKey, SnapcastCells> {
    let mut frame = title_row(
        offline.key.clone(),
        GuiRowRole::Leaf,
        0,
        OFFLINE_HEADING,
        None,
    );
    frame.expandable = true;
    let mut row = row(
        frame,
        SnapcastRowData::Offline {
            offline: offline.clone(),
            open,
        },
        controls,
    );
    row.extra_height = OFFLINE_HEADER_EXTRA_PX;
    row
}

/// One row's neutral facts: a key, a role, a depth, a title, and a subtitle,
/// with no play state, art, span, or hover control — the screen's controls are
/// the level's own cells.
fn title_row(
    key: GuiRowKey,
    role: GuiRowRole,
    depth: usize,
    title: &str,
    subtitle: Option<String>,
) -> GuiListRowFrame {
    GuiListRowFrame {
        key,
        role,
        depth,
        cells: GuiRowCellsFrame {
            number: None,
            title: title.to_owned(),
            subtitle,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// One level row: the neutral facts, the typed frame row, and the controls.
fn row(
    frame: GuiListRowFrame,
    data: SnapcastRowData,
    controls: &SnapcastControls,
) -> ListRow<GuiRowKey, SnapcastCells> {
    let mut row = ListRow::from_frame(
        frame,
        SnapcastCells {
            data,
            controls: controls.clone(),
        },
    );
    row.extra_height = 0.0;
    row
}
