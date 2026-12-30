use crate::app::dispatch::session::service_startup::{
    AccountNameReceiver, AudiobookshelfCatalogReceiver, AudiobookshelfMarkReceiver,
    AudiobookshelfSetupCompletion, AudiobookshelfSetupTestCompletion,
    AudiobookshelfStartupReceiver, EmbySetupTestCompletion, FilesystemFolderReceiver,
    OpdsSetupCompletion, OpdsSetupTestCompletion, OpdsStartupReceiver, SetupCompletion,
    SnapcastSetupCompletion, SnapcastSetupTestCompletion, StartupReceiver, SubsonicSetupCompletion,
    SubsonicSetupTestCompletion, SubsonicStartupReceiver,
};
use crate::app::dispatch::session::services_forms::{
    AudiobookshelfSetupForm, EmbySetupForm, OpdsSetupForm, SnapcastSetupForm, SubsonicSetupForm,
};
use std::sync::mpsc;

/// A Service's config and generation queued for a startup attempt.
pub(in crate::app) struct StartupRequest {
    pub(in crate::app) config: crate::app::config::Config,
    pub(in crate::app) generation: mbv_core::service_runtime::SetupGeneration,
}

/// The Subsonic setup validation seam (change `add-subsonic-service`, task
/// 8.3): a submit hands it the typed values, the attempt generation, and the
/// rollback target, and it validates the connection off the core thread.
/// Production builds it over `service_startup::start_subsonic_setup`; a test
/// installs its own stub, so no test opens a real connection to the server a
/// form names.
pub(in crate::app) type SubsonicSetupValidation = Box<
    dyn Fn(
            crate::app::dispatch::session::service_startup::SubsonicSetupRequest,
        ) -> std::sync::mpsc::Receiver<
            crate::app::dispatch::session::service_startup::SubsonicSetupCompletion,
        > + Send,
>;

/// The Subsonic setup Test seam (the Service page's Test button), as
/// [`App::emby_setup_test`] is for Emby.
pub(in crate::app) type SubsonicSetupTest = Box<
    dyn Fn(
            String,
            String,
            String,
        ) -> std::sync::mpsc::Receiver<
            crate::app::dispatch::session::service_startup::SubsonicSetupTestCompletion,
        > + Send,
>;

/// The Subsonic Music folder load seam (design D1 of `add-subsonic-service`):
/// every path that reaches Ready hands it the committed config and the
/// generation the gate holds, and it lists the server's Music folders off the
/// core thread. Production builds it over
/// `service_startup::start_subsonic_folder_load`; a test installs its own
/// answer, so the folders a commit lists land without a request.
pub(in crate::app) type SubsonicFolderLoad = Box<
    dyn Fn(
            crate::app::config::Config,
            mbv_core::service_runtime::SetupGeneration,
        ) -> SubsonicStartupReceiver
        + Send,
>;

/// The Filesystem folder read seam (change `add-filesystem-service`, design
/// D3): the launch and every enable hands it the added folders and the
/// generation the runtime holds, and it reports whether each folder can be read
/// off the core thread. Production builds it over
/// `service_startup::start_filesystem_folder_read`; a test answers it with the
/// folders it names, so no test reads a real path.
pub(in crate::app) type FilesystemFolderRead = Box<
    dyn Fn(
            Vec<std::path::PathBuf>,
            mbv_core::service_runtime::SetupGeneration,
        ) -> FilesystemFolderReceiver
        + Send,
>;

/// One Filesystem Music folder read (change `add-filesystem-service`, design
/// D4): the library folder as its root, and the folder the read lists. It
/// answers the rows `mbv-filesystem` maps for that folder.
pub(in crate::app) type FilesystemFolderReadFn<T> = std::sync::Arc<
    dyn Fn(&std::path::Path, &std::path::Path) -> Result<Vec<T>, mbv_filesystem::FilesystemError>
        + Send
        + Sync,
>;

/// The Filesystem group read: the library folder as its root, and the
/// `[filesystem.music] levels` list the shape is read with.
pub(in crate::app) type FilesystemGroupsReadFn = std::sync::Arc<
    dyn Fn(
            &std::path::Path,
            &[String],
        ) -> Result<Vec<mbv_music_model::MusicGroup>, mbv_filesystem::FilesystemError>
        + Send
        + Sync,
