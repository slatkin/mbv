use crate::app::state::queue_view::QueueView;
use crate::app::state::service_runtime::{
    AudiobookshelfRuntime, EmbyRuntime, FilesystemRuntime, OpdsRuntime, SnapcastRuntime,
    SubsonicRuntime,
};
use mbv_ctrl::player::PlayerEvent;
use mbv_player::PlayerProxy;
use mbv_ui_model::feed::IdleFeed;
use mbv_ws::WsEvent;
use std::sync::{Arc, Mutex, mpsc};

pub(in crate::app) struct AppInit {
    pub(in crate::app) config: Arc<Mutex<crate::app::config::Config>>,
    pub(in crate::app) emby_runtime: EmbyRuntime,
    pub(in crate::app) audiobookshelf_runtime: AudiobookshelfRuntime,
    pub(in crate::app) snapcast_runtime: SnapcastRuntime,
    pub(in crate::app) subsonic_runtime: SubsonicRuntime,
    pub(in crate::app) opds_runtime: OpdsRuntime,
    pub(in crate::app) filesystem_runtime: FilesystemRuntime,
    pub(in crate::app) player: PlayerProxy,
    pub(in crate::app) player_rx: mpsc::Receiver<PlayerEvent>,
    pub(in crate::app) ws_rx: mpsc::Receiver<WsEvent>,
    pub(in crate::app) transport_rx: mpsc::Receiver<mbv_ctrl::TransportCommand>,
    pub(in crate::app) ws_send_tx: Option<mbv_ws::WsSender>,
    pub(in crate::app) audiobookshelf_socket_rx:
        mpsc::Receiver<mbv_audiobookshelf::socket::SocketEvent>,
    pub(in crate::app) audiobookshelf_socket_tx: Option<mpsc::Sender<()>>,
    pub(in crate::app) audiobookshelf_socket_generation:
        Option<mbv_core::service_runtime::SetupGeneration>,
    pub(in crate::app) local_view: QueueView,
    pub(in crate::app) remote_view: Option<QueueView>,
    pub(in crate::app) system_notifications: bool,
    pub(in crate::app) image_protocol: Option<String>,
    pub(in crate::app) image_protocol_enabled: bool,
    pub(in crate::app) hidden_libraries: Vec<String>,
    pub(in crate::app) library_routes: std::collections::BTreeMap<String, String>,
    pub(in crate::app) music_levels: Vec<String>,
    pub(in crate::app) use_nerd_fonts: bool,
    pub(in crate::app) indicator_style: mbv_ui_model::indicators::IndicatorStyle,
    pub(in crate::app) image_cache_size: usize,
    pub(in crate::app) image_decode: mbv_images::ImageDecode,
    pub(in crate::app) visualizer_glyph: String,
    pub(in crate::app) card_image_tx: mpsc::Sender<(String, mbv_images::ImageFetchOutcome)>,
    pub(in crate::app) card_image_rx: mpsc::Receiver<(String, mbv_images::ImageFetchOutcome)>,
    pub(in crate::app) channels: super::runtime_channels::RuntimeChannels,
    pub(in crate::app) inbox: crate::app::inbox::AppInbox,
    pub(in crate::app) idle_feed: Option<IdleFeed>,
}
