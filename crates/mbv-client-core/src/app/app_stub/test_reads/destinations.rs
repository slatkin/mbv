//! The GUI destinations' remaining fixtures (`split-tui-gui-clients` design
//! D4b rule 5): the Service runtimes a destination's loads gate on, the Home
//! `Recently added` store, the TV Upcoming snapshots, and the deferred
//! navigation the tab and series landings hold.
//!
//! Each seam names the shape a test seeds instead of writing one field, and
//! lives in its own child module so `home.rs` stays within its line ceiling.

use super::super::App;
use crate::app::inbox::LinkId;

impl App {
    /// Connect `client` as the Emby client, as a completed Service setup
    /// leaves the runtime.
    #[cfg(any(test, feature = "test"))]
    pub fn restore_emby_client_for_test(&mut self, client: mbv_emby::EmbyClient) {
        self.emby_runtime.committed = Some(std::sync::Arc::new(std::sync::Mutex::new(client)));
    }

    /// Drop the connected Emby client, leaving the runtime as it stood: the
    /// state a Client holds while no Service client is connected.
    #[cfg(any(test, feature = "test"))]
    pub fn disconnect_emby_client_for_test(&mut self) {
        self.emby_runtime.committed = None;
    }

    /// Take the connected Emby client aside, leaving the runtime with none, and
    /// answer it: a test puts it back with
    /// [`Self::restore_emby_client_for_test`].
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock was poisoned.
    #[cfg(any(test, feature = "test"))]
    pub fn withhold_emby_client_for_test(&mut self) -> Option<mbv_emby::EmbyClient> {
        self.emby_runtime.committed.take().map(|client| {
            client
                .lock()
                .unwrap_or_else(|poisoned| {
                    panic!("the Emby client lock was poisoned: {poisoned:?}")
                })
                .clone()
        })
    }

