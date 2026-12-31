//! The Music shape rules: the resolved `music.levels` of a library, the
//! album-only override a Client sets on one library, and the Filesystem and
//! Subsonic shape reads the configuration answers.

use crate::app::{App, BrowseLevel};
use mbv_emby_model::EmbyItem;
use mbv_music_model::{MusicLibraryRef, MusicService};

/// The album-only shape an overridden library resolves to (design D3): the
/// library's own children are the albums, so the library itself is the one
/// implicit group.
fn album_only_music_levels() -> &'static [String] {
    static LEVELS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    LEVELS.get_or_init(|| vec!["album".to_string()]).as_slice()
}

/// True for the group-less configuration `levels = ["album"]`: the library's
/// own children are the albums, so the library itself is the one implicit
/// group (a synthetic group level above the album level).
pub(in crate::app) fn is_implicit_group_levels(music_levels: &[String]) -> bool {
    matches!(music_levels, [only] if only == "album")
}

/// The nav-stack depth of the album level in the grouped shape: the configured
/// level count, plus the synthetic group level an implicit-group config lacks.
pub(in crate::app) fn grouped_music_depth(music_levels: &[String]) -> usize {
    music_levels.len() + usize::from(is_implicit_group_levels(music_levels))
}

/// Whether `nav_stack` has the depth and level order the grouped shape of
/// `music_levels` takes.
pub(in crate::app) fn is_grouped_music_path(
    music_levels: &[String],
    nav_stack: &[BrowseLevel],
) -> bool {
    if is_implicit_group_levels(music_levels) {
        return nav_stack.len() == 2;
    }
    music_levels.first().is_some_and(|level| level == "group")
        && nav_stack.len() >= 2
        && music_levels
            .get(nav_stack.len() - 1)
            .is_some_and(|level| level == "album")
}

impl App {
    /// Treat the library with `library_id` as album-only (design D3): its
    /// configured `music.levels` are ignored, so a `"group"` entry there
    /// never yields a folder group and the library itself is the one
    /// implicit group. The intent is inert until a Client calls it.
    pub fn set_library_music_album_only(&mut self, library: &MusicLibraryRef) {
        self.album_only_music_libraries.insert(library.clone());
    }

    /// Stop treating the library with `library` as album-only (design D3):
    /// the override a Client applied ends, and the library keeps its
    /// configured shape again. The intent is inert until a Client calls it.
    pub fn clear_library_music_album_only(&mut self, library: &MusicLibraryRef) {
        self.album_only_music_libraries.remove(library);
    }

    /// Whether the override set holds an album-only entry for the library
    /// `library_id` of `service` (change `close-music-model-seam`, design D4).
    /// The set holds only aggregate members, so the scan is short, and the
    /// read makes no `String`.
    fn is_album_only(&self, service: MusicService, library_id: &str) -> bool {
        self.album_only_music_libraries
            .iter()
            .any(|library| library.service == service && library.library_id == library_id)
    }

    /// The music shape `lib_idx` browses by (design D3): the album-only shape
    /// when a Client overrode this library, else the configured shape. Every
    /// grouped-music predicate and depth read resolves through this one
    /// helper, so an override applies to the whole shape, never part of it.
    pub(in crate::app) fn music_levels_for(&self, lib_idx: usize) -> &[String] {
        let album_only = self
            .libs
            .get(lib_idx)
            .is_some_and(|lib| self.is_album_only(MusicService::Emby, lib.library.id.as_str()));
        if album_only {
            album_only_music_levels()
        } else {
            self.music_levels.as_slice()
        }
    }

    /// The resolved music shape for the library with `library_id`, for call
    /// sites that hold the ID rather than the index (the album-index build
    /// path). An unknown ID has no override, so it resolves to the configured
    /// shape, as an out-of-range index does.
    pub(in crate::app) fn music_levels_for_library(&self, library_id: &str) -> &[String] {
        match self
            .libs
            .iter()
            .position(|lib| lib.library.id == library_id)
        {
            Some(lib_idx) => self.music_levels_for(lib_idx),
            None => self.music_levels.as_slice(),
        }
    }

