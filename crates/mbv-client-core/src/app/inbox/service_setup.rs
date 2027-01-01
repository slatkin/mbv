//! The typed readers of the one-shot setup and startup answers in `AppInbox`
//! (change `event-driven-core-mailbox`, row 2.2j). Each reader takes one worker
//! kind's `ServiceSetupEvent` variant and returns its token with its answer.

use super::AppInbox;
use crate::app::dispatch::session::service_startup::{
    AudiobookshelfCatalogCompletion, AudiobookshelfCompletion, AudiobookshelfMarkCompletion,
    AudiobookshelfValidatedCandidate, Completion, EmbySetupCandidate, FilesystemFolderCompletion,
    OpdsStartupCompletion, OpdsValidatedCandidate, SnapcastValidatedCandidate,
    SubsonicStartupCompletion, SubsonicValidatedCandidate,
};
use crate::app::inbox::AppEvent;
use crate::app::state::service_setup::{ServiceSetupEvent, SetupService, WorkerAnswer};

impl AppInbox {
    /// The next Emby startup answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_emby_startup(&mut self) -> Option<(u64, WorkerAnswer<Completion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::EmbyStartup(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Emby account-name answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_emby_account_name(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<Option<String>>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::EmbyAccountName(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Audiobookshelf startup answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_audiobookshelf_startup(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<AudiobookshelfCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::AudiobookshelfStartup(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Audiobookshelf catalog answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_audiobookshelf_catalog(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<AudiobookshelfCatalogCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::AudiobookshelfCatalog(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Audiobookshelf mark answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_audiobookshelf_mark(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<AudiobookshelfMarkCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::AudiobookshelfMark(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Subsonic startup answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_subsonic_startup(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<SubsonicStartupCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::SubsonicStartup(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next OPDS startup answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_opds_startup(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<OpdsStartupCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::OpdsStartup(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Filesystem folder read answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_filesystem_folder(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<FilesystemFolderCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::FilesystemFolder(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Emby Save answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_emby_save(
        &mut self,
    ) -> Option<(
        u64,
        WorkerAnswer<Result<EmbySetupCandidate, mbv_emby::EmbyError>>,
    )> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::EmbySave(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Audiobookshelf Save answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_audiobookshelf_save(
        &mut self,
    ) -> Option<(
        u64,
        WorkerAnswer<
            Result<AudiobookshelfValidatedCandidate, mbv_audiobookshelf::AudiobookshelfError>,
        >,
    )> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::AudiobookshelfSave(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Subsonic Save answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_subsonic_save(
        &mut self,
    ) -> Option<(
        u64,
        WorkerAnswer<Result<SubsonicValidatedCandidate, mbv_subsonic::SubsonicError>>,
    )> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::SubsonicSave(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next OPDS Save answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_opds_save(
        &mut self,
    ) -> Option<(
        u64,
        WorkerAnswer<Result<OpdsValidatedCandidate, mbv_opds::OpdsError>>,
    )> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::OpdsSave(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Snapcast Save answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_snapcast_save(
        &mut self,
    ) -> Option<(
        u64,
        WorkerAnswer<Result<SnapcastValidatedCandidate, mbv_snapcast::SnapcastError>>,
    )> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::SnapcastSave(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Test answer of `service` with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_setup_test(
        &mut self,
        service: SetupService,
    ) -> Option<(u64, WorkerAnswer<Result<(), String>>)> {
        self.next_service_setup(|event| match event {
            ServiceSetupEvent::SetupTest(owner, token, answer) if owner == service => {
                Ok((token, *answer))
            }
            event => Err(event),
        })
    }

    /// The first one-shot worker answer that `extract` accepts. Ready events
    /// move to `deferred` first.
    fn next_service_setup<T>(
        &mut self,
        extract: impl Fn(ServiceSetupEvent) -> Result<T, ServiceSetupEvent>,
    ) -> Option<T> {
        self.collect_ready();
        self.take_deferred(|event| {
            if let AppEvent::ServiceSetup(setup) = event {
                extract(setup).map_err(AppEvent::ServiceSetup)
            } else {
                Err(event)
            }
        })
    }
}