>;

/// The Filesystem cover read: the album folder, and the album's first track
/// when its read found one. It answers where the album's cover is, the folder
/// image first and the track's embedded picture otherwise.
pub(in crate::app) type FilesystemCoverReadFn = std::sync::Arc<
    dyn Fn(&std::path::Path, Option<&std::path::Path>) -> Option<mbv_filesystem::Cover>
        + Send
        + Sync,
>;

/// The Filesystem plain-folder read: the library folder as its root, and the
/// directory to list immediately (sub-folders and audio tracks, no recursion).
pub(in crate::app) type FilesystemFolderEntriesReadFn = std::sync::Arc<
    dyn Fn(
            &std::path::Path,
            &std::path::Path,
        ) -> Result<mbv_filesystem::FolderListing, mbv_filesystem::FilesystemError>
        + Send
        + Sync,
>;

/// The Filesystem Music folder reads (change `add-filesystem-service`, design
/// D4): the disk reads a Music destination makes, each off the core thread.
/// Every read takes the library folder as its root, so the ids it answers stay
/// inside the library. Production builds them over the `mbv_filesystem` mapping
/// functions; a test answers them with the rows it names, so no test reads a
/// real path. The value is a plain cloneable seam, so a worker thread holds its
/// own copy and no read ever runs on the core thread.
#[derive(Clone)]
pub(in crate::app) struct FilesystemMusicReads {
    /// The group rows of a library folder, in the shape `levels` names.
    pub(in crate::app) groups: FilesystemGroupsReadFn,
    /// The album rows of one group folder (the library folder itself in the
    /// album-only shape).
    pub(in crate::app) albums: FilesystemFolderReadFn<mbv_music_model::MusicAlbum>,
    /// The track rows of one album folder, in disc and then track order.
    pub(in crate::app) tracks: FilesystemFolderReadFn<mbv_music_model::MusicTrack>,
    /// One album folder's cover, resolved off the core thread with the album's
    /// first track.
    pub(in crate::app) covers: FilesystemCoverReadFn,
    /// One directory's immediate sub-folders and audio tracks for plain folder
    /// view.
    pub(in crate::app) folder_entries: FilesystemFolderEntriesReadFn,
    /// Recursive audio tracks under one directory for plain folder view
    /// playback.
    pub(in crate::app) folder_tracks: FilesystemFolderReadFn<mbv_music_model::MusicTrack>,
}

impl FilesystemMusicReads {
    /// The reads a real disk answers: the `mbv_filesystem` folder mapping.
    #[must_use]
    pub(in crate::app) fn disk() -> Self {
        Self {
            groups: std::sync::Arc::new(mbv_filesystem::music_groups),
            albums: std::sync::Arc::new(mbv_filesystem::music_albums),
            tracks: std::sync::Arc::new(mbv_filesystem::album_tracks),
            covers: std::sync::Arc::new(mbv_filesystem::album_cover),
            folder_entries: std::sync::Arc::new(mbv_filesystem::folder_entries),
            folder_tracks: std::sync::Arc::new(mbv_filesystem::folder_tracks),
        }
    }

    /// The reads that answer no row and touch no disk, for a stub session. A
    /// test that drives a Music read installs its own answer.
    #[must_use]
    pub(in crate::app) fn nothing() -> Self {
        Self {
            groups: std::sync::Arc::new(|_root, _levels| Ok(Vec::new())),
            albums: std::sync::Arc::new(|_root, _dir| Ok(Vec::new())),
            tracks: std::sync::Arc::new(|_root, _album| Ok(Vec::new())),
            covers: std::sync::Arc::new(|_album, _first_track| None),
            folder_entries: std::sync::Arc::new(|_root, _dir| {
                Ok(mbv_filesystem::FolderListing::default())
            }),
            folder_tracks: std::sync::Arc::new(|_root, _dir| Ok(Vec::new())),
        }
    }
}

