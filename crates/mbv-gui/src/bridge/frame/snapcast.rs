//! The Snapcast screen's frame section (`add-snapcast-service` design D8): the
//! Service state and the host it tries, then either the Ready content — the
//! groups with their Snapclient rows, the streams, and the Offline section —
//! or nothing but the state. The section's value is `None` while the screen is
//! closed, so the window mounts it only for a `Some` value.
//!
//! Every row carries its stable key: a Snapserver id, never a row position, so
//! a press, a rename, or a delete addresses the row that paint showed. The
//! window owns the pick, the row menus, the rename draft, and the Offline
//! section's open state (design D11 of the GUI client design), so the frame
//! carries none of them.

use mbv_client_core::StreamControlCommand;
use mbv_core::service_runtime::ServiceState;

use super::list::GuiRowKey;

/// The Snapcast screen's section value (design D8). `None` while the screen is
/// closed.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiSnapcastFrame {
    /// The Service state the screen paints in place of its content while it is
    /// not Ready.
    pub state: ServiceState,
    /// The state's label, as the Settings screen paints it.
    pub state_label: &'static str,
    /// The Snapserver host the Connecting and Unavailable states show, `None`
    /// while Snapcast is Not configured.
    pub host: Option<String>,
    /// The groups with a connected Snapclient, in the Snapserver's order, each
    /// with its connected Snapclient rows.
    pub groups: Vec<GuiSnapcastGroupFrame>,
    /// The Snapserver's streams.
    pub streams: Vec<GuiSnapcastStreamFrame>,
    /// Whether the local Owner process runs a Snapclient for this machine: the
    /// screen header's Connect to Snapserver toggle paints this fact and flips
    /// it.
    pub play_here: bool,
    /// This machine's Snapclient while play-here is on: its row is marked in
    /// the groups, and the screen shows that it is not connected when the
    /// server lists none.
    pub this_machine: Option<GuiSnapcastThisMachineFrame>,
}

/// One group row (design D8): its name, its stream, its mute state, its group
/// volume, and its connected Snapclients.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiSnapcastGroupFrame {
    /// The row's stable key, which the frame mints and the resolver reads.
    pub key: GuiRowKey,
    /// The Snapserver's group id: the identity every group command carries.
    pub id: String,
    /// The display label: the name the server holds, else its first connected
    /// Snapclient's label.
    pub name: String,
    /// The stream the group plays, by its id (a Snapserver stream's name is
    /// its id), `None` while the server names none.
    pub stream_id: Option<String>,
    pub muted: bool,
    /// The group volume the slider shows, `None` while no connected Snapclient
    /// reports a volume.
    pub volume: Option<i64>,
    /// One row per connected Snapclient.
    pub clients: Vec<GuiSnapcastClientFrame>,
}

/// One Snapclient row (design D8): a connected Snapclient under its group, or
/// a disconnected one in the Offline section.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiSnapcastClientFrame {
    /// The row's stable key, which the frame mints and the resolver reads.
    pub key: GuiRowKey,
    /// The Snapserver's Snapclient id: the identity every Snapclient command
    /// carries.
    pub id: String,
    /// The group the Snapclient belongs to.
    pub group_id: String,
    /// The display label: the configured name, the host name, or the id.
    pub name: String,
    pub volume_percent: Option<i64>,
    pub muted: bool,
    pub latency_ms: Option<i64>,
    /// Whether this is the Snapclient this machine's Owner process runs.
    pub this_machine: bool,
    /// When the server last saw the Snapclient, in whole seconds since the Unix
    /// epoch: a screen that lists it paints the time, `None` for a connected
    /// one.
    pub last_seen_sec: Option<i64>,
}

/// One stream row (design D8): its name (the Snapserver's stream id), its
/// status, the metadata's title, artist, album, and art, and the play controls
/// its properties allow.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiSnapcastStreamFrame {
    /// The row's stable key, which the frame mints and the resolver reads.
    pub key: GuiRowKey,
    /// The Snapserver's stream id, which is the stream's name.
    pub id: String,
    pub status: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub art_url: Option<String>,
    /// The play controls the stream allows, in paint order. A press on one
    /// sends it to the stream.
    pub controls: Vec<StreamControlCommand>,
}

/// This machine's Snapclient (design D8): the id the local Owner's Snapclient
/// registers under, and whether the server lists it as connected.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiSnapcastThisMachineFrame {
    pub id: String,
    pub connected: bool,
}

impl GuiSnapcastFrame {
    /// The frame while Snapcast has no saved setup: the Not-configured state
    /// alone, no address, no rows, and the Connect-to-Snapserver toggle off.
    /// The fresh window's seed, before the first batch arrives.
    #[must_use]
    pub fn not_configured() -> Self {
        Self {
            state: ServiceState::NotConfigured,
            state_label: crate::gui_core::snapcast_state_label(ServiceState::NotConfigured),
            host: None,
            groups: Vec::new(),
            streams: Vec::new(),
            play_here: false,
            this_machine: None,
        }
    }

    /// The group row `key` names.
    #[must_use]
    pub fn group(&self, key: &GuiRowKey) -> Option<&GuiSnapcastGroupFrame> {
        self.groups.iter().find(|group| &group.key == key)
    }

    /// The group whose Snapserver id is `id`.
    #[must_use]
    pub fn group_by_id(&self, id: &str) -> Option<&GuiSnapcastGroupFrame> {
        self.groups.iter().find(|group| group.id == id)
    }

    /// The Snapclient row `key` names, and the group it sits in.
    #[must_use]
    pub fn client(
        &self,
        key: &GuiRowKey,
    ) -> Option<(&GuiSnapcastClientFrame, &GuiSnapcastGroupFrame)> {
        self.groups.iter().find_map(|group| {
            group
                .clients
                .iter()
                .find(|client| &client.key == key)
                .map(|client| (client, group))
        })
    }

    /// The stream row `key` names.
    #[must_use]
    pub fn stream(&self, key: &GuiRowKey) -> Option<&GuiSnapcastStreamFrame> {
        self.streams.iter().find(|stream| &stream.key == key)
    }

    /// Every Snapclient row the frame holds, in paint order.
    pub fn clients(&self) -> impl Iterator<Item = &GuiSnapcastClientFrame> {
        self.groups.iter().flat_map(|group| group.clients.iter())
    }
}
