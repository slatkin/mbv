mod browse_dispatch;
mod confirm_keys;
pub mod key_policy;
pub use key_policy::{
    OverlayFocus, RemoteControlTarget, RouterNow, RouterOverlayState, RouterPlaybackState,
};
mod lib_keys;
mod playlist_keys;
mod queue_keys;
pub mod resolver;
pub mod router;
mod search_sidebar_keys;

use super::{App, PanelFocus};
use mbv_emby_model::EmbyItem;
use mbv_queue::ServiceKind;

impl crate::app::input::RouterNow for App {
    /// The core's armed bit, read through the router's neutral access
    /// (design D6 of `decouple-client-core`): the router resolves a Client's
    /// prefix state without a snapshot field the Client has to copy.
    fn prefix_armed(&self) -> bool {
        self.prefix_armed
    }
}

impl App {
    #[must_use]
    pub fn context_menu_play_state(item: &EmbyItem) -> bool {
        if item.is_folder {
            item.unplayed_item_count == 0
        } else {
            item.played
        }
    }

    #[must_use]
    pub fn context_menu_lib_idx(&self) -> Option<usize> {
        if matches!(self.effective_panel_focus(), PanelFocus::Library) {
            self.tab.library_index(ServiceKind::Emby)
        } else {
            None
        }
    }

    /// Home + one tab per library (no Queue tab -- the queue is the
    /// always-visible left column, not a tab). The Subsonic Music folders take
    /// the positions after the Audiobookshelf libraries, as the strip order
    /// states (change `add-subsonic-service`, design D13); the readable
    /// Filesystem folders follow them (change `add-filesystem-service`, design
    /// D4), and the trailing tabs — the OPDS Books catalog, then Feeds — follow
    /// those (change `add-opds-ebook-reader`, design D4).
    #[must_use]
    pub fn tab_count(&self) -> usize {
        1 + self.libs.len()
            + self.audiobookshelf_libraries.len()
            + self.subsonic_runtime.folders.len()
            + self.filesystem_music_folder_count()
            + self.tab_tail().len()
    }

    /// The saved prefs document, or an empty one when none is saved or it
    /// cannot be read.
    #[must_use]
    pub fn load_prefs() -> serde_json::Value {
        let path = crate::app::config::prefs_path();
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .unwrap_or_default()
    }

    /// Write one Client-owned preference key: read the prefs file, change the
    /// key, write it back (design D4). Each Client persists its own keys this
    /// way; the core never writes them from `save_prefs`.
    pub fn save_client_pref(key: &str, value: serde_json::Value) {
        let path = crate::app::config::prefs_path();
        let mut v = read_prefs_object(&path);
        v[key] = value;
        write_prefs_object(&path, &v);
    }

    pub(in crate::app) fn save_prefs(&self) {
        let path = crate::app::config::prefs_path();
        // Launch state is written only by the exit snapshot path; these
        // writes are for unrelated preferences.
        let mut v = read_prefs_object(&path);
        v["ui_volume"] = serde_json::json!(self.ui_volume);
        v["mute_on"] = serde_json::json!(self.mute_on);
        v["pre_mute_volume"] = serde_json::json!(self.pre_mute_volume);
        v["queue_column_width"] = serde_json::json!(self.queue_column_width);
        v["visual_slot_hidden"] = serde_json::json!(self.visual_slot_hidden);
        write_prefs_object(&path, &v);
    }
}

/// The prefs file as a JSON object, or an empty object when it is missing,
/// unreadable, or not an object.
fn read_prefs_object(path: &std::path::Path) -> serde_json::Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}))
}

/// Serialize and write the prefs object. A failure is silent, as before.
fn write_prefs_object(path: &std::path::Path, value: &serde_json::Value) {
    if let Ok(s) = serde_json::to_string(value) {
        let _ = std::fs::write(path, s);
    }
}

#[cfg(test)]
mod prefs_tests {
    use super::App;

    /// Each prefs test writes its own prefs file, so the tests never race on
    /// one shared file.
    fn stub() -> (App, crate::app::config::TestStateDirGuard) {
        let guard = crate::app::config::TestStateDirGuard::new();
        (crate::app::tests::make_app_stub(), guard)
    }

    #[test]
    fn visual_slot_hidden_prefs_round_trip() {
        let (mut app, _guard) = stub();

        app.visual_slot_hidden = true;
        app.save_prefs();
        assert_eq!(
            App::load_prefs()["visual_slot_hidden"].as_bool(),
            Some(true)
        );
    }

    /// `list_pane_width` is a Client key (design D4): the core's `save_prefs`
    /// leaves it alone, and `save_client_pref` writes it.
    #[test]
    fn list_pane_width_prefs_round_trip_width_and_null() {
        let (app, _guard) = stub();

        App::save_client_pref("list_pane_width", serde_json::json!(42));
        assert_eq!(App::load_prefs()["list_pane_width"].as_u64(), Some(42));

        App::save_client_pref("list_pane_width", serde_json::Value::Null);
        assert!(App::load_prefs()["list_pane_width"].is_null());

        app.save_prefs();
        assert!(App::load_prefs()["list_pane_width"].is_null());
    }

    /// Design D4: `save_client_pref` reads the file, changes its one key, and
    /// writes it back, leaving every other key in place.
    #[test]
    fn save_client_pref_changes_one_key_and_keeps_the_others() {
        let (mut app, _guard) = stub();
        app.visual_slot_hidden = true;
        app.save_prefs();

        App::save_client_pref("a_client_key", serde_json::json!(7));

        let prefs = App::load_prefs();
        assert_eq!(prefs["a_client_key"].as_u64(), Some(7));
        assert_eq!(prefs["visual_slot_hidden"].as_bool(), Some(true));
    }
}
