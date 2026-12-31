//! The OPDS Service's state mutations (change `add-opds-ebook-reader`, task
//! 5.1): the catalog state a replacement or a removal purges, and the two
//! actions themselves. The shape is the Subsonic Service's
//! (`dispatch/subsonic/service.rs`). OPDS has no socket, no queue, and no
//! playback owner, so nothing here stops an item or signals an Owner: a save
//! over a different server replaces the setup at once, with no confirmation.
//!
//! The durable setup and secret writes belong to `mbv_config`'s OPDS lifecycle;
//! these functions call it and change in-memory state only after it succeeded.

use crate::app::App;
use crate::app::ConfirmAction;
use crate::app::ConfirmModal;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::OpdsValidatedCandidate;
use crate::app::state::service_setup::SetupService;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_opds::KosyncStatus;

impl App {
    /// Drop everything the previous OPDS setup owned on this machine: the
    /// downloaded books under `<cache_dir>/opds/` and the reading progress
    /// under `<state_dir>/opds/progress.json` (spec `opds-service` *Downloaded
    /// books are cached locally and purged on Service replacement or
    /// removal*). `[reader]` names no server item, so the display preferences
    /// stay. The paths are removed whole rather than through the cache and
    /// store, whose readers seed themselves from a document the setup being
    /// removed may have left unreadable.
    ///
    /// A path that cannot be removed is a warning, not a failure: the setup
    /// itself is already gone, and the next launch's replacement purges again.
    pub(in crate::app) fn purge_opds_service_state(&mut self) {
        let cache = mbv_config::cache_dir().join("opds");
        let progress = mbv_config::state_dir().join("opds").join("progress.json");
        let purged = remove_if_present(std::fs::remove_dir_all(&cache))
            .and_then(|()| remove_if_present(std::fs::remove_file(&progress)));
        match purged {
            Ok(()) => {
                tracing::debug!(name: "opds.state.purged", target: "opds", "purged the OPDS book cache and reading progress");
            }
            Err(error) => self.flash(
                format!("Could not purge the OPDS cache: {error}"),
                ToastSeverity::Warning,
            ),
        }
    }

    /// Drop the catalog state the previous setup owned: its client, the
    /// `KOSync` answer of its server, the books and reading positions it
    /// downloaded and recorded, and the browse session the Books destination
    /// held for it. The session goes whole, its root-load mark with it, so the
    /// new setup's catalog is fetched by the next load pass. A replacement runs
    /// this before the new setup commits, and a removal runs it once the setup
    /// is gone, so nothing of the old server survives the swap.
    ///
    /// [`crate::app::state::opds_library::OpdsLibraryState::clear`] cancels the
    /// generation's publish gate before the purge below (change
    /// `add-opds-ebook-reader`, review fix for PR #1166, finding 9): a book
    /// downloading for the setup being removed either published already or finds
    /// the gate shut, so the purge takes every book that setup owned and the
    /// download can never put one back.
    pub(in crate::app) fn clear_opds_catalog(&mut self) {
        self.opds_runtime.gate.committed = None;
        self.opds_runtime.kosync = KosyncStatus::Unavailable;
        // The request serials keep counting across the clear (change
        // `add-opds-ebook-reader`, review fix for PR #1166, finding 5): a worker
        // the clear outlived must never name a request the new session issues.
        let next_request = self.opds_catalog.next_request;
        self.opds_catalog = crate::app::state::opds_catalog::OpdsCatalogState::default();
        self.opds_catalog.next_request = next_request;
        // The book cache and the progress document are purged below, so the
        // handles on them, and the uploads that named them, go first.
        self.opds_library.clear();
        mbv_config::clear_image_disk_cache_prefix(mbv_images::OPDS_CACHE_KEY_PREFIX);
        self.purge_opds_service_state();
    }

