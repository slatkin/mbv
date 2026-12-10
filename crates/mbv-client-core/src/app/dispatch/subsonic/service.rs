//! The Subsonic Service's state mutations (change `add-subsonic-service`, task
//! 8.1): the local-Owner signal a committed setup sends, the Music catalog and
//! queue state a replacement or a removal clears, and the two confirmed
//! actions themselves. The shape is the Audiobookshelf Service's
//! (`dispatch/audiobookshelf/service.rs`); Subsonic has no socket, so no
//! connection worker is started or stopped here.
//!
//! The `subsonic_lifecycle` (task 4.3) owns the durable config and secret
//! writes; these functions call it and change in-memory state only after it
//! succeeded.

use crate::app::App;
use crate::app::ConfirmAction;
use crate::app::ConfirmModal;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::{
    SubsonicPendingReplacement, SubsonicValidatedCandidate,
};
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_queue::ServiceKind;

impl App {
    /// The one Subsonic step after a credential is known good (design D1):
    /// list the committed setup's Music folders and, once they land, warm the
    /// levels a Music library browses by. A commit carries no folder list of
    /// its own, and a Music library shows nothing without one, so the startup
    /// completion calls this after its `ping` and every commit path calls it
    /// after `commit_ready` under the committed generation, with no restart.
    /// The load is issued under that generation, so the gate accepts its
    /// answer: [`Self::apply_subsonic_startup_completion`] stores the folders
    /// and starts the Music warm-up. The step itself is the seam
    /// [`SubsonicFolderLoad`](crate::app::state::service_setup::SubsonicFolderLoad),
    /// so a test answers it without a request.
    pub(in crate::app) fn load_subsonic_music_folders(&mut self) {
        let config = self.config.lock().unwrap().clone();
        let generation = self.subsonic_runtime.generation();
        self.setup.subsonic_startup_rx = Some((self.subsonic_folder_load)(config, generation));
    }

    /// Tell this machine's running Local Owner to reread its Subsonic setup.
    /// `0` reports a removal, so the Owner drops the context it held. The
    /// signal reaches only an Owner that advertised `subsonic-queue` (spec
    /// `subsonic-service`; design D10): the seam's production closure refuses
    /// one without it, and the refusal flashes as a restart requirement.
    pub(in crate::app) fn signal_subsonic_local_owner(&mut self, revision: u64) {
        let signal = (self.subsonic_setup_signal)(revision);
        self.report_refused_owner_signal(signal);
    }

    /// Drop the Music state the previous setup owned: its client snapshot, the
    /// folder list the server gave it, the Music cache its listings filled, and
    /// the cover art the image caches hold -- in memory and on disk, since the
    /// keys carry server-local ids and the next server can number a folder the
    /// same way. The level fills of the old server
    /// go with them, so the new setup's warm-up starts from no fill state and
    /// no voted artist of a server whose album ids it may number differently. A
    /// replacement runs this before the new setup commits, and a removal runs it
    /// once the setup is gone, so no request or row of the old server survives
    /// the swap.
    pub(in crate::app) fn clear_subsonic_catalog(&mut self) {
        let runtime = &mut self.subsonic_runtime;
        let held_client = runtime.gate.committed.is_some();
        let folders = std::mem::take(&mut runtime.folders);
        let listed = folders.len();
        runtime.gate.committed = None;
        self.subsonic_music.clear();
        // The album-only shape a Client applied to one of these folders ends
        // with the folder list it named (aggregate destination design D3): a
        // replacement server numbers its folders itself, so an id the old list
        // used must not carry its override onto a folder the new one happens to
        // number the same way.
        for folder in &folders {
            self.album_only_music_libraries.remove(&folder.id);
        }
        self.images.clear_subsonic_images();
        mbv_config::clear_image_disk_cache_prefix(mbv_images::SUBSONIC_CACHE_KEY_PREFIX);
        self.album_artist_cache
            .retain(|key, _| key.service != ServiceKind::Subsonic);
        self.album_artist_levels
            .retain(|key, _| key.service != ServiceKind::Subsonic);
        self.pending_level_artist_warmups
            .retain(|(library, _)| library.service != ServiceKind::Subsonic);
        self.level_artist_warmups_in_flight
            .retain(|key| key.service != ServiceKind::Subsonic);
        tracing::debug!(name: "subsonic.catalog.cleared", target: "subsonic", held_client, folders = listed, "cleared the Subsonic Music catalog");
    }

