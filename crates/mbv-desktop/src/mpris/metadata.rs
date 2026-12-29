//! The `Metadata` property map of `org.mpris.MediaPlayer2.Player`.
//!
//! Non-test builds only: the map is built for a live D-Bus property read, and
//! the art lookup it uses (`art_url` in the parent module) is the `file://`
//! URI decision that also drives the polling loop's change detection.

use std::collections::HashMap;
use std::path::PathBuf;

use mbv_ctrl::player::PlayerStatus;
use mbv_emby_model::TICKS_PER_SECOND;
use zbus::{ObjectPath, Variant};

use super::art_url;

/// Whether a track shows. Art is resolved only while one does, because
/// resolving it can start a fetch.
pub(super) fn shows_track(s: &PlayerStatus) -> bool {
    s.active && !s.title.is_empty()
}

pub(super) fn make_metadata(
    s: &PlayerStatus,
    art: &dyn Fn() -> Option<PathBuf>,
) -> HashMap<String, Variant<'static>> {
    let mut m = HashMap::new();
    let track_id = ObjectPath::try_from(if shows_track(s) {
        "/org/mpris/MediaPlayer2/TrackList/Track1"
    } else {
        "/org/mpris/MediaPlayer2/TrackList/NoTrack"
    })
    .unwrap();
    m.insert("mpris:trackid".to_string(), Variant::new(track_id));
    if shows_track(s) {
        m.insert("xesam:title".to_string(), Variant::new(s.title.clone()));
        if s.runtime_ticks > 0 {
            let length_us = s.runtime_ticks * 1_000_000 / TICKS_PER_SECOND;
            m.insert("mpris:length".to_string(), Variant::new(length_us));
        }
        if let Some(art_url) = art_url(art) {
            m.insert("mpris:artUrl".to_string(), Variant::new(art_url));
        }
        if !s.artist.is_empty() {
            m.insert(
                "xesam:artist".to_string(),
                Variant::new(vec![s.artist.clone()]),
            );
        }
        if !s.album.is_empty() {
            m.insert("xesam:album".to_string(), Variant::new(s.album.clone()));
        }
    }
    m
}
