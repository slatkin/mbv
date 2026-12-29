//! The Filesystem Service's state mutations (change `add-filesystem-service`,
//! tasks 7.1 and 7.2): the folder read the launch and every enable issue, the
//! answer it applies, and the local-Owner signal the enabled flag's toggle
//! sends. The shape is the Subsonic Service's (`dispatch/subsonic/service.rs`);
//! Filesystem has no server and no credential, so nothing here validates a setup
//! or commits one.

use crate::app::App;
use crate::app::dispatch::session::service_startup::FilesystemFolderCompletion;
use mbv_config::Service;
use mbv_core::service_runtime::SetupGeneration;
use mbv_queue::ServiceKind;

impl App {
    /// Drop the Music state the folder shape that just left described: the rows
    /// the folder reads landed, the covers and counts the level fills resolved,
    /// and every level fill of this Service, so no fill of the replaced shape
    /// stays `Loading` and no row of it paints (change
    /// `add-filesystem-service`, design D2, D3). The read seam stays, so the
    /// folder read a folder edit starts lands under the new list. It is the
    /// Filesystem counterpart of [`Self::clear_subsonic_listings`].
    pub(in crate::app) fn clear_filesystem_listings(&mut self) {
        self.filesystem_music.clear();
        self.clear_level_artist_state(ServiceKind::Filesystem);
    }

    /// Read the added Filesystem folders (design D3): the launch step and every
    /// enable run it, one `metadata` call per folder off the core thread. The
    /// read is issued under the runtime's current generation, so the answer of a
    /// read a toggle or a later read replaced applies nothing. The step itself
    /// is the seam
    /// [`FilesystemFolderRead`](crate::app::state::service_setup::FilesystemFolderRead),
    /// so a test answers it without reading a path.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub(in crate::app) fn start_filesystem_folder_read(&mut self) {
        let (folders, enabled) = {
            let config = self.config.lock().unwrap();
            (
                config.filesystem.folders.clone(),
                config.service_enabled(Service::Filesystem),
            )
        };
        let generation = self.filesystem_runtime.begin_read(enabled);
        self.setup.filesystem_folder_rx = Some((self.filesystem_folder_read)(folders, generation));
    }

    /// Apply a Filesystem folder read (design D3): each folder's own answer is
    /// stored and the Service reports the state the spec derives from them. A
    /// completion from a superseded generation is dropped whole, so a read that
    /// a toggle, a second read, or a folder edit outlived never reports a folder
    /// list that is no longer the configuration's.
    pub(in crate::app) fn apply_filesystem_folder_completion(
        &mut self,
        completion: FilesystemFolderCompletion,
    ) {
        let enabled = self.service_enabled(Service::Filesystem);
        if !self
            .filesystem_runtime
            .apply_read(completion.generation, completion.folders, enabled)
        {
            tracing::debug!(
                name: "startup.filesystem.stale_completion_ignored",
                target: "startup",
                "ignored stale Filesystem folder read"
            );
            return;
        }
        self.spawn_filesystem_music_group_warmup();
    }

    /// Queue the level fills that resolve the album artists of every readable
    /// folder (change `add-filesystem-service`, design D4): the album-only shape
    /// queues each folder's one level directly, and the group shape starts each
    /// folder's group read, whose landing queues one fill per group. The fills
    /// dedupe through the shared level-fill state and run through the same
    /// bounded warm-up queue as the Emby and Subsonic ones, so a repeated Ready
    /// does no double work.
    fn spawn_filesystem_music_group_warmup(&mut self) {
        if self.filesystem_runtime.gate.state != mbv_core::service_runtime::ServiceState::Ready {
            return;
        }
        for index in 0..self.filesystem_music_folder_count() {
            let Some(library) = self.filesystem_music_library_ref(index) else {
                continue;
            };
            if self.filesystem_album_only_for(&library.library_id) {
                self.enqueue_level_artist_warmup(&library, &library.library_id);
            } else {
                self.music_fetch_groups(&library);
            }
        }
    }

    /// Store the covers one level fill resolved (change `add-filesystem-service`,
    /// task 8.4). Only the Filesystem Service reads its albums' folder images and
    /// embedded pictures, so only its fill carries them, and a landing the folder
    /// list change outlived stores nothing.
    pub(in crate::app) fn store_music_covers(
        &mut self,
        service: mbv_queue::ServiceKind,
        generation: mbv_core::service_runtime::SetupGeneration,
        covers: Vec<(String, Option<mbv_filesystem::Cover>)>,
    ) {
        if covers.is_empty()
            || service != mbv_queue::ServiceKind::Filesystem
            || !self.filesystem_runtime.accepts(generation)
        {
            return;
        }
        self.filesystem_music.store_covers(covers);
    }

    /// Report a folder read that stopped without answering. The state stays the
    /// folders' last answer: the spec allows no Connecting for this Service, so
    /// there is no attempt state to report and nothing was read to replace it.
    pub(in crate::app) fn handle_filesystem_folder_worker_disconnect(
        &mut self,
        generation: SetupGeneration,
    ) {
        if !self.filesystem_runtime.accepts(generation) {
            return;
        }
        tracing::warn!(
            name: "startup.filesystem.read_disconnected",
            target: "startup",
            "the Filesystem folder read stopped without answering"
        );
    }

    /// Tell this machine's running Local Owner to reread its Filesystem folders
    /// and enabled flag (design D3, D8), so it ends the shares of a folder the
    /// list dropped and closes the share listeners of a Service turned off. The
    /// revision carried is the committed record's own, or the Owner's reread is
    /// rejected as stale: with no committed record there is nothing to reread,
    /// and nothing to signal.
    pub(in crate::app) fn signal_filesystem_local_owner(&mut self) {
        let revision = mbv_config::load_config()
            .ok()
            .map(|config| config.filesystem.revision);
        if let Some(revision) = revision {
            self.signal_filesystem_owner(revision);
        }
    }

    /// Signal this machine's running Local Owner on `revision`, the one a write
    /// just committed (task 7.4): a folder edit tells the Owner to reread the
    /// list it does not have to read off the disk first.
    pub(in crate::app) fn signal_filesystem_owner(&mut self, revision: u64) {
        let signal = (self.filesystem_setup_signal)(revision);
        self.report_refused_owner_signal(signal);
    }
}