    /// Write the Library layout a Save submitted (change
    /// `unify-service-setup-lifecycle`, design D9; spec
    /// `subsonic-music-library`): the form's pick value is the `levels`
    /// `[subsonic.music]` holds, and the durable write follows the setup's own,
    /// so the shape a Save names outlives the process. A layout that names
    /// another shape than the committed one first drops the Music state that
    /// describes the old shape ([`Self::clear_subsonic_listings`]), because the
    /// rows of one shape are not the rows of the other. A failed write restores
    /// the committed layout in memory and reports it: the setup itself landed,
    /// so only the layout is reported.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned, as
    /// every core reader of it already does.
    pub(in crate::app) fn commit_subsonic_layout(&mut self, levels: Vec<String>) {
        let (previous, snapshot) = {
            let mut config = self.config.lock().unwrap();
            let previous = std::mem::replace(&mut config.subsonic_music.levels, levels);
            (previous, config.clone())
        };
        if let Err(error) = mbv_config::save_config_settings(&snapshot) {
            self.config.lock().unwrap().subsonic_music.levels = previous;
            self.flash(
                format!("Could not save the Subsonic library layout: {error}"),
                ToastSeverity::Warning,
            );
            return;
        }
        if previous != snapshot.subsonic_music.levels {
            self.clear_subsonic_listings();
        }
    }

    /// Drop the Subsonic Music state a changed layout describes: the folder
    /// listings, the album rows they filled, and the artist levels and caches
    /// the level warm-up wrote (change `unify-service-setup-lifecycle`, design
    /// D9). The image caches stay, because cover art does not depend on the
    /// shape, and so do the queue and the committed client: the post-Ready step
    /// that follows relists the folders under the new shape.
    pub(in crate::app) fn clear_subsonic_listings(&mut self) {
        let listed = self.subsonic_runtime.folders.len();
        self.subsonic_music.clear();
        self.album_artist_cache
            .retain(|key, _| key.service != ServiceKind::Subsonic);
        self.album_artist_levels
            .retain(|key, _| key.service != ServiceKind::Subsonic);
        self.pending_level_artist_warmups
            .retain(|(library, _)| library.service != ServiceKind::Subsonic);
        self.level_artist_warmups_in_flight
            .retain(|key| key.service != ServiceKind::Subsonic);
        tracing::debug!(name: "subsonic.listings.cleared", target: "subsonic", folders = listed, "cleared the Subsonic Music listings of the replaced layout");
    }

    pub(in crate::app) fn remove_subsonic_confirmed(&mut self) {
        self.stop_active_service_playback(ServiceKind::Subsonic);
        if let Err(error) = mbv_config::remove_subsonic_setup_and_secret() {
            self.flash(
                format!("Could not remove Subsonic safely: {error}"),
                ToastSeverity::Error,
            );
            return;
        }
        self.clear_subsonic_catalog();
        self.clear_service_queue_memory(ServiceKind::Subsonic);
        self.config.lock().unwrap().subsonic_setup = None;
        self.subsonic_runtime.remove_setup();
        // The confirmed removal dropped the saved setup, so the window refills
        // the fields it typed into (design D4).
        self.setup.subsonic_saved_count += 1;
        self.signal_subsonic_local_owner(0);
        self.flash(
            "Subsonic removed; Emby, Audiobookshelf, and Feeds remain available".into(),
            ToastSeverity::Success,
        );
    }

