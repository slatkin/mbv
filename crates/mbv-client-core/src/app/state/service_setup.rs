use crate::app::dispatch::session::service_enable::service_name;
use crate::app::dispatch::session::service_startup::{
    AudiobookshelfCatalogCompletion, AudiobookshelfCompletion, AudiobookshelfMarkCompletion,
    AudiobookshelfValidatedCandidate, Completion, EmbySetupCandidate, FilesystemFolderReceiver,
    OpdsStartupCompletion, OpdsValidatedCandidate, SnapcastValidatedCandidate,
    SubsonicStartupCompletion, SubsonicValidatedCandidate,
};
use crate::forms::FormRefusal;
use mbv_config::Service;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use std::sync::mpsc;
use std::sync::mpsc::TryRecvError;

/// A Service's config and generation queued for a startup attempt.
pub(in crate::app) struct StartupRequest {
    pub(in crate::app) config: crate::app::config::Config,
    pub(in crate::app) generation: mbv_core::service_runtime::SetupGeneration,
}

/// A worker thread's channel, with the setup generation it was issued under. A
/// worker always sends one answer before it exits, so a closed channel with no
/// answer means it stopped early.
pub(in crate::app) struct Worker<T> {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) rx: mpsc::Receiver<T>,
}

/// What a drained [`Worker`] yielded: the answer it sent, or the stop of a
/// worker that exited without one.
pub(in crate::app) enum WorkerAnswer<T> {
    Answered(T),
    Stopped,
}

/// Take a worker's answer if it has one. An empty slot, or a worker still
/// running, yields `None` and keeps the worker in place. Otherwise the slot is
/// emptied and the answer returned with the generation the worker was issued
/// under.
pub(in crate::app) fn take_answer<T>(
    worker: &mut Option<Worker<T>>,
) -> Option<(SetupGeneration, WorkerAnswer<T>)> {
    let current = worker.take()?;
    match current.rx.try_recv() {
        Ok(answer) => Some((current.generation, WorkerAnswer::Answered(answer))),
        Err(TryRecvError::Empty) => {
            *worker = Some(current);
            None
        }
        Err(TryRecvError::Disconnected) => Some((current.generation, WorkerAnswer::Stopped)),
    }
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
            Result<SubsonicValidatedCandidate, mbv_subsonic::SubsonicError>,
        > + Send,
>;

/// The Emby setup Test seam (the Service page's Test button): the typed values
/// go to the worker, which checks them against the Service and saves nothing.
/// Production builds it over `service_startup::start_emby_setup_test`.
pub(in crate::app) type EmbySetupTest = Box<
    dyn Fn(crate::app::config::Config, String, String, String) -> mpsc::Receiver<Result<(), String>>
        + Send,
>;

/// The Audiobookshelf setup Test seam, as [`EmbySetupTest`] is for Emby.
pub(in crate::app) type AudiobookshelfSetupTest =
    Box<dyn Fn(String, String) -> mpsc::Receiver<Result<(), String>> + Send>;

/// The Subsonic setup Test seam (the Service page's Test button), as
/// [`App::emby_setup_test`] is for Emby.
pub(in crate::app) type SubsonicSetupTest =
    Box<dyn Fn(String, String, String) -> std::sync::mpsc::Receiver<Result<(), String>> + Send>;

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
        ) -> Worker<SubsonicStartupCompletion>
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
        ) -> mpsc::Receiver<Result<OpdsValidatedCandidate, mbv_opds::OpdsError>>
        + Send,
>;

/// The OPDS setup Test seam (the Service page's Test button), as
/// [`SubsonicSetupTest`] is for Subsonic.
pub(in crate::app) type OpdsSetupTest =
    Box<dyn Fn(String, String, String) -> mpsc::Receiver<Result<(), String>> + Send>;

/// The Snapcast setup validation seam (add-snapcast-service): a submit hands it
/// the parsed form and the Snapclient values saved with it (change
/// `unify-service-setup-lifecycle`, design D10), and it validates the
/// connection off the core thread. Production builds it over
/// `service_startup::start_snapcast_validation`; a test installs its own stub,
/// so no test opens a real connection to the host a form names.
pub(in crate::app) type SnapcastSetupValidation = Box<
    dyn Fn(
            crate::app::dispatch::session::service_startup::SnapcastSetupRequest,
        )
            -> mpsc::Receiver<Result<SnapcastValidatedCandidate, mbv_snapcast::SnapcastError>>
        + Send,
>;

/// The Snapcast setup Test seam (the Service page's Test button), as
/// [`EmbySetupTest`] is for Emby.
pub(in crate::app) type SnapcastSetupTest = Box<
    dyn Fn(
            crate::app::dispatch::session::snapcast_setup_input::SnapcastSetupInput,
        ) -> mpsc::Receiver<Result<(), String>>
        + Send,
>;

/// The Remote Service a setup form, attempt, or drain names. Each variant is
/// one slot in [`ServiceSetup`] and one setup form in `App`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupService {
    Emby,
    Audiobookshelf,
    Subsonic,
    Opds,
    Snapcast,
}

impl SetupService {
    /// The name a toast or a log line shows for this Service.
    #[must_use]
    pub const fn name(self) -> &'static str {
        service_name(match self {
            Self::Emby => Service::Emby,
            Self::Audiobookshelf => Service::Audiobookshelf,
            Self::Subsonic => Service::Subsonic,
            Self::Opds => Service::Opds,
            Self::Snapcast => Service::Snapcast,
        })
    }
}