    /// Seed the Filesystem runtime with `folders`, each readable as its own
    /// answer says and the Service Ready when one can be read (change
    /// `add-filesystem-service`, task 8.1): a Client's test drives the Filesystem
    /// Music destinations with no path read.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it does.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_filesystem_folders_for_test(&mut self, folders: &[(&str, bool)]) {
        let paths: Vec<std::path::PathBuf> = folders
            .iter()
            .map(|(path, _)| std::path::PathBuf::from(path))
            .collect();
        self.config
            .lock()
            .unwrap()
            .filesystem
            .folders
            .clone_from(&paths);
        let statuses: Vec<crate::app::state::service_runtime::FolderStatus> = folders
            .iter()
            .map(
                |(path, readable)| crate::app::state::service_runtime::FolderStatus {
                    path: std::path::PathBuf::from(path),
                    readable: *readable,
                },
            )
            .collect();
        let mut runtime = crate::app::state::service_runtime::FilesystemRuntime::new(paths, true);
        runtime.gate.state = crate::app::state::service_runtime::filesystem_state(true, &statuses);
        runtime.folders = statuses;
        self.filesystem_runtime = runtime;
    }

    /// Seed one directory's cached plain-folder listing for GUI tests without
    /// touching disk.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_filesystem_folder_listing_for_test(
        &mut self,
        dir: &str,
        folders: &[(&str, &str)],
        tracks: Vec<mbv_music_model::MusicTrack>,
    ) {
        let listing = mbv_filesystem::FolderListing {
            folders: folders
                .iter()
                .map(|(id, name)| mbv_filesystem::FolderBranch {
                    id: (*id).to_owned(),
                    name: (*name).to_owned(),
                })
                .collect(),
            tracks,
        };
        self.filesystem_music
            .store_folder_listing(dir.to_owned(), listing);
    }

    /// Seed one album or folder's cached Filesystem cover for tests without
    /// touching disk.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_filesystem_cover_for_test(
        &mut self,
        album: &str,
        cover: Option<mbv_filesystem::Cover>,
    ) {
        self.filesystem_music
            .store_covers(vec![(album.to_owned(), cover)]);
    }

    /// Install a fake Filesystem album-track read for GUI tests (change
    /// `close-music-model-seam`, task 6.2): every album read answers `tracks`,
    /// and each read records the library root it was called with. The returned
    /// handle holds the recorded roots in call order, so a test reads which
    /// folder a load or a play named. No disk is read.
    #[cfg(any(test, feature = "test"))]
    #[doc(hidden)]
    pub fn install_filesystem_album_tracks_for_test(
        &mut self,
        tracks: Vec<mbv_music_model::MusicTrack>,
    ) -> std::sync::Arc<std::sync::Mutex<Vec<std::path::PathBuf>>> {
        let roots = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let recorded = std::sync::Arc::clone(&roots);
        let reads = crate::app::state::service_setup::FilesystemMusicReads {
            tracks: std::sync::Arc::new(move |root: &std::path::Path, _album: &std::path::Path| {
                recorded
                    .lock()
                    .expect("the read record is not poisoned")
                    .push(root.to_path_buf());
                Ok(tracks.clone())
            }),
            ..crate::app::state::service_setup::FilesystemMusicReads::nothing()
        };
        self.filesystem_music = crate::app::state::app_struct::FilesystemMusic::new(reads);
        roots
    }

    /// Admit or refuse Filesystem queue items on the stub owner (change
    /// `add-filesystem-service`, task 8.6): the transport the Owner negotiates,
    /// and the commands it then receives. The construction's own preference
    /// sync lands on the channel before the caller starts, as
    /// `stub_app_with_queue_and_cmd_rx` drains it.
    #[cfg(any(test, feature = "test"))]
    pub fn set_filesystem_admission_for_test(
        &mut self,
        admitted: bool,
    ) -> std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd> {
        let (mut remote, _, command_rx) =
            mbv_remote_player::RemotePlayer::stub_with_command_rx(Vec::new(), 0);
        let mut compatibility = mbv_ctrl::CtrlCompatibility::current();
        compatibility.set(mbv_ctrl::CTRL_CAP_FILESYSTEM_QUEUE, admitted);
        remote.set_ctrl_compatibility_for_test(compatibility);
        let always_play_next = self.player.always_play_next;
        self.player = mbv_player::PlayerProxy::from_remote(remote, always_play_next);
        self.player_link = LinkId::fresh();
        while command_rx.try_recv().is_ok() {}
        command_rx
    }

    /// Hold the Audiobookshelf runtime in `starting`: the catalog is still
    /// landing, so a saved launch location waits for it.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_audiobookshelf_runtime_starting_for_test(&mut self, starting: bool) {
        self.audiobookshelf_runtime =
            crate::app::state::service_runtime::AudiobookshelfRuntime::new(starting);
    }

    /// Hold `rows` as the TV Upcoming snapshots of the library `library_id`.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_tv_upcoming_snapshot_for_test(
        &mut self,
        library_id: &str,
        rows: Vec<mbv_emby_model::UpcomingPremiere>,
    ) {
        self.tv_upcoming_snapshots
            .insert(library_id.to_string(), rows);
    }

    /// Hold `items` as the destination `source`'s Latest items, as its landed
    /// fetch leaves them.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_home_recently_added_for_test(
        &mut self,
        source: crate::app::state::playback::DestinationLatestSource,
        items: Vec<mbv_queue::QueueItem>,
    ) {
        self.home_recently_added.insert(source, items);
    }

    /// Hold `receivers` as the Cast receivers discovery last found, as the
    /// chooser's target list presents them.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_cast_receivers_for_test(
        &mut self,
        receivers: Vec<mbv_cast::discovery::CastReceiver>,
    ) {
        self.cast_receivers = receivers;
    }

    /// Add `subscription` to the Feeds tab, as the configured feeds leave it.
    #[cfg(any(test, feature = "test"))]
    pub fn push_feed_subscription_for_test(&mut self, subscription: mbv_config::FeedSubscription) {
        self.feed_tab.subscriptions.push(subscription);
    }

    /// Seed a resolved "Find in Library" target for a Client test.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_pending_library_find_for_test(
        &mut self,
        target: crate::app::state::events::LibraryFindTarget,
    ) {
        self.pending_library_find = Some(target);
    }

    /// Hold `tab` as the left-panel tab index a deferred navigation switch will
    /// land on, or `None` when no switch is armed.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_pending_navigate_tab_switch_for_test(&mut self, tab: Option<usize>) {
        self.pending_navigate_tab_switch = tab;
    }

    /// The left-panel tab index a deferred navigation switch will land on, or
    /// `None` when no switch is armed.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn pending_navigate_tab_switch_for_test(&self) -> Option<usize> {
        self.pending_navigate_tab_switch
    }

    /// Hold `landing` as the series landing a deferred navigation still owes.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_pending_series_landing_for_test(
        &mut self,
        landing: crate::app::state::events::PendingSeriesLanding,
    ) {
        self.pending_series_landing = Some(landing);
    }

    /// Whether no deferred series landing is armed.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn pending_series_landing_is_none_for_test(&self) -> bool {
        self.pending_series_landing.is_none()
    }

    /// Push one completed Filesystem mutation notice, as a landed rename or
    /// Trash would record it (change `filesystem-item-rename-delete`, task
    /// 4.4): a GUI test drives the reconciliation drain with no worker.
    #[cfg(any(test, feature = "test"))]
    pub fn push_filesystem_mutation_notice_for_test(
        &mut self,
        notice: crate::app::state::events::FilesystemMutationNotice,
    ) {
        self.pending_filesystem_mutation_notices.push(notice);
    }
}