    /// True when mbv should show the combined music group view:
    /// a group-selector bar at top with the album list below.
    /// Activated when the library's resolved `music.levels` starts with
    /// `"group"` and the nav stack has a group level plus an album level above
    /// it, or when the resolved shape is album-only.
    pub fn is_grouped_music_library(&self, lib_idx: usize) -> bool {
        let Some(lib) = self.libs.get(lib_idx) else {
            return false;
        };
        if lib.library.collection_type != "music" {
            return false;
        }
        let levels = self.music_levels_for(lib_idx);
        levels.first().is_some_and(|level| level == "group") || is_implicit_group_levels(levels)
    }

    /// The synthetic group item an implicit-group library (`levels =
    /// ["album"]`) shows as its one group: the library itself, so the group's
    /// id is the library id and every group-scoped query (the album listing,
    /// the recursive artist fill) addresses the library's own children.
    pub(in crate::app) fn implicit_music_group(&self, lib_idx: usize) -> Option<EmbyItem> {
        let lib = self.libs.get(lib_idx)?;
        (lib.library.collection_type == "music"
            && is_implicit_group_levels(self.music_levels_for(lib_idx)))
        .then(|| {
            let mut group = EmbyItem::folder(
                lib.library.id.clone(),
                lib.library.display_name(),
                String::new(),
            );
            group.item_type = "Folder".into();
            group
        })
    }

    /// The `[filesystem.music] levels` list the Filesystem folder shape is read
    /// with (change `add-filesystem-service`, design D2, D4).
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    #[must_use]
    pub(in crate::app) fn filesystem_music_levels(&self) -> Vec<String> {
        self.config.lock().unwrap().filesystem.music.levels.clone()
    }

    /// Whether the Filesystem shape is the album-only one, `["album"]`: the
    /// folder's own sub-folders are then the albums of one implicit group,
    /// which is the library folder itself (change `add-filesystem-service`,
    /// design D4). Two or more readable folders with aggregation on take the
    /// same shape, because an aggregate's members are its collections and their
    /// own sub-folders are its albums (spec `filesystem-music-library`,
    /// *Filesystem folders aggregate on their own*).
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    #[must_use]
    pub(in crate::app) fn filesystem_album_only(&self) -> bool {
        let (album_only, aggregate_libraries) = {
            let config = self.config.lock().unwrap();
            let settings = &config.filesystem.music;
            (
                matches!(settings.levels.as_slice(), [only] if only == "album"),
                settings.aggregate_libraries,
            )
        };
        album_only || (aggregate_libraries && self.filesystem_music_folder_count() >= 2)
    }

    /// Whether the Filesystem folder `library_id` presents its own children as
    /// the albums of one implicit group (change `add-filesystem-service`, design
    /// D4): the configured album-only shape, or a Client's album-only override
    /// of that folder. An aggregate destination's members take the override, so
    /// their shape stays the album-only shape its collections report.
    #[must_use]
    pub(in crate::app) fn filesystem_album_only_for(&self, library_id: &str) -> bool {
        self.is_album_only(MusicService::Filesystem, library_id) || self.filesystem_album_only()
    }

    /// Whether the configured Subsonic shape is the album-only one, before any
    /// Client override of one folder (design D6, D7): the level warm-up reads
    /// it to decide how a folder names its groups, and the per-library rule
    /// starts from it.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader of
    /// it already does.
    #[must_use]
    pub(in crate::app) fn subsonic_shape_album_only(&self) -> bool {
        let levels = self.config.lock().unwrap().subsonic_music.levels.clone();
        matches!(levels.as_slice(), [only] if only == "album")
    }

    /// Whether the Subsonic library `library_id` presents its folder's own
    /// children as the albums of one implicit group (design D6 of
    /// `add-subsonic-service`): the default `["album"]` shape, or a Client's
    /// album-only override of that folder. An aggregate destination's members
    /// take the override, so their shape stays the album-only shape its groups
    /// report. The configuration parser answers only `["album"]` or `["group",
    /// "album"]`, so any other value here is the group shape.
    #[must_use]
    pub(in crate::app) fn subsonic_album_only_for(&self, library_id: &str) -> bool {
        self.is_album_only(MusicService::Subsonic, library_id) || self.subsonic_shape_album_only()
    }
}
