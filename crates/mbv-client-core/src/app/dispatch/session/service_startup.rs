mod audiobookshelf;
mod emby;
mod filesystem;
mod opds;
mod snapcast;
mod subsonic;

pub use self::audiobookshelf::{
    AudiobookshelfCatalogOutcome, AudiobookshelfSetupTestCompletion, start_audiobookshelf_shelves,
};
pub use self::emby::{Completion, EmbySetupTestCompletion, SetupCompletion};
pub use self::snapcast::{
    SnapcastSetupCompletion, SnapcastSetupTestCompletion, SnapcastValidatedCandidate,
};

pub(crate) use self::audiobookshelf::AudiobookshelfCompletion;

pub(in crate::app) use self::audiobookshelf::{
    AudiobookshelfCatalogCompletion, AudiobookshelfCatalogReceiver, AudiobookshelfCompletionKind,
    AudiobookshelfMarkCompletion, AudiobookshelfMarkReceiver, AudiobookshelfSetupCompletion,
    AudiobookshelfStartupReceiver, AudiobookshelfValidatedCandidate, audiobookshelf_client,
    audiobookshelf_setup_and_key, classify_audiobookshelf_failure, start_audiobookshelf,
    start_audiobookshelf_books, start_audiobookshelf_catalog, start_audiobookshelf_mark,
    start_audiobookshelf_setup, start_audiobookshelf_setup_test, start_audiobookshelf_shows,
};
pub(in crate::app) use self::emby::{
    AccountNameReceiver, Startup, StartupReceiver, classify_failure, setup_identity_allows_commit,
    start, start_account_name, start_emby_saved_credential_test, start_emby_setup_test,
    start_saved_credential_setup, start_setup, startup_status,
};
pub(in crate::app) use self::filesystem::{
    FilesystemFolderCompletion, FilesystemFolderReceiver, start_filesystem_folder_read,
};
pub(in crate::app) use self::opds::{
    OpdsSetupCompletion, OpdsSetupRequest, OpdsSetupTestCompletion, OpdsStartupCompletion,
    OpdsStartupReceiver, OpdsValidatedCandidate, classify_opds_failure, start_opds_setup,
    start_opds_setup_test, start_opds_startup,
};
pub(in crate::app) use self::snapcast::{
    SnapcastSetupRequest, start_snapcast_setup_test, start_snapcast_validation,
};
pub(in crate::app) use self::subsonic::{
    SubsonicSetupCompletion, SubsonicSetupRequest, SubsonicSetupTestCompletion,
    SubsonicStartupCompletion, SubsonicStartupReceiver, SubsonicValidatedCandidate,
    SubsonicWorkerStep, classify_subsonic_failure, start_subsonic_folder_load,
    start_subsonic_setup, start_subsonic_setup_test, start_subsonic_startup,
};

use mbv_config::Service;

/// Initial routing uses only validated setup, the `[services]` flags, and local
/// feed subscriptions and Filesystem folders (change `per-source-settings-pages`,
/// design D4; spec `gui-settings-screen` *The screen opens at Services when
/// nothing is set up*, spec `service-independent-startup` *Empty setup opens
/// Services settings*). A configured Remote Service the user turned off asks for
/// nothing, a disabled Feeds Service asks for nothing whatever subscriptions it
/// still holds, and a disabled Filesystem Service asks for nothing whatever
/// folders it still holds, so the screen opens at the Services group's first
/// page. Legacy `[server]` data is intentionally not consulted.
pub(in crate::app) fn should_open_services(config: &crate::app::config::Config) -> bool {
    let remote_enabled = (config.emby_setup.is_some() && config.service_enabled(Service::Emby))
        || (config.audiobookshelf_setup.is_some()
            && config.service_enabled(Service::Audiobookshelf))
        || (config.subsonic_setup.is_some() && config.service_enabled(Service::Subsonic))
        || (config.opds_setup.is_some() && config.service_enabled(Service::Opds));
    let filesystem_has_content =
        config.service_enabled(Service::Filesystem) && !config.filesystem.folders.is_empty();
    !remote_enabled
        && (!config.service_enabled(Service::Feeds) || config.feeds.is_empty())
        && !filesystem_has_content
}

#[cfg(test)]
mod tests {
    use super::*;
    use mbv_config::EmbySetup;
    use rstest::rstest;

