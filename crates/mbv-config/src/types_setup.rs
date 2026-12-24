// Service setup types for `Config`. Included into `config`'s module scope
// (see `config.rs`), so callers reach them as `crate::…`.

/// The one form of a Service server URL that mbv compares and stores: the
/// value without outer whitespace and without one trailing slash.
///
/// Every Service setup and every Queue credential passes through it, so two
/// spellings of one server compare equal (design D2 of
/// `mbvd-queue-credentials`).
#[must_use]
pub fn normalize_server_url(server_url: &str) -> String {
    server_url.trim().trim_end_matches('/').to_string()
}

/// Whether two server URLs name the same server once each is normalized.
#[must_use]
pub fn same_server_url(a: &str, b: &str) -> bool {
    normalize_server_url(a) == normalize_server_url(b)
}

/// Emby-specific setup (server URL + user ID) stored in config.toml `[server]`.
///
/// The corresponding API token is stored separately in a per-Service mode-0600
/// secret file, never in config.toml. The flat `server_url`/`username`/
/// `password`/`api_key` fields on `Config` serve backward compat during
/// migration and will be removed once all callers go through `EmbySetup`
/// and runtime service state.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EmbySetup {
    pub server_url: String,
    pub user_id: String,
    /// The Emby account's display name, as the server reported it at the
    /// credential exchange (change `per-source-settings-pages`): the settings
    /// page's username field shows it. The password is never stored.
    #[serde(default)]
    pub username: String,
    #[serde(default = "default_emby_setup_revision")]
    pub revision: u64,
}

const fn default_emby_setup_revision() -> u64 {
    1
}

impl EmbySetup {
    pub fn new(server_url: impl Into<String>, user_id: impl Into<String>) -> Self {
        Self {
            server_url: normalize_server_url(&server_url.into()),
            user_id: user_id.into().trim().to_string(),
            username: String::new(),
            revision: default_emby_setup_revision(),
        }
    }

    /// The setup with `username` as the account's display name, as the
    /// credential exchange builds it.
    #[must_use]
    pub fn with_username(mut self, username: impl Into<String>) -> Self {
        self.username = username.into().trim().to_string();
        self
    }
}

/// Audiobookshelf-specific setup persisted in config.toml. The API key is a
/// Service secret and is deliberately not part of this record.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AudiobookshelfSetup {
    pub server_url: String,
    #[serde(default = "default_audiobookshelf_setup_revision")]
    pub revision: u64,
}

const fn default_audiobookshelf_setup_revision() -> u64 {
    1
}

impl Default for AudiobookshelfSetup {
    fn default() -> Self {
        Self {
            server_url: String::new(),
            revision: default_audiobookshelf_setup_revision(),
        }
    }
}

impl AudiobookshelfSetup {
    pub fn new(server_url: impl Into<String>) -> Self {
        Self {
            server_url: normalize_server_url(&server_url.into()),
            revision: default_audiobookshelf_setup_revision(),
        }
    }
}

/// Subsonic-specific setup persisted in config.toml `[subsonic]` (change
/// `add-subsonic-service`, design D8). The password is a Service secret and is
/// deliberately not part of this record: every request rebuilds its token from
/// that secret and a fresh salt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SubsonicSetup {
    pub server_url: String,
    /// The Subsonic account name every request carries beside the token.
    pub username: String,
    #[serde(default = "default_subsonic_setup_revision")]
    pub revision: u64,
}

const fn default_subsonic_setup_revision() -> u64 {
    1
}

impl Default for SubsonicSetup {
    fn default() -> Self {
        Self {
            server_url: String::new(),
            username: String::new(),
            revision: default_subsonic_setup_revision(),
        }
    }
}

impl SubsonicSetup {
    pub fn new(server_url: impl Into<String>, username: impl Into<String>) -> Self {
        Self {
            server_url: normalize_server_url(&server_url.into()),
            username: username.into().trim().to_string(),
            revision: default_subsonic_setup_revision(),
        }
    }
}

/// OPDS-specific setup persisted in config.toml `[opds]` (change
/// `add-opds-ebook-reader`, design D3). The password is a Service secret and is
/// deliberately not part of this record: it lives only in the mode-0600
/// `<opds secret path>` file. `server_url` accepts either the base origin
/// (`https://read.example.test`) or an explicit `/opds` path
/// (`https://read.example.test/opds`); resolving the root feed from it belongs
/// to the OPDS client.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OpdsSetup {
    pub server_url: String,
    /// The OPDS account name every HTTP Basic request carries beside the
    /// password.
    pub username: String,
    #[serde(default = "default_opds_setup_revision")]
    pub revision: u64,
}

const fn default_opds_setup_revision() -> u64 {
    1
}

impl Default for OpdsSetup {
    fn default() -> Self {
        Self {
            server_url: String::new(),
            username: String::new(),
            revision: default_opds_setup_revision(),
        }
    }
}

