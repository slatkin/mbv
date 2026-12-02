//! SNAPCAST LIST's rows (`add-snapcast-service` tasks 7.5, 7.6): the screen's
//! frame as LIST BASE rows, in paint order. A group is its row, and its
//! connected Snapclients follow it as nested rows, so the group reads as their
//! parent and a selection covers one row of them. After the groups come the
//! Streams heading and one row per stream, then the Offline section's header
//! and, while the window opened it, one row per disconnected Snapclient.
//!
//! The row's text cells carry what the base reads as data — a row's name — and
//! the level's own cells carry the typed frame row and the screen's controls,
//! which the painter reads. Every key is the frame's, so a press addresses the
//! row the frame minted. The Streams heading and the Offline section's header
//! are the rows the frame mints no data for except the header's own key.

use dioxus_native::prelude::ReadableExt;

use crate::bridge::frame::list::{
    GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::frame::snapcast::{GuiSnapcastFrame, GuiSnapcastOfflineFrame};
use crate::window::components::list::ListRow;
use crate::window::components::snapcast::SnapcastControls;
use crate::window::components::snapcast::last_seen::last_seen_label;

use super::source::{SnapcastCells, SnapcastRowData};

/// The Streams heading's row key: a section heading the frame mints no data
/// for, so the level names it.
const STREAMS_HEADING_KEY: &str = "snapcast-streams-heading";

/// The Streams heading's text, as the mockup's section label reads.
const STREAMS_HEADING: &str = "STREAMS";

/// The Offline section's header text.
const OFFLINE_HEADING: &str = "OFFLINE";

/// The screen's rows, in paint order: each group with its connected
/// Snapclients, the Streams heading and its rows, then the Offline section.
pub(super) fn snapcast_rows(
    frame: &GuiSnapcastFrame,
    controls: &SnapcastControls,
    now_secs: u64,
) -> Vec<ListRow<GuiRowKey, SnapcastCells>> {
    let mut rows = Vec::new();
    for group in &frame.groups {
        rows.push(row(
            title_row(group.key.clone(), GuiRowRole::Root, 0, &group.name, None),
            SnapcastRowData::Group(group.clone()),
            controls,
        ));
        for client in &group.clients {
            rows.push(row(
                title_row(client.key.clone(), GuiRowRole::Leaf, 1, &client.name, None),
                SnapcastRowData::Client {
                    client: client.clone(),
                    offline: false,
                    last_seen: None,
                },
                controls,
            ));
        }
    }
    if !frame.streams.is_empty() {
        rows.push(heading_row(controls));
        for stream in &frame.streams {
            let mut stream_row = row(
                title_row(
                    stream.key.clone(),
                    GuiRowRole::Root,
                    0,
                    &stream.id,
                    stream.status.clone(),
                ),
                SnapcastRowData::Stream(stream.clone()),
                controls,
            );
            // The mockup's stream band is the group band plus a little: the
            // role's height cannot say that on its own.
            stream_row.extra_height = STREAM_ROW_EXTRA_PX;
            rows.push(stream_row);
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
                    },
                    controls,
                ));
            }
        }
    }
    rows
}

/// The extra height a stream row takes over its role's, in logical pixels.
const STREAM_ROW_EXTRA_PX: f32 = 4.0;

/// The Offline header's extra height over its role's, in logical pixels: the
/// mockup's band is the client band less a few pixels.
const OFFLINE_HEADER_EXTRA_PX: f32 = -4.0;

/// The Streams heading: the mockup's section label over its rows. A heading
/// paints no press, so only a key and the text are set.
fn heading_row(controls: &SnapcastControls) -> ListRow<GuiRowKey, SnapcastCells> {
    let frame = GuiListRowFrame {
        key: GuiRowKey::new(STREAMS_HEADING_KEY),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: STREAMS_HEADING.to_owned(),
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
