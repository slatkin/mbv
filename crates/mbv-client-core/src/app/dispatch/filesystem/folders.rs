//! The Filesystem folder add and remove intents (change
//! `add-filesystem-service`, task 7.4, design D3): the Settings page's two
//! edits of `[filesystem] folders`.
//!
//! The picker itself belongs to the GUI shell
//! (`mbv_desktop::portal::pick_folder`, design D9), so the core takes its answer
//! as one value and opens no dialog: the shell runs the pick off the frame and
//! hands the path back as one message.

use std::path::{Path, PathBuf};

use crate::app::App;
use crate::app::TabSelection;
use crate::app::dispatch::notify::ToastSeverity;
use mbv_config::Service;
use mbv_music_model::{MusicLibraryRef, MusicService};
use mbv_queue::ServiceKind;

impl App {
    /// Add the folder a pick answered (design D3): `None` is the shell's
    /// cancelled pick, which changes nothing, and a folder the list already
    /// holds is dropped, so the same folder is never added twice. Otherwise the
    /// folder is saved with the revision raised, the folder statuses are read
    /// again, and this machine's Local Owner is told on the revision just
    /// written, so its share listeners follow the new list.
    ///
    /// A disabled Filesystem Service accepts no folder edit (spec
    /// `service-enablement` *The enabled flag gates the Service page's
    /// settings*): its page paints Add inactive, and an activation built from a
    /// stale frame changes nothing.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn add_filesystem_folder(&mut self, picked: Option<PathBuf>) {
        let Some(picked) = picked else {
            return;
        };
        if !self.service_enabled(Service::Filesystem) {
            return;
        }
        let path = folder_path(&picked);
        let folders = {
            let config = self.config.lock().unwrap();
            if config
                .filesystem
                .folders
                .iter()
                .any(|folder| folder_path(folder) == path)
            {
                return;
            }
            let mut folders = config.filesystem.folders.clone();
            folders.push(path);
            folders
        };
        if let Some(revision) = self.save_filesystem_folders(folders) {
            self.filesystem_folders_changed(revision, &[]);
        }
    }

    /// Remove `folder` from the list (design D3). Remove changes no file on
    /// disk and keeps the queue: only the folder list and the folder statuses
    /// follow. The tab of the removed folder normalizes to Home, so the selected
    /// destination never outlives the folder it browsed. A disabled Filesystem
    /// Service accepts no folder edit (spec `service-enablement` *The enabled
    /// flag gates the Service page's settings*), so its Remove changes nothing.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn remove_filesystem_folder(&mut self, folder: &Path) {
        if !self.service_enabled(Service::Filesystem) {
            return;
        }
        let path = folder_path(folder);
        let (folders, removed) = {
            let config = self.config.lock().unwrap();
            let Some(index) = config
                .filesystem
                .folders
                .iter()
                .position(|folder| folder_path(folder) == path)
            else {
                return;
            };
            let mut folders = config.filesystem.folders.clone();
            let removed = folders.remove(index);
            (folders, removed)
        };
        // A Filesystem tab is addressed by its index among the readable folders,
        // not the configured list, so the selected folder is remembered by path
        // and found again in the readable list without the removed folder (PR
        // 1174 review).
        let filesystem_tab = self.tab.library_index(ServiceKind::Filesystem);
        let selected = filesystem_tab
            .and_then(|index| self.filesystem_music_folder_path(index))
            .map(str::to_owned);
        let Some(revision) = self.save_filesystem_folders(folders) else {
            return;
        };
        if filesystem_tab.is_some() {
            let mut readable = self.filesystem_music_folder_paths();
            readable.retain(|listed| Some(listed.as_str()) != removed.to_str());
            self.tab = selected.map_or(TabSelection::Home, |selected| {
                TabSelection::from_filesystem_folder_path(&selected, &readable)
            });
        }
        self.filesystem_folders_changed(revision, std::slice::from_ref(&removed));
    }

    /// Save the Filesystem folder list `folders` with its revision raised, and
    /// answer the revision written (design D3). A failed save puts the folders
    /// and the revision back and reports it, so memory never contradicts the
    /// disk.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    fn save_filesystem_folders(&mut self, folders: Vec<PathBuf>) -> Option<u64> {
        let (previous, snapshot) = {
            let mut config = self.config.lock().unwrap();
            let previous = (
                config.filesystem.folders.clone(),
                config.filesystem.revision,
            );
            config.filesystem.folders = folders;
            config.filesystem.revision = config.filesystem.revision.saturating_add(1);
            (previous, config.clone())
        };
        match mbv_config::save_config_settings(&snapshot) {
            Ok(()) => Some(snapshot.filesystem.revision),
            Err(error) => {
                let mut config = self.config.lock().unwrap();
                config.filesystem.folders = previous.0;
                config.filesystem.revision = previous.1;
                drop(config);
                self.flash(
                    format!("Could not save the Filesystem folders: {error}"),
                    ToastSeverity::Error,
                );
                None
            }
        }
    }

    /// The step both folder edits end with (design D3): read each folder's
    /// status again under a raised generation, so the Service state follows the
    /// new list, and tell this machine's Local Owner on `revision`, so it ends
    /// the shares of a folder the list dropped.
    ///
    /// `removed` names the folders the edit took out of the list. Their Music
    /// state goes with them, as a Service replacement clears its catalog
    /// ([`Self::clear_filesystem_listings`]): an album-only shape a Client
    /// applied to a dropped folder would otherwise carry onto the same path the
    /// list adds again, and a level fill of the replaced list would stay
    /// `Loading` for the rest of the session, because the raised generation
    /// drops its landing.
    fn filesystem_folders_changed(&mut self, revision: u64, removed: &[PathBuf]) {
        // A removed folder presents no tab and a read under the new list may land
        // other rows, so the Music state of the list it replaced is dropped here
        // rather than painted against a destination the list no longer holds
        // (change `add-filesystem-service`, task 8.2). The album-only shape a
        // Client applied to a dropped folder ends with the folder, so the same
        // path added again takes the configured shape.
        for folder in removed {
            if let Some(library_id) = folder.to_str() {
                self.album_only_music_libraries.remove(&MusicLibraryRef {
                    service: MusicService::Filesystem,
                    library_id: library_id.to_owned(),
                });
            }
        }
        self.clear_filesystem_listings();
        self.start_filesystem_folder_read();
        self.signal_filesystem_owner(revision);
    }
}

/// The path a folder is compared and saved by (design D3): one trailing `/` is
/// trimmed, so picking `/music/` again is the folder `/music` the list already
/// holds. A path that is only `/` keeps it, because the root is its own folder.
fn folder_path(path: &Path) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_suffix('/')) {
        Some(trimmed) if !trimmed.is_empty() => PathBuf::from(trimmed),
        _ => path.to_path_buf(),
    }
}