impl OpdsSetup {
    pub fn new(server_url: impl Into<String>, username: impl Into<String>) -> Self {
        Self {
            server_url: normalize_server_url(&server_url.into()),
            username: username.into().trim().to_string(),
            revision: default_opds_setup_revision(),
        }
    }
}

/// The reading font size a `[reader]` table without `epub_font_size_px`
/// resolves to.
pub const DEFAULT_EPUB_FONT_SIZE_PX: u16 = 18;

/// The smallest reading font size a `[reader]` table may name.
pub const MIN_EPUB_FONT_SIZE_PX: u16 = 12;

/// The largest reading font size a `[reader]` table may name.
pub const MAX_EPUB_FONT_SIZE_PX: u16 = 32;

/// The page zoom a `[reader]` table without `page_zoom_percent` resolves to.
pub const DEFAULT_PAGE_ZOOM_PERCENT: u16 = 100;

/// The smallest page zoom a `[reader]` table may name.
pub const MIN_PAGE_ZOOM_PERCENT: u16 = 50;

/// The largest page zoom a `[reader]` table may name.
pub const MAX_PAGE_ZOOM_PERCENT: u16 = 300;

/// The EPUB reading theme, serialized as its lowercase name in `[reader]`
/// (change `add-opds-ebook-reader`, design D3). A closed set, so a typo fails
/// at the config layer instead of reaching the renderer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReaderTheme {
    #[default]
    Default,
    Sepia,
    Light,
}

impl ReaderTheme {
    /// The `epub_theme` TOML string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Sepia => "sepia",
            Self::Light => "light",
        }
    }

    /// The `ReaderTheme` an `epub_theme` TOML string names. An unrecognized
    /// value answers `None`, leaving the caller on its default.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "default" => Some(Self::Default),
            "sepia" => Some(Self::Sepia),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

/// How a rendered PDF/CBZ page fills the reading pane, serialized as its
/// `snake_case` name in `[reader]` (change `add-opds-ebook-reader`, design D3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageFitMode {
    #[default]
    FitWidth,
    FitHeight,
    Custom,
}

impl PageFitMode {
    /// The `page_fit_mode` TOML string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FitWidth => "fit_width",
            Self::FitHeight => "fit_height",
            Self::Custom => "custom",
        }
    }

    /// The `PageFitMode` a `page_fit_mode` TOML string names. An unrecognized
    /// value answers `None`, leaving the caller on its default.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "fit_width" => Some(Self::FitWidth),
            "fit_height" => Some(Self::FitHeight),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

/// The OPDS reader's display preferences from `[reader]` (change
/// `add-opds-ebook-reader`, design D3). They name no server item, so they
/// survive an OPDS replacement and removal; every read clamps them into the
/// range the renderer accepts ([`ReaderSettings::clamped`]), so a hand-edited
/// `config.toml` cannot push the reader off its scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReaderSettings {
    pub epub_font_size_px: u16,
    pub epub_theme: ReaderTheme,
    pub page_fit_mode: PageFitMode,
    pub page_zoom_percent: u16,
}

impl Default for ReaderSettings {
    fn default() -> Self {
        Self {
            epub_font_size_px: DEFAULT_EPUB_FONT_SIZE_PX,
            epub_theme: ReaderTheme::default(),
            page_fit_mode: PageFitMode::default(),
            page_zoom_percent: DEFAULT_PAGE_ZOOM_PERCENT,
        }
    }
}

impl ReaderSettings {
    /// These settings with the font size and page zoom inside their accepted
    /// ranges. Both the parser and every writer pass through it, so a stored
    /// value outside the range reads back as the nearest accepted one.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        self.epub_font_size_px = self
            .epub_font_size_px
            .clamp(MIN_EPUB_FONT_SIZE_PX, MAX_EPUB_FONT_SIZE_PX);
        self.page_zoom_percent = self
            .page_zoom_percent
            .clamp(MIN_PAGE_ZOOM_PERCENT, MAX_PAGE_ZOOM_PERCENT);
        self
    }
}

/// The Snapcast control port a setup form leaves empty resolves to.
pub const DEFAULT_SNAPCAST_PORT: u16 = 1780;

/// The Snapcast streaming port a snapclient connects to when the setup
/// names no explicit `snapclient_port`.
pub const DEFAULT_SNAPCLIENT_PORT: u16 = 1704;

/// The `snapclient --mixer` value (change `snapclient-local-options`,
/// design D1). A closed set, so a typo fails at the config layer instead of
/// at spawn time. Serialized as its lowercase name in the `[snapcast]`
/// table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mixer {
    Software,
    Hardware,
    Script,
    /// No volume control from `snapclient`.
    None,
}

impl Mixer {
    /// The `--mixer` argument value, and the `snapclient_mixer` TOML
    /// string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Software => "software",
            Self::Hardware => "hardware",
            Self::Script => "script",
            Self::None => "none",
        }
    }

    /// The `Mixer` a `snapclient_mixer` TOML string names. An unrecognized
    /// value answers `None`, leaving `snapclient` on its built-in default.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "software" => Some(Self::Software),
            "hardware" => Some(Self::Hardware),
            "script" => Some(Self::Script),
            "none" => Some(Self::None),
            _ => None,
        }
    }
}

