//! The owned Snapcast projection (`add-snapcast-service` design D3):
//! `App::snapcast_view` answers a plain struct tree the GUI reads to paint
//! the Snapcast surface. Every value is copied out of the held server
//! snapshot, so the projection never borrows the core and never shares a
//! reference into it.

use mbv_core::service_runtime::ServiceState;
use mbv_snapcast::{
    Snapclient, StreamControlCommand, client_label, group_label, stream_controls, stream_text,
};

use crate::app::App;

/// The whole Snapcast projection: the Service state, the groups with their
/// Snapclients, and the streams with their control properties and metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapcastView {
    /// The Snapcast Service state; the groups and streams are empty until
    /// the first server snapshot lands.
    pub state: ServiceState,
    pub groups: Vec<SnapGroupView>,
    pub streams: Vec<SnapStreamView>,
}

/// One group's projection.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapGroupView {
    pub id: String,
    /// The display label: the configured name, else the display label of its
    /// first connected Snapclient, else the id.
    pub name: String,
    pub muted: bool,
    pub stream_id: Option<String>,
    /// The group volume a slider shows: the mean of the connected
    /// Snapclients' percents, `None` when no connected Snapclient reports
    /// one.
    pub volume: Option<i64>,
    pub clients: Vec<SnapClientView>,
}

/// One Snapclient's projection.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapClientView {
    pub id: String,
    /// The group this Snapclient belongs to.
    pub group_id: String,
    /// The display label: the configured name, the host name, or the id.
    pub name: String,
    pub connected: bool,
    pub volume_percent: Option<i64>,
    pub muted: bool,
    pub latency_ms: Option<i64>,
}

/// One stream's projection: its display facts as the server reports them —
/// the status, the play controls its properties allow, and the metadata's
/// title, artist, album, and artwork URL. Every other property the server
/// sends is not read.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapStreamView {
    pub id: String,
    pub status: Option<String>,
    pub art_url: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// The play controls the stream's properties allow, in the order the row
    /// paints them: play, pause, next, and previous. Empty for a stream the
    /// properties do not allow controlling.
    pub controls: Vec<StreamControlCommand>,
}

impl App {
    /// The Snapcast Service state alone: the command gate's read, which never
    /// clones the held server snapshot `snapcast_view` carries.
    #[must_use]
    pub fn snapcast_state(&self) -> ServiceState {
        self.snapcast_runtime.gate.state
    }

    /// This machine's Snapclient identity (`mbv-` and the host name): the id
    /// the local Owner's Snapclient registers under, so the Snapcast screen
    /// marks its row and knows when that Snapclient is not connected. The
    /// runtime read it once at construction; the projection reads the cached
    /// copy, so a section batch costs no `/proc` read.
    #[must_use]
    pub fn snapcast_this_machine_id(&self) -> String {
        self.snapcast_runtime.this_machine_id.clone()
    }

    /// The owned Snapcast snapshot for projection (design D3). Before the
    /// first server state lands — Not configured, Connecting, or a lost
    /// connection — the groups and streams are empty and only the Service
    /// state reads.
    #[must_use]
    pub fn snapcast_view(&self) -> SnapcastView {
        let mut view = SnapcastView {
            state: self.snapcast_runtime.gate.state,
            groups: Vec::new(),
            streams: Vec::new(),
        };
        let Some(state) = self.snapcast_runtime.snap_state.as_ref() else {
            return view;
        };
        view.groups = state
            .server
            .groups
            .iter()
            .map(|group| {
                let clients: Vec<SnapClientView> = group
                    .clients
                    .iter()
                    .map(|client| client_view(client, &group.id))
                    .collect();
                SnapGroupView {
                    id: group.id.clone(),
                    name: group_label(group),
                    muted: group.muted.unwrap_or(false),
                    stream_id: group.stream_id.clone(),
                    volume: mbv_snapcast::group_volume(group),
                    clients,
                }
            })
            .collect();
        view.streams = state
            .server
            .streams
            .iter()
            .map(|stream| {
                let metadata = stream
                    .properties
                    .as_ref()
                    .and_then(|properties| properties.metadata.as_ref());
                let properties = stream.properties.as_ref();
                SnapStreamView {
                    id: stream.id.clone(),
                    status: stream.status.clone(),
                    art_url: metadata
                        .and_then(|metadata| metadata.get("artUrl"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned),
                    title: metadata.and_then(|metadata| stream_text(metadata, "title")),
                    artist: metadata.and_then(|metadata| stream_text(metadata, "artist")),
                    album: metadata.and_then(|metadata| stream_text(metadata, "album")),
                    controls: stream_controls(properties),
                }
            })
            .collect();
        view
    }
}

fn client_view(client: &Snapclient, group_id: &str) -> SnapClientView {
    let config = client.config.as_ref();
    let volume = config.and_then(|config| config.volume.as_ref());
    SnapClientView {
        id: client.id.clone(),
        group_id: group_id.to_owned(),
        name: client_label(client),
        connected: client.connected.unwrap_or(false),
        volume_percent: volume.map(|volume| volume.percent),
        muted: volume.is_some_and(|volume| volume.muted),
        latency_ms: config.and_then(|config| config.latency),
    }
}