impl std::fmt::Debug for FilesystemMusicReads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FilesystemMusicReads")
    }
}

/// The OPDS setup validation seam (change `add-opds-ebook-reader`, task 5.1):
/// a submit hands it the typed values, the attempt generation, and the rollback
/// target, and it validates the catalog off the core thread. Production builds
/// it over `service_startup::start_opds_setup`; a test installs its own stub,
/// so no test opens a real connection to the server a form names.
pub(in crate::app) type OpdsSetupValidation = Box<
    dyn Fn(
            crate::app::dispatch::session::service_startup::OpdsSetupRequest,
        )
            -> mpsc::Receiver<crate::app::dispatch::session::service_startup::OpdsSetupCompletion>
        + Send,
>;

/// The OPDS setup Test seam (the Service page's Test button), as
/// [`SubsonicSetupTest`] is for Subsonic.
pub(in crate::app) type OpdsSetupTest = Box<
    dyn Fn(
            String,
            String,
            String,
        ) -> mpsc::Receiver<
            crate::app::dispatch::session::service_startup::OpdsSetupTestCompletion,
        > + Send,
>;

/// Startup, setup, and replacement state for the remote Services.
pub(in crate::app) struct ServiceSetup {
    /// Worker for an Emby startup attempt, initial or retried.
    pub(in crate::app) emby_startup_rx: Option<StartupReceiver>,
    /// Config and generation queued for Emby startup.
    pub(in crate::app) emby_startup_request: Option<StartupRequest>,
    /// Worker reading the saved account's name for a launch that attached
    /// with a cached Emby client and so ran no startup worker.
    pub(in crate::app) emby_account_name_rx: Option<AccountNameReceiver>,
    /// Worker for an Audiobookshelf startup attempt, initial or retried.
    pub(in crate::app) audiobookshelf_startup_rx: Option<AudiobookshelfStartupReceiver>,
    /// Config and generation queued for Audiobookshelf startup.
    pub(in crate::app) audiobookshelf_startup_request: Option<StartupRequest>,
    /// Result channel for loading the Audiobookshelf catalog.
    pub(in crate::app) audiobookshelf_catalog_rx: Option<AudiobookshelfCatalogReceiver>,
    /// Result channel for a finished-state mark worker (design D5).
    pub(in crate::app) audiobookshelf_mark_rx: Option<AudiobookshelfMarkReceiver>,
    /// Result channel for testing Audiobookshelf credentials.
    pub(in crate::app) audiobookshelf_test_rx: Option<AudiobookshelfStartupReceiver>,
    /// Result channel for an Audiobookshelf setup Test (the Service page's
    /// Test button), whose typed values are checked without a save.
    pub(in crate::app) audiobookshelf_test_setup_rx:
        Option<mpsc::Receiver<AudiobookshelfSetupTestCompletion>>,
    /// Result channel for saving Audiobookshelf setup.
    pub(in crate::app) audiobookshelf_setup_rx:
        Option<mpsc::Receiver<AudiobookshelfSetupCompletion>>,
    /// Active Emby setup form, if one is open.
    pub(in crate::app) emby_setup_form: Option<EmbySetupForm>,
    /// Active Audiobookshelf setup form, if one is open.
    pub(in crate::app) audiobookshelf_setup_form: Option<AudiobookshelfSetupForm>,
    /// Result channel for completing Emby setup.
    pub(in crate::app) emby_setup_rx: Option<mpsc::Receiver<SetupCompletion>>,
    /// Result channel for an Emby setup Test (the Service page's Test
    /// button), whose typed values are checked without a save.
    pub(in crate::app) emby_test_rx: Option<mpsc::Receiver<EmbySetupTestCompletion>>,
    /// Result channel for a Subsonic setup validation.
    pub(in crate::app) subsonic_setup_rx: Option<mpsc::Receiver<SubsonicSetupCompletion>>,
    /// Result channel for a Subsonic setup Test (the Service page's Test
    /// button, task 8.3), whose typed values are checked without a save.
    pub(in crate::app) subsonic_test_rx: Option<mpsc::Receiver<SubsonicSetupTestCompletion>>,
    /// Worker for a Subsonic startup attempt.
    pub(in crate::app) subsonic_startup_rx: Option<SubsonicStartupReceiver>,
    /// Config and generation queued for Subsonic startup.
    pub(in crate::app) subsonic_startup_request: Option<StartupRequest>,
    /// Active Subsonic setup form, if one is open.
    pub(in crate::app) subsonic_setup_form: Option<SubsonicSetupForm>,
    /// Worker for a Filesystem folder read, which the launch and every enable
    /// issue.
    pub(in crate::app) filesystem_folder_rx: Option<FilesystemFolderReceiver>,
    /// Result channel for an OPDS setup validation.
    pub(in crate::app) opds_setup_rx: Option<mpsc::Receiver<OpdsSetupCompletion>>,
    /// Result channel for an OPDS setup Test (the Service page's Test button),
    /// whose typed values are checked without a save.
    pub(in crate::app) opds_test_rx: Option<mpsc::Receiver<OpdsSetupTestCompletion>>,
    /// Worker for an OPDS startup attempt.
    pub(in crate::app) opds_startup_rx: Option<OpdsStartupReceiver>,
    /// Config and generation queued for OPDS startup.
    pub(in crate::app) opds_startup_request: Option<StartupRequest>,
    /// Active OPDS setup form, if one is open.
    pub(in crate::app) opds_setup_form: Option<OpdsSetupForm>,
    /// Active Snapcast setup form, if one is open.
    pub(in crate::app) snapcast_setup_form: Option<SnapcastSetupForm>,
    /// Result channel for validating Snapcast setup.
    pub(in crate::app) snapcast_setup_rx: Option<mpsc::Receiver<SnapcastSetupCompletion>>,
    /// Result channel for a Snapcast setup Test (the Service page's Test
    /// button), whose typed values are checked without a save.
    pub(in crate::app) snapcast_test_rx: Option<mpsc::Receiver<SnapcastSetupTestCompletion>>,
    /// How many times this run saved Emby's setup or confirmed its removal
    /// (change `unify-service-setup-lifecycle`, design D4): the window has no
    /// page load, so it refills the setup fields when this rises. It is not
    /// the setup revision.
    pub(in crate::app) emby_saved_count: u64,
    /// Audiobookshelf's count, as [`Self::emby_saved_count`] is Emby's.
    pub(in crate::app) audiobookshelf_saved_count: u64,
    /// Subsonic's count, as [`Self::emby_saved_count`] is Emby's.
    pub(in crate::app) subsonic_saved_count: u64,
    /// OPDS's count, as [`Self::emby_saved_count`] is Emby's.
    pub(in crate::app) opds_saved_count: u64,
    /// Snapcast's count, as [`Self::emby_saved_count`] is Emby's.
    pub(in crate::app) snapcast_saved_count: u64,
}