/// The largest local device latency the GUI's latency field accepts, in
/// milliseconds. `snapclient --latency` adds that many milliseconds of buffer
/// to the ALSA output, so a value past two seconds is a mistake, not a
/// setting: the field rejects it and keeps the saved value.
pub const MAX_SNAPCLIENT_LATENCY_MS: u32 = 2_000;

/// The `snapclient --player` value: which audio backend the local Snapclient
/// drives. A closed set, so a typo fails at the config layer instead of at
/// spawn time. Serialized as its lowercase name in the `[snapcast]` table.
///
/// The soundcard and latency options apply only to the ALSA player: snapclient's
/// pulse player ignores both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Player {
    /// The PulseAudio/PipeWire player, snapclient's default backend.
    #[default]
    Pulse,
    /// The ALSA player, the one backend that applies `--soundcard` and
    /// `--latency`.
    Alsa,
}

impl Player {
    /// The `--player` argument value, and the `snapclient_player` TOML
    /// string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pulse => "pulse",
            Self::Alsa => "alsa",
        }
    }

    /// The `Player` a `snapclient_player` TOML string names. An unrecognized
    /// value answers `None`, so the caller falls back to the default.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pulse" => Some(Self::Pulse),
            "alsa" => Some(Self::Alsa),
            _ => None,
        }
    }
}

/// Snapcast setup persisted in config.toml `[snapcast]` (change
/// `add-snapcast-service`, design D7). There is no secret file: the
/// Snapcast API is unauthenticated. An absent `snapclient_host` resolves
/// to `host` and an absent `snapclient_port` to 1704; both resolutions
/// happen only in [`SnapcastSetup::snapclient_address`].
///
/// `snapclient_player`, `snapclient_mixer`, `snapclient_soundcard`, and
/// `snapclient_latency_ms` are the local `snapclient` options (change
/// `snapclient-local-options`): per-machine preferences. The player is always
/// known — an absent or unrecognized `snapclient_player` is
/// [`Player::Pulse`] — while the other three are `None` when they are absent
/// from the launched command line. The soundcard and the latency apply only
/// under [`Player::Alsa`]; their saved values stay in the record so switching
/// back re-applies them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapcastSetup {
    pub host: String,
    pub port: u16,
    pub play_here: bool,
    pub snapclient_host: Option<String>,
    pub snapclient_port: Option<u16>,
    pub snapclient_player: Player,
    pub snapclient_mixer: Option<Mixer>,
    pub snapclient_soundcard: Option<String>,
    pub snapclient_latency_ms: Option<u32>,
    /// TLS for both connections (change `add-snapcast-wss`): `Some` connects
    /// the control connection over `wss://` and streams the Snapclient over
    /// `wss://`; `None` is plaintext.
    pub tls: Option<crate::SnapcastTls>,
    pub revision: u64,
}

impl SnapcastSetup {
    pub fn new(host: impl Into<String>) -> Self {
        Self {
            host: host.into().trim().to_string(),
            port: DEFAULT_SNAPCAST_PORT,
            play_here: false,
            snapclient_host: None,
            snapclient_port: None,
            snapclient_player: Player::Pulse,
            snapclient_mixer: None,
            snapclient_soundcard: None,
            snapclient_latency_ms: None,
            tls: None,
            revision: 1,
        }
    }

    /// The `host:port` endpoint a local snapclient connects to: the
    /// explicit snapclient fields when set, otherwise `host` and the
    /// Snapcast streaming port 1704 — or, with TLS, the setup's own port,
    /// because the Snapserver serves its TLS stream on the HTTPS listener
    /// (change `add-snapcast-wss`, design D3).
    #[must_use]
    pub fn snapclient_address(&self) -> String {
        let host = self
            .snapclient_host
            .as_deref()
            .filter(|host| !host.is_empty())
            .unwrap_or(&self.host);
        let default_port = if self.tls.is_some() {
            self.port
        } else {
            DEFAULT_SNAPCLIENT_PORT
        };
        let port = self.snapclient_port.unwrap_or(default_port);
        mbv_net::host_endpoint(host, port)
    }

    /// True when both records name the same setup, ignoring `revision`.
    pub(crate) fn matches_content(&self, other: &Self) -> bool {
        self.host == other.host
            && self.port == other.port
            && self.play_here == other.play_here
            && self.snapclient_host == other.snapclient_host
            && self.snapclient_port == other.snapclient_port
            && self.snapclient_player == other.snapclient_player
            && self.snapclient_mixer == other.snapclient_mixer
            && self.snapclient_soundcard == other.snapclient_soundcard
            && self.snapclient_latency_ms == other.snapclient_latency_ms
            && self.tls == other.tls
    }
}