    #[test]
    fn empty_setup_is_the_only_initial_services_route() {
        let mut config = crate::app::config::Config::default();
        assert!(should_open_services(&config));

        config.server_url = "https://legacy.example.test".into();
        assert!(should_open_services(&config));

        config.feeds.push(mbv_config::FeedSubscription {
            name: "News".into(),
            url: "https://example.test/feed".into(),
            kind: mbv_queue::FeedKind::Audio,
        });
        assert!(!should_open_services(&config));

        config.feeds.clear();
        config.emby_setup = Some(EmbySetup::new("https://emby.example.test", "user-id"));
        assert!(!should_open_services(&config));
    }

    /// A configuration with `service`'s Remote setup present and its flag set
    /// to `enabled`: the state the Service page's Enable toggle leaves behind.
    fn configured_remote(service: Service, enabled: bool) -> crate::app::config::Config {
        let mut config = crate::app::config::Config::default();
        match service {
            Service::Emby => {
                config.emby_setup = Some(EmbySetup::new("https://emby.example.test", "user-id"));
            }
            Service::Audiobookshelf => {
                config.audiobookshelf_setup = Some(mbv_config::AudiobookshelfSetup::new(
                    "https://abs.example.test",
                ));
            }
            Service::Subsonic => {
                config.subsonic_setup = Some(mbv_config::SubsonicSetup::new(
                    "https://music.example.test",
                    "alice",
                ));
            }
            Service::Opds => {
                config.opds_setup = Some(mbv_config::OpdsSetup::new(
                    "https://read.example.test",
                    "alice",
                ));
            }
            // Feeds and Snapcast hold no remote setup, and Filesystem's setup is
            // its folders (change `add-filesystem-service`, design D2).
            Service::Feeds | Service::Snapcast | Service::Filesystem => {}
        }
        config.set_service_enabled(service, enabled);
        config
    }

    /// Contract (spec `gui-settings-screen` *The screen opens at Services when
    /// nothing is set up*, change `per-source-settings-pages` row 7.1): the rule
    /// keys on enabled Services, so a configured Remote Service the user turned
    /// off still opens the screen at the Services group's first page, and one left on keeps it closed.
    /// One `#[case]` per Service and flag.
    #[rstest]
    #[case::emby_disabled(Service::Emby, false, true)]
    #[case::emby_enabled(Service::Emby, true, false)]
    #[case::audiobookshelf_disabled(Service::Audiobookshelf, false, true)]
    #[case::audiobookshelf_enabled(Service::Audiobookshelf, true, false)]
    #[case::subsonic_disabled(Service::Subsonic, false, true)]
    #[case::subsonic_enabled(Service::Subsonic, true, false)]
    #[case::opds_disabled(Service::Opds, false, true)]
    #[case::opds_enabled(Service::Opds, true, false)]
    fn a_remote_service_counts_once_it_is_enabled(
        #[case] service: Service,
        #[case] enabled: bool,
        #[case] opens: bool,
    ) {
        assert_eq!(
            should_open_services(&configured_remote(service, enabled)),
            opens
        );
    }

    /// Contract (spec `gui-settings-screen` *The screen opens at Services when
    /// nothing is set up*, change `per-source-settings-pages` row 7.1): an
    /// enabled Feeds Service with subscriptions keeps the closed screen, and a
    /// disabled one opens it at the Services group's first page whatever subscriptions remain.
    #[test]
    fn feeds_counts_only_while_it_is_enabled_and_has_subscriptions() {
        let mut config = crate::app::config::Config::default();
        config.feeds.push(mbv_config::FeedSubscription {
            name: "News".into(),
            url: "https://example.test/feed".into(),
            kind: mbv_queue::FeedKind::Audio,
        });
        assert!(!should_open_services(&config));

        config.set_service_enabled(Service::Feeds, false);
        assert!(should_open_services(&config));
    }

    /// Contract (spec `service-independent-startup` *Empty setup opens Services
    /// settings*, scenario *Only Filesystem folders are set up*; change
    /// `add-filesystem-service` task 7.2, design D3): an enabled Filesystem
    /// Service with a folder is content, so the launch keeps its ordinary
    /// navigation; a disabled one asks for nothing whatever folders it holds,
    /// and one with no folder asks for nothing either.
    #[test]
    fn filesystem_counts_only_while_it_is_enabled_and_has_a_folder() {
        let mut config = crate::app::config::Config::default();
        config.filesystem.folders = vec![std::path::PathBuf::from("/music")];
        assert!(!should_open_services(&config));

        config.set_service_enabled(Service::Filesystem, false);
        assert!(should_open_services(&config));

        config.set_service_enabled(Service::Filesystem, true);
        config.filesystem.folders.clear();
        assert!(should_open_services(&config));
    }
}