impl ServiceSetup {
    pub(in crate::app) fn new() -> Self {
        Self {
            emby_startup_rx: None,
            emby_startup_request: None,
            emby_account_name_rx: None,
            audiobookshelf_startup_rx: None,
            audiobookshelf_startup_request: None,
            audiobookshelf_catalog_rx: None,
            audiobookshelf_mark_rx: None,
            audiobookshelf_test_rx: None,
            audiobookshelf_test_setup_rx: None,
            audiobookshelf_setup_rx: None,
            emby_setup_form: None,
            audiobookshelf_setup_form: None,
            emby_setup_rx: None,
            emby_test_rx: None,
            subsonic_setup_rx: None,
            subsonic_test_rx: None,
            subsonic_startup_rx: None,
            subsonic_startup_request: None,
            subsonic_setup_form: None,
            filesystem_folder_rx: None,
            opds_setup_rx: None,
            opds_test_rx: None,
            opds_startup_rx: None,
            opds_startup_request: None,
            opds_setup_form: None,
            snapcast_setup_form: None,
            snapcast_setup_rx: None,
            snapcast_test_rx: None,
            emby_saved_count: 0,
            audiobookshelf_saved_count: 0,
            subsonic_saved_count: 0,
            opds_saved_count: 0,
            snapcast_saved_count: 0,
        }
    }
}
