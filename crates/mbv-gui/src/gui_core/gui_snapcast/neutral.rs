//! The Snapcast screen's frame content (`add-snapcast-service` design D8): the
//! Service state and the host it tries, then either the Ready content — the
//! groups with their connected Snapclients and the streams — or nothing but
//! the state.
//!
//! The frame is built from the Service state and the held Snapserver snapshot
//! the core reads, and copies every value out of them, so it never borrows the
//! core. Every row's key is minted here and read back by the resolver, so the
//! two cannot disagree about which row an act names. The display labels, the
//! volume, and the stream controls and metadata are `mbv_snapcast`'s rules;
//! this module only decides which rows the screen paints and which of them this
//! machine's mark covers.

use mbv_core::service_runtime::ServiceState;
use mbv_snapcast::{
    SnapGroup, SnapServer, SnapStream, Snapclient, client_label, group_label, group_volume,
    stream_controls, stream_text,
};

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastFrame, GuiSnapcastGroupFrame, GuiSnapcastStreamFrame,
    GuiSnapcastThisMachineFrame,
};
use crate::gui_core::snapcast_state_label;

/// The Snapcast screen's frame (design D8): the Service state, the address the
/// screen shows, and the Ready content when the Service is Ready. The address
/// is the host and port the setup holds, as the screen's header and its
/// Connecting and Unavailable states paint them. `server` is the held
/// snapshot: `None` before the first one lands, and the groups and streams are
/// empty then.
pub(crate) fn frame(
    state: ServiceState,
    server: Option<&SnapServer>,
    host: Option<String>,
    port: Option<u16>,
    play_here: bool,
    this_machine: &str,
) -> GuiSnapcastFrame {
    // The row mark is the snapclient the local Owner process runs, so it shows
    // only while play-here is on.
    let marker = play_here.then_some(this_machine);
    GuiSnapcastFrame {
        state,
        state_label: snapcast_state_label(state),
        host: address(host, port),
        groups: server
            .into_iter()
            .flat_map(|server| server.groups.iter())
            .filter(|group| group.clients.iter().any(is_connected))
            .map(|group| group_frame(group, marker))
            .collect(),
        streams: server
            .into_iter()
            .flat_map(|server| server.streams.iter())
            .map(stream_frame)
            .collect(),
        play_here,
        this_machine: play_here.then(|| GuiSnapcastThisMachineFrame {
            id: this_machine.to_owned(),
            connected: connected_under(server, this_machine),
        }),
        screen_open: false,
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

/// Whether the server reports a Snapclient as connected. An absent flag is not
/// connected.
fn is_connected(client: &Snapclient) -> bool {
    client.connected.unwrap_or(false)
}

/// One group's row and its connected Snapclient rows. A group with no
/// connected Snapclient paints no row: a disconnected Snapclient is not the
/// screen's business (user requirement 2026-12-02).
fn group_frame(group: &SnapGroup, this_machine: Option<&str>) -> GuiSnapcastGroupFrame {
    GuiSnapcastGroupFrame {
        key: row_key("group", &group.id),
        id: group.id.clone(),
        name: group_label(group),
        stream_id: group.stream_id.clone(),
        muted: group.muted.unwrap_or(false),
        volume: group_volume(group),
        clients: group
            .clients
            .iter()
            .filter(|client| is_connected(client))
            .map(|client| client_frame(client, &group.id, this_machine))
            .collect(),
    }
}

/// One Snapclient's row.
fn client_frame(
    client: &Snapclient,
    group_id: &str,
    this_machine: Option<&str>,
) -> GuiSnapcastClientFrame {
    let config = client.config.as_ref();
    let volume = config.and_then(|config| config.volume.as_ref());
    GuiSnapcastClientFrame {
        key: row_key("client", &client.id),
        id: client.id.clone(),
        group_id: group_id.to_owned(),
        name: client_label(client),
        volume_percent: volume.map(|volume| volume.percent),
        muted: volume.is_some_and(|volume| volume.muted),
        latency_ms: config.and_then(|config| config.latency),
        this_machine: this_machine.is_some_and(|id| id == client.id),
    }
}

/// One stream's row: its name (the server's stream id), its status, the
/// metadata's title, artist, album, and art, and the play controls its
/// properties allow. Every other property the server sends is not read.
fn stream_frame(stream: &SnapStream) -> GuiSnapcastStreamFrame {
    let properties = stream.properties.as_ref();
    let metadata = properties.and_then(|properties| properties.metadata.as_ref());
    GuiSnapcastStreamFrame {
        key: row_key("stream", &stream.id),
        id: stream.id.clone(),
        status: stream.status.clone(),
        title: metadata.and_then(|metadata| stream_text(metadata, "title")),
        artist: metadata.and_then(|metadata| stream_text(metadata, "artist")),
        album: metadata.and_then(|metadata| stream_text(metadata, "album")),
        art_url: metadata
            .and_then(|metadata| metadata.get("artUrl"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        controls: stream_controls(properties),
    }
}

/// Whether the server lists a connected Snapclient under `id`.
fn connected_under(server: Option<&SnapServer>, id: &str) -> bool {
    server
        .into_iter()
        .flat_map(|server| server.groups.iter())
        .flat_map(|group| group.clients.iter())
        .any(|client| client.id == id && is_connected(client))
}

/// One row's key: its row kind and its Snapserver id. The prefix keeps the
/// groups, the Snapclients, and the streams apart, because the three id spaces
/// are the server's and may collide.
fn row_key(kind: &str, id: &str) -> GuiRowKey {
    GuiRowKey::new(format!("{kind}:{id}"))
}
