//! The level fill (add-subsonic-service D2): the shared Music flow's one
//! album-artist fill per level, dispatched on the Service that owns the
//! library. Emby keeps its recursive `Audio` listing and five-track vote; the
//! fill state keys by `MusicKey`, so equal level ids of two Services never
//! share one fill.

use crate::app::App;
use mbv_music_model::MusicLibraryRef;
use mbv_queue::ServiceKind;

impl App {
    /// Fill the album-artist rows of `level` in `library` (design D2). The
    /// fill is best-effort and asynchronous: it dedupes on the level's
    /// `MusicKey`-keyed `LevelFillState`, and its answer arrives as one
    /// `LibEvent::Music(MusicEvent::AlbumArtistLevelFetched)`.
    pub(in crate::app) fn music_fill_level(&mut self, library: &MusicLibraryRef, level: &str) {
        match library.service {
            ServiceKind::Emby => self.emby_fill_level(library, level),
            // Audiobookshelf holds books and podcasts and never a Music
            // library, so it has no level to fill; Subsonic fills its own
            // levels in task 9.3 of add-subsonic-service.
            ServiceKind::Audiobookshelf | ServiceKind::Subsonic => {}
        }
    }
}
