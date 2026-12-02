//! The Snapcast screen's frame content (`add-snapcast-service` design D8): the
//! Service state and the host it tries, then either the Ready content — the
//! groups with their connected Snapclients, the streams, and the Offline
//! section — or nothing but the state.
//!
//! The frame is built from the core's owned projection ([`SnapcastView`]), so
//! it copies and never borrows. Every row's key is minted here and read back by
//! the resolver, so the two cannot disagree about which row an act names. The
//! display labels are the projection's; this module only decides which rows the
//! screen paints and which of them this machine's mark covers.

use mbv_client_core::{SnapClientView, SnapGroupView, SnapStreamView, SnapcastView};

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastFrame, GuiSnapcastGroupFrame, GuiSnapcastOfflineFrame,
    GuiSnapcastStreamFrame, GuiSnapcastThisMachineFrame,
};
use crate::gui_core::snapcast_state_label;

/// The Offline section's header row key: the frame mints it so the window's
/// pick covers the header, and no act on it reaches the core (its open state is
/// the window's own).
pub(super) fn offline_section_key() -> GuiRowKey {
    GuiRowKey::new(OFFLINE_SECTION_KEY)
}

/// The header row key's text, minted once by [`offline_section_key`].
const OFFLINE_SECTION_KEY: &str = "snapcast-offline";

/// The Snapcast screen's frame (design D8): the Service state, the address the
/// screen shows, and the Ready content when the Service is Ready. The address
/// is the host and port the setup holds, as the screen's header and its
/// Connecting and Unavailable states paint them.
pub(crate) fn frame(
    view: &SnapcastView,
    host: Option<String>,
    port: Option<u16>,
    play_here: bool,
    this_machine: &str,
) -> GuiSnapcastFrame {
    // The row mark is the snapclient the local Owner process runs, so it shows
    // only while play-here is on.
    let marker = play_here.then_some(this_machine);
    GuiSnapcastFrame {
        state: view.state,
        state_label: snapcast_state_label(view.state),
        host: address(host, port),
        groups: view
            .groups
            .iter()
            .filter(|group| group.clients.iter().any(|client| client.connected))
            .map(|group| group_frame(group, marker))
            .collect(),
        streams: view.streams.iter().map(stream_frame).collect(),
        offline: offline_frame(view, marker),
        play_here,
        this_machine: play_here.then(|| GuiSnapcastThisMachineFrame {
            id: this_machine.to_owned(),
            connected: connected_under(view, this_machine),
        }),
    }
}

/// The address the screen paints: the host and port the setup holds, joined as
/// the screens show them (`music.local:1780`). A setup with no port yet shows
/// its host alone.
fn address(host: Option<String>, port: Option<u16>) -> Option<String> {
    host.map(|host| match port {
        Some(port) => format!("{host}:{port}"),
        None => host,
    })
}

/// One group's row and its connected Snapclient rows. A group with no
/// connected Snapclient paints no row: the screen shows it only through the
/// Offline section.
fn group_frame(group: &SnapGroupView, this_machine: Option<&str>) -> GuiSnapcastGroupFrame {
    GuiSnapcastGroupFrame {
        key: row_key("group", &group.id),
        id: group.id.clone(),
        name: group.name.clone(),
        stream_id: group.stream_id.clone(),
        muted: group.muted,
        volume: group.volume,
        clients: group
            .clients
            .iter()
            .filter(|client| client.connected)
            .map(|client| client_frame(client, this_machine))
            .collect(),
    }
}

/// One Snapclient's row.
fn client_frame(client: &SnapClientView, this_machine: Option<&str>) -> GuiSnapcastClientFrame {
    GuiSnapcastClientFrame {
        key: row_key("client", &client.id),
        id: client.id.clone(),
        group_id: client.group_id.clone(),
        name: client.name.clone(),
        volume_percent: client.volume_percent,
        muted: client.muted,
        latency_ms: client.latency_ms,
        this_machine: this_machine.is_some_and(|id| id == client.id),
        last_seen_sec: if client.connected {
            None
        } else {
            client.last_seen_sec
        },
    }
}

/// The Offline section: every disconnected Snapclient across all groups, with
/// its last-seen time and the count the header shows.
fn offline_frame(view: &SnapcastView, this_machine: Option<&str>) -> GuiSnapcastOfflineFrame {
    GuiSnapcastOfflineFrame {
        key: offline_section_key(),
        count: view.offline_clients.len(),
        clients: view
            .offline_clients
            .iter()
            .map(|client| client_frame(client, this_machine))
            .collect(),
    }
}

/// One stream's row: its name (the server's stream id), its status, the
/// metadata's title, artist, album, and art, and the play controls its
/// properties allow.
fn stream_frame(stream: &SnapStreamView) -> GuiSnapcastStreamFrame {
    GuiSnapcastStreamFrame {
        key: row_key("stream", &stream.id),
        id: stream.id.clone(),
        status: stream.status.clone(),
        title: stream.title.clone(),
        artist: stream.artist.clone(),
        album: stream.album.clone(),
        art_url: stream.art_url.clone(),
        controls: stream.controls.clone(),
    }
}

/// Whether the server lists a connected Snapclient under `id`.
fn connected_under(view: &SnapcastView, id: &str) -> bool {
    view.groups
        .iter()
        .flat_map(|group| group.clients.iter())
        .any(|client| client.id == id && client.connected)
}

/// One row's key: its row kind and its Snapserver id. The prefix keeps the
/// groups, the Snapclients, and the streams apart, because the three id spaces
/// are the server's and may collide.
fn row_key(kind: &str, id: &str) -> GuiRowKey {
    GuiRowKey::new(format!("{kind}:{id}"))
}