/// What a setup slot is doing now: nothing, a Save, or a Test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SetupAttempt {
    #[default]
    Idle,
    Saving,
    Testing,
}

impl SetupAttempt {
    /// Whether any attempt runs.
    #[must_use]
    pub fn running(self) -> bool {
        !matches!(self, Self::Idle)
    }

    /// Whether a Save runs.
    #[must_use]
    pub fn saving(self) -> bool {
        matches!(self, Self::Saving)
    }
}

/// What a Client reads of one setup slot: the attempt that runs, the refusal
/// the form reports, and how many saves this run made.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SetupStatus {
    pub attempt: SetupAttempt,
    pub refusal: Option<FormRefusal>,
    pub saved: u64,
}

/// The facts a setup slot keeps across attempts: the refusal its form reports
/// and the count of saves this run made.
#[derive(Default)]
pub(in crate::app) struct SetupFacts {
    pub(in crate::app) refusal: Option<FormRefusal>,
    pub(in crate::app) saved: u64,
}

/// One Remote Service's setup slot: the attempt in flight, if any, and the
/// facts the slot keeps.
pub(in crate::app) struct SetupSlot<C, E> {
    pub(in crate::app) attempt: Option<RunningAttempt<C, E>>,
    pub(in crate::app) facts: SetupFacts,
}

impl<C, E> Default for SetupSlot<C, E> {
    fn default() -> Self {
        Self {
            attempt: None,
            facts: SetupFacts::default(),
        }
    }
}

/// The attempt a setup slot holds while it runs. A Save carries the generation
/// it was issued under and the state to roll back to; a Test checks values
/// without saving and reports a message only.
pub(in crate::app) enum RunningAttempt<C, E> {
    Save {
        generation: SetupGeneration,
        previous_state: ServiceState,
        rx: mpsc::Receiver<Result<C, E>>,
    },
    Test {
        rx: mpsc::Receiver<Result<(), String>>,
    },
}

/// A finished Save, as the setup lifecycle hands it to the commit that applies
/// it. `result` is the candidate or the typed error.
#[derive(Debug)]
pub struct SetupCompletion<C, E> {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) previous_state: ServiceState,
    pub(in crate::app) result: Result<C, E>,
}

/// Startup, setup, and replacement state for the remote Services.
pub(in crate::app) struct ServiceSetup {
    /// Worker for an Emby startup attempt, initial or retried.
    pub(in crate::app) emby_startup_rx: Option<Worker<Completion>>,
    /// Config and generation queued for Emby startup.
    pub(in crate::app) emby_startup_request: Option<StartupRequest>,
    /// Worker reading the saved account's name for a launch that attached
    /// with a cached Emby client and so ran no startup worker.
    pub(in crate::app) emby_account_name_rx: Option<Worker<Option<String>>>,
    /// Worker for an Audiobookshelf startup attempt, initial or retried.
    pub(in crate::app) audiobookshelf_startup_rx: Option<Worker<AudiobookshelfCompletion>>,
    /// Config and generation queued for Audiobookshelf startup.
    pub(in crate::app) audiobookshelf_startup_request: Option<StartupRequest>,
    /// Result channel for loading the Audiobookshelf catalog.
    pub(in crate::app) audiobookshelf_catalog_rx: Option<Worker<AudiobookshelfCatalogCompletion>>,
    /// Result channel for a finished-state mark worker (design D5).
    pub(in crate::app) audiobookshelf_mark_rx: Option<Worker<AudiobookshelfMarkCompletion>>,
    /// Worker for a Subsonic startup attempt.
    pub(in crate::app) subsonic_startup_rx: Option<Worker<SubsonicStartupCompletion>>,
    /// Config and generation queued for Subsonic startup.
    pub(in crate::app) subsonic_startup_request: Option<StartupRequest>,
    /// Worker for a Filesystem folder read, which the launch and every enable
    /// issue.
    pub(in crate::app) filesystem_folder_rx: Option<FilesystemFolderReceiver>,
    /// Worker for an OPDS startup attempt.
    pub(in crate::app) opds_startup_rx: Option<Worker<OpdsStartupCompletion>>,
    /// Config and generation queued for OPDS startup.
    pub(in crate::app) opds_startup_request: Option<StartupRequest>,
    /// Emby's typed setup slot (design D1): its attempt and facts.
    pub(in crate::app) emby: SetupSlot<EmbySetupCandidate, mbv_emby::EmbyError>,
    /// Audiobookshelf's typed setup slot.
    pub(in crate::app) audiobookshelf:
        SetupSlot<AudiobookshelfValidatedCandidate, mbv_audiobookshelf::AudiobookshelfError>,
    /// Subsonic's typed setup slot.
    pub(in crate::app) subsonic: SetupSlot<SubsonicValidatedCandidate, mbv_subsonic::SubsonicError>,
    /// OPDS's typed setup slot.
    pub(in crate::app) opds: SetupSlot<OpdsValidatedCandidate, mbv_opds::OpdsError>,
    /// Snapcast's typed setup slot.
    pub(in crate::app) snapcast: SetupSlot<SnapcastValidatedCandidate, mbv_snapcast::SnapcastError>,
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
            subsonic_startup_rx: None,
            subsonic_startup_request: None,
            filesystem_folder_rx: None,
            opds_startup_rx: None,
            opds_startup_request: None,
            emby: SetupSlot::default(),
            audiobookshelf: SetupSlot::default(),
            subsonic: SetupSlot::default(),
            opds: SetupSlot::default(),
            snapcast: SetupSlot::default(),
        }
    }
}