    /// Commit `candidate` over the committed setup of a different server,
    /// clearing what that setup owned first. The save the user pressed is the
    /// whole answer, so no confirmation stands between it and the replacement
    /// (spec `service-management`).
    pub(in crate::app) fn replace_opds_setup(
        &mut self,
        generation: SetupGeneration,
        previous_state: ServiceState,
        candidate: OpdsValidatedCandidate,
    ) {
        if !self.opds_runtime.accepts(generation) {
            return;
        }
        let setup = candidate.setup.clone();
        match save_opds_setup_record(&self.config, candidate.setup, &candidate.password) {
            Ok(()) => {
                self.opds_runtime.cancel_setup(generation, previous_state);
                let replacement_generation = self.opds_runtime.generation();
                self.clear_opds_catalog();
                self.opds_runtime
                    .commit_ready(replacement_generation, candidate.connection);
                // The confirmed replacement saved a new setup, so the window
                // refills the fields it typed into (design D4).
                self.setup_saved(SetupService::Opds);
                self.flash(
                    format!("OPDS {} is ready for {}", setup.server_url, setup.username),
                    ToastSeverity::Success,
                );
            }
            Err(error) => {
                self.opds_runtime.complete(generation, previous_state);
                self.flash(
                    format!("Could not replace OPDS safely: {error}"),
                    ToastSeverity::Error,
                );
            }
        }
    }

    /// Remove the OPDS setup and everything it owned: the `[opds]` record, the
    /// `0600` secret file, and the books and reading positions the server's
    /// catalog filled (spec `opds-service` *Downloaded books are cached locally
    /// and purged on Service replacement or removal*). Nothing else is touched
    /// -- `[reader]` names no server item.
    pub(in crate::app) fn remove_opds_confirmed(&mut self) {
        if let Err(error) = remove_opds_setup_record(&self.config) {
            self.flash(
                format!("Could not remove OPDS safely: {error}"),
                ToastSeverity::Error,
            );
            return;
        }
        self.clear_opds_catalog();
        self.opds_runtime.remove_setup();
        // The confirmed removal dropped the saved setup, so the window refills
        // the fields it typed into (design D4).
        self.setup_saved(SetupService::Opds);
        self.flash(
            "OPDS removed; Emby, Audiobookshelf, Subsonic, and Feeds remain available".into(),
            ToastSeverity::Success,
        );
    }

    /// Raise the OPDS removal confirmation (spec `opds-service` *Downloaded
    /// books are cached locally and purged on Service replacement or removal*:
    /// a removal clears the state the setup owned, so it asks first).
    pub fn request_opds_removal(&mut self) {
        if self.opds_runtime.gate.state == ServiceState::NotConfigured {
            return;
        }
        self.ask_confirm(ConfirmModal::two_button(
            "Remove OPDS? Service-owned setup, cached books, and reading progress will be cleared."
                .into(),
            "Confirm",
            "Cancel",
            ConfirmAction::RemoveOpds,
        ));
    }
}

/// Remove an OPDS setup through `mbv_config`, outside the shared config lock the
/// same way every other durable write runs: the commit is computed over a
/// scratch copy and only its result reaches the live configuration.
pub(in crate::app) fn remove_opds_setup_record(
    config: &std::sync::Arc<std::sync::Mutex<crate::app::config::Config>>,
) -> Result<(), mbv_config::ConfigError> {
    let mut scratch = config.lock().unwrap().clone();
    mbv_config::remove_opds_setup(&mut scratch)?;
    config.lock().unwrap().opds_setup = scratch.opds_setup;
    Ok(())
}

/// Commit an OPDS setup through `mbv_config`, as [`remove_opds_setup_record`]
/// does: the scratch copy carries the revision the transaction computed.
pub(in crate::app) fn save_opds_setup_record(
    config: &std::sync::Arc<std::sync::Mutex<crate::app::config::Config>>,
    setup: mbv_config::OpdsSetup,
    password: &str,
) -> Result<(), mbv_config::ConfigError> {
    let mut scratch = config.lock().unwrap().clone();
    mbv_config::save_opds_setup(&mut scratch, setup, password)?;
    config.lock().unwrap().opds_setup = scratch.opds_setup;
    Ok(())
}

/// Pass a path removal through: a path that is not there is already purged, so
/// its absence is no failure.
fn remove_if_present(result: std::io::Result<()>) -> std::io::Result<()> {
    match result {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
