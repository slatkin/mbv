/// Process policy for the shared Player-owner daemon core.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DaemonRole {
    Local,
    Packaged,
}

/// Owner-local Emby state. Constructing this value never authenticates; the
/// daemon may start even when the configured server is unavailable.
#[derive(Clone, Debug)]
pub struct EmbyOwnerContext {
    pub client: std::sync::Arc<std::sync::Mutex<mbv_emby::EmbyClient>>,
    pub generation: mbv_core::service_runtime::SetupGeneration,
    pub revision: u64,
}

impl EmbyOwnerContext {
    #[must_use]
    pub fn from_client(client: mbv_emby::EmbyClient, revision: u64) -> Self {
        Self {
            client: std::sync::Arc::new(std::sync::Mutex::new(client)),
            generation: mbv_core::service_runtime::SetupGeneration::default(),
            revision,
        }
    }

    /// The runtime one Emby install reads: a client at the values' server and
    /// account, with the given generation and setup revision. Building it
    /// never authenticates.
    #[must_use]
    pub(crate) fn from_values(
        values: &crate::reconciliation::EmbyRuntimeValues,
        config: &mbv_config::Config,
        generation: mbv_core::service_runtime::SetupGeneration,
    ) -> Self {
        let mut client = mbv_emby::EmbyClient::new(config.clone());
        values.apply_to(&mut client);
        Self {
            client: std::sync::Arc::new(std::sync::Mutex::new(client)),
            generation,
            revision: values.revision,
        }
    }
}

/// Owner-local Audiobookshelf state. Constructing this value never
/// authenticates; the daemon may start even when the configured server is
/// unavailable.
///
/// The context carries the API key it was installed with, so every reader of
/// the key takes it from here and not from owner storage (design D5).
#[derive(Clone, Debug)]
pub struct AudiobookshelfOwnerContext {
    pub setup: mbv_config::AudiobookshelfSetup,
    /// The API key of this runtime's credential. Its `Debug` form is redacted.
    pub api_key: mbv_ctrl::ServiceSecret,
    pub device_id: String,
    pub generation: mbv_core::service_runtime::SetupGeneration,
}

impl AudiobookshelfOwnerContext {
    /// The runtime one Audiobookshelf install reads: the values' setup and API
    /// key, the owner's stable device identity, and the given generation.
    #[must_use]
    pub(crate) fn from_values(
        values: crate::reconciliation::AudiobookshelfRuntimeValues,
        generation: mbv_core::service_runtime::SetupGeneration,
    ) -> Self {
        Self {
            setup: values.setup,
            api_key: values.api_key,
            device_id: mbv_emby::device_id(),
            generation,
        }
    }
}

/// Owner-local Subsonic state. Constructing this value never authenticates;
/// the daemon may start even when the configured server is unavailable. The
/// context gates Subsonic item admission only, never the capability: the
/// `subsonic-queue` transport is static, so an Owner with no stored setup
/// still advertises it and can receive its first `ApplyServiceSetup`
/// (add-subsonic-service design D10).
///
/// The context carries the auth it was installed with, so every reader of the
/// credential takes it from here and not from owner storage (design D5).
#[derive(Clone, Debug)]
pub struct SubsonicOwnerContext {
    pub setup: mbv_config::SubsonicSetup,
    /// The credential of this runtime: the stored password on the Local role,
    /// one fixed token and salt pair on the packaged role.
    pub auth: mbv_subsonic::SubsonicAuth,
    pub generation: mbv_core::service_runtime::SetupGeneration,
}

impl SubsonicOwnerContext {
    /// The runtime one Subsonic install reads: the values' setup and auth, and
    /// the given generation.
    #[must_use]
    pub(crate) fn from_values(
        values: crate::reconciliation::SubsonicRuntimeValues,
        generation: mbv_core::service_runtime::SetupGeneration,
    ) -> Self {
        Self {
            setup: values.setup,
            auth: values.auth,
            generation,
        }
    }
}

/// Common startup input for Local and packaged daemons. A context is not
/// `Clone`: it carries the share registry the Local Owner owns for its lifetime.
#[derive(Debug)]
pub struct DaemonStartupContext {
    pub role: DaemonRole,
    pub config: mbv_config::Config,
    pub emby: Option<EmbyOwnerContext>,
    pub audiobookshelf: Option<AudiobookshelfOwnerContext>,
    pub subsonic: Option<SubsonicOwnerContext>,
    /// The Local role's share registry, filled from `config` at Owner start
    /// (change `add-filesystem-service`, design D7). The packaged role holds
    /// none, so packaged `mbvd` has no code path that can share.
    pub filesystem_share: Option<crate::ShareRegistry>,
    /// The `libmpv` IPC socket another process serves, when the daemon runs
    /// against an external host instead of starting its own `mpv` child
    /// (`add-android-tv-app` design D3). `None` keeps the child-process host
    /// every desktop caller uses.
    pub external_mpv_ipc: Option<std::path::PathBuf>,
    /// The in-process stop an embedded caller holds: when it fires, the daemon
    /// shuts down gracefully with no `SIGTERM` (`add-android-tv-app` design
    /// D5). `None` leaves the process's shutdown signals and the Tray Quit
    /// item as the only ways to stop it.
    pub shutdown: Option<crate::DaemonShutdown>,
}

impl DaemonStartupContext {
    /// The runtimes a starting owner holds. Both roles read their Emby runtime
    /// from owner storage, so a packaged `mbvd` with a stored Emby setup starts
    /// its WebSocket and registers as an Emby device with no Client attached
    /// (design D2). The packaged role reads no Audiobookshelf or Subsonic
    /// setup and no Service secret for them: those runtimes arrive later as a
    /// Queue credential (spec *Packaged daemon starts without a Remote
    /// Service*). Only the Local role fills a share registry, and it fills it
    /// from the config here, so the first share after a start needs no applied
    /// setup (change `add-filesystem-service`, design D7).
    #[must_use]
    pub fn new(config: mbv_config::Config, role: DaemonRole) -> Self {
        let (emby, audiobookshelf, subsonic) = match role {
            DaemonRole::Packaged => (
                crate::reconciliation::stored_emby_runtime(&config),
                None,
                None,
            ),
            DaemonRole::Local => crate::reconciliation::stored_runtimes(&config),
        };
        let filesystem_share = (role == DaemonRole::Local).then(|| {
            crate::ShareRegistry::new(
                config.filesystem.folders.clone(),
                config.service_enabled(mbv_config::Service::Filesystem),
            )
        });
        Self {
            role,
            config,
            emby,
            audiobookshelf,
            subsonic,
            filesystem_share,
            external_mpv_ipc: None,
            shutdown: None,
        }
    }
}
