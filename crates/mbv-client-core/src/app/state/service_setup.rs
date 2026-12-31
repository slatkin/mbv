use crate::app::dispatch::session::service_startup::{
    AudiobookshelfCatalogCompletion, AudiobookshelfCompletion, AudiobookshelfMarkCompletion,
    AudiobookshelfSetupCompletion, AudiobookshelfSetupTestCompletion, Completion,
    EmbySetupTestCompletion, OpdsSetupCompletion, OpdsSetupTestCompletion, OpdsStartupCompletion,
    SetupCompletion, SnapcastSetupCompletion, SnapcastSetupTestCompletion, SubsonicSetupCompletion,
    SubsonicSetupTestCompletion, SubsonicStartupCompletion,
};
use crate::app::dispatch::session::services_forms::{
    AudiobookshelfSetupForm, EmbySetupForm, OpdsSetupForm, SnapcastSetupForm, SubsonicSetupForm,
};
use mbv_core::service_runtime::SetupGeneration;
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
        ) -> Worker<SubsonicStartupCompletion>
        + Send,
>;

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
    /// Result channel for testing Audiobookshelf credentials.
    pub(in crate::app) audiobookshelf_test_rx: Option<Worker<AudiobookshelfCompletion>>,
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
    pub(in crate::app) subsonic_startup_rx: Option<Worker<SubsonicStartupCompletion>>,
    /// Config and generation queued for Subsonic startup.
    pub(in crate::app) subsonic_startup_request: Option<StartupRequest>,
    /// Active Subsonic setup form, if one is open.
    pub(in crate::app) subsonic_setup_form: Option<SubsonicSetupForm>,
    /// Result channel for an OPDS setup validation.
    pub(in crate::app) opds_setup_rx: Option<mpsc::Receiver<OpdsSetupCompletion>>,
    /// Result channel for an OPDS setup Test (the Service page's Test button),
    /// whose typed values are checked without a save.
    pub(in crate::app) opds_test_rx: Option<mpsc::Receiver<OpdsSetupTestCompletion>>,
    /// Worker for an OPDS startup attempt.
    pub(in crate::app) opds_startup_rx: Option<Worker<OpdsStartupCompletion>>,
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