    /// Commit `candidate` over the committed setup of a different server,
    /// clearing what that setup owned first (spec `subsonic-service`
    /// *Subsonic follows the singleton Service lifecycle*).
    pub(in crate::app) fn replace_subsonic_confirmed(&mut self, generation: SetupGeneration) {
        if !self.subsonic_runtime.accepts(generation) {
            return;
        }
        let previous_state = self
            .setup
            .pending_subsonic_replacement
            .as_ref()
            .map_or(self.subsonic_runtime.gate.state, |pending| {
                pending.previous_state
            });
        self.stop_active_service_playback(ServiceKind::Subsonic);
        let Some(pending) = self.setup.pending_subsonic_replacement.take() else {
            return;
        };
        let candidate = pending.candidate;
        let setup = candidate.setup.clone();
        let client = candidate.client;
        let levels = candidate.levels;
        let result = mbv_config::replace_subsonic_setup_and_secret(
            &candidate.setup,
            &candidate.password,
            || Ok::<(), mbv_config::ConfigError>(()),
            || {},
        );
        match result {
            Ok(revision) => {
                self.subsonic_runtime
                    .cancel_setup(generation, previous_state);
                let replacement_generation = self.subsonic_runtime.generation();
                self.clear_subsonic_catalog();
                self.clear_service_queue_memory(ServiceKind::Subsonic);
                let mut committed = setup.clone();
                committed.revision = revision;
                self.config.lock().unwrap().subsonic_setup = Some(committed);
                self.subsonic_runtime
                    .commit_ready(replacement_generation, client);
                // The Save names a layout, and the committed one may be the
                // other shape: the write lands before the folders relist, so
                // the listing the new setup reads has the shape the form shows
                // (change `unify-service-setup-lifecycle`, design D9).
                self.commit_subsonic_layout(levels);
                // The clear dropped the old server's folder list, and the
                // replacement holds none of its own: the shared post-Ready
                // step lists the new server's folders now, which gives its
                // Music library a destination and starts the level warm-up,
                // with no restart.
                self.load_subsonic_music_folders();
                // The confirmed replacement saved a new setup, so the window
                // refills the fields it typed into (design D4).
                self.setup.subsonic_saved_count += 1;
                self.signal_subsonic_local_owner(revision);
                self.flash(
                    format!(
                        "Subsonic {} is ready for {}",
                        setup.server_url, setup.username
                    ),
                    ToastSeverity::Success,
                );
            }
            Err(error) => {
                self.subsonic_runtime.gate.state = previous_state;
                self.flash(
                    format!("Could not replace Subsonic safely: {error}"),
                    ToastSeverity::Error,
                );
            }
        }
    }

    /// Raise the Subsonic removal confirmation (spec `subsonic-service`
    /// *Subsonic follows the singleton Service lifecycle*: a removal clears the
    /// state the setup owned, so it asks first).
    pub fn request_subsonic_removal(&mut self) {
        if self.subsonic_runtime.gate.state == ServiceState::NotConfigured {
            return;
        }
        self.ask_confirm(ConfirmModal::two_button(
            "Remove Subsonic? Service-owned setup and state will be cleared.".into(),
            "Confirm",
            "Cancel",
            ConfirmAction::RemoveSubsonic,
        ));
    }

    /// Raise the replacement confirmation a validated candidate for a different
    /// server waits on: Enter replaces the committed setup and everything it
    /// owned, and any other answer drops the candidate.
    pub(in crate::app) fn ask_subsonic_replacement(
        &mut self,
        candidate: SubsonicValidatedCandidate,
        previous_state: ServiceState,
        generation: SetupGeneration,
    ) {
        self.setup.pending_subsonic_replacement = Some(SubsonicPendingReplacement {
            candidate,
            previous_state,
        });
        self.setup.subsonic_setup_form = None;
        self.ask_confirm(ConfirmModal::two_button(
            "Replace Subsonic? Service-owned setup and state will be cleared.".into(),
            "Replace",
            "Cancel",
            ConfirmAction::ReplaceSubsonic(generation),
        ));
    }
}
