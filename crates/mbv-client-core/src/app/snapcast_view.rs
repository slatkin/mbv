//! The owned Snapcast projection (`add-snapcast-service` design D3):
//! `App::snapcast_view` answers a plain struct tree the GUI reads to paint
//! the Snapcast surface. Every value is copied out of the held server
//! snapshot, so the projection never borrows the core and never shares a
//! reference into it.

use mbv_core::service_runtime::ServiceState;
use mbv_snapcast::Snapclient;

use crate::app::App;

/// The whole Snapcast projection: the Service state, the groups with their
/// Snapclients, the streams with their control properties and metadata, and
/// the offline Snapclients as one flat list (an offline Snapclient is the
/// only kind the server lets the user delete).
#[derive(Debug, Clone, PartialEq)]
pub struct SnapcastView {
    /// The Snapcast Service state; the groups and streams are empty until
    /// the first server snapshot lands.
    pub state: ServiceState,
    pub groups: Vec<SnapGroupView>,
    pub streams: Vec<SnapStreamView>,
    /// Every offline Snapclient across all groups, flattened for the
    /// removal affordance. Each also appears inside its group's client
    /// list; this list only saves the projection consumer the search.
    pub offline_clients: Vec<SnapClientView>,
}

/// One group's projection.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapGroupView {
    pub id: String,
    /// The display label: the configured name, or the id when unnamed.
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

/// One stream's projection: its control properties as the server reported
/// them (the `can*` flags and the player metadata), and the artwork URL the
/// metadata carries.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapStreamView {
    pub id: String,
    pub status: Option<String>,
    pub properties: Option<mbv_snapcast::StreamProperties>,
    pub art_url: Option<String>,
}

impl App {
    /// The owned Snapcast snapshot for projection (design D3). Before the
    /// first server state lands — Not configured, Connecting, or a lost
    /// connection — the groups and streams are empty and only the Service
    /// state reads.
    #[must_use]
    pub fn snapcast_view(&self) -> SnapcastView {
        let mut view = SnapcastView {
            state: self.snapcast_runtime.state,
            groups: Vec::new(),
            streams: Vec::new(),
            offline_clients: Vec::new(),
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
                for client in &clients {
                    if !client.connected {
                        view.offline_clients.push(client.clone());
                    }
                }
                SnapGroupView {
                    id: group.id.clone(),
                    name: match &group.name {
                        Some(name) if !name.is_empty() => name.clone(),
                        _ => group.id.clone(),
                    },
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
                SnapStreamView {
                    id: stream.id.clone(),
                    status: stream.status.clone(),
                    properties: stream.properties.clone(),
                    art_url: metadata
                        .and_then(|metadata| metadata.get("artUrl"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned),
                }
            })
            .collect();
        view
    }
}

fn client_view(client: &Snapclient, group_id: &str) -> SnapClientView {
    SnapClientView {
        id: client.id.clone(),
        group_id: group_id.to_owned(),
        name: client_label(client),
        connected: client.connected.unwrap_or(false),
        volume_percent: client
            .config
            .as_ref()
            .and_then(|config| config.volume.as_ref())
            .map(|volume| volume.percent),
        muted: client
            .config
            .as_ref()
            .and_then(|config| config.volume.as_ref())
            .is_some_and(|volume| volume.muted),
        latency_ms: client.config.as_ref().and_then(|config| config.latency),
    }
}

/// The display label of one Snapclient: its configured name, its host name,
/// or its id.
fn client_label(client: &Snapclient) -> String {
    if let Some(config) = &client.config
        && !config.name.is_empty()
    {
        return config.name.clone();
    }
    if let Some(host) = &client.host
        && let Some(name) = &host.name
        && !name.is_empty()
    {
        return name.clone();
    }
    client.id.clone()
}
