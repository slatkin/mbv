//! The icon a Library paints (design D1 of `add-miniview-navigation-rail`): one
//! enum over the Library types and the app's sections, the general icons the
//! user may choose, and the Service marks beside them. The core mints the icon,
//! so no window file names a destination or a collection type, and the CONTROL
//! level paints it as one `ControlGlyph::Library`.
//!
//! Every icon carries a stable text key, which the config file and Settings
//! carry, and [`GuiLibraryIcon::from_key`] is its inverse: a key the GUI does
//! not know reads `None`, so a saved choice it does not know acts as automatic.
//! The keys of the Service marks are the simple-icons slugs the mark table in
//! `window/service_mark/library_marks.rs` is keyed by, and the keys of the other
//! two groups are the Lucide names design D1's table lists.

use mbv_client_core::App;
use mbv_config::TabIdentity;
use mbv_queue::ServiceKind;

use super::GuiDestinationKind;
use super::launch::destinations::destination_identity;

/// The icon one Library, one app section, or one Service mark paints (design
/// D1): the type and section icons, then the general icons the user may choose,
/// then the Service marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiLibraryIcon {
    /// A Movies library: the `movies` collection type, and design D1's Lucide
    /// `film`.
    Movies,
    /// A TV library: the `tvshows` collection type, and Lucide `tv`.
    Tv,
    /// A Music library or a Subsonic music folder, and Lucide `music`.
    Music,
    /// A Music videos library: the `musicvideos` collection type, and Lucide
    /// `file-music`.
    MusicVideos,
    /// A Home videos library: the `homevideos` collection type, and Lucide
    /// `video`.
    HomeVideos,
    /// An Audiobooks library, and Lucide `headphones`.
    Audiobooks,
    /// A Books library: the `books` collection type, and Lucide `book-open`.
    Books,
    /// A Games library: the `games` collection type, and Lucide `gamepad-2`.
    Games,
    /// A Collections or boxsets library: the `boxsets` collection type, and
    /// Lucide `layers`.
    Collections,
    /// The Playlists section: the `playlists` collection type, and Lucide
    /// `list-music`.
    Playlists,
    /// A Live TV library: the `livetv` collection type, and Lucide
    /// `radio-tower`.
    LiveTv,
    /// A library whose type is missing or other, and the icon of an Emby
    /// library the GUI knows no type for: Lucide `folder`.
    Folder,
    /// The Queue section, and Lucide `list-video`.
    Queue,
    /// The Feeds section, and Lucide `rss`.
    Feeds,
    /// A Podcasts library, and Lucide `podcast`.
    Podcasts,
    /// The rail's overflow control, and Lucide `ellipsis`.
    Overflow,
    /// One of the general icons a Library may take: Lucide `star`.
    Star,
    /// Lucide `heart`, the general icon a Library may take.
    Heart,
    /// Lucide `globe`, the general icon a Library may take.
    Globe,
    /// Lucide `trophy`, the general icon a Library may take.
    Trophy,
    /// Lucide `baby`, the general icon a Library may take.
    Baby,
    /// Lucide `mic`, the general icon a Library may take.
    Mic,
    /// Lucide `graduation-cap`, the general icon a Library may take.
    GraduationCap,
    /// Lucide `flame`, the general icon a Library may take.
    Flame,
    /// Lucide `newspaper`, the general icon a Library may take.
    Newspaper,
    /// Lucide `plane`, the general icon a Library may take.
    Plane,
    /// Lucide `ghost`, the general icon a Library may take.
    Ghost,
    /// Lucide `palette`, the general icon a Library may take.
    Palette,
    /// The `YouTube` mark, `LIBRARY_MARKS`' `youtube`.
    YouTube,
    /// The `SoundCloud` mark.
    SoundCloud,
    /// The Spotify mark.
    Spotify,
    /// The Patreon mark.
    Patreon,
    /// The Emby mark.
    Emby,
    /// The Audiobookshelf mark.
    Audiobookshelf,
    /// The Twitch mark.
    Twitch,
    /// The Kick mark.
    Kick,
    /// The Vimeo mark.
    Vimeo,
    /// The Dailymotion mark.
    Dailymotion,
    /// The `TikTok` mark.
    TikTok,
    /// The Netflix mark.
    Netflix,
    /// The HBO Max mark.
    HboMax,
    /// The Paramount+ mark.
    ParamountPlus,
    /// The Apple TV mark.
    AppleTv,
    /// The Crunchyroll mark.
    Crunchyroll,
    /// The Plex mark.
    Plex,
    /// The Jellyfin mark.
    Jellyfin,
    /// The Apple Music mark.
    AppleMusic,
    /// The Apple Podcasts mark.
    ApplePodcasts,
    /// The `YouTube Music` mark.
    YouTubeMusic,
    /// The Bandcamp mark.
    Bandcamp,
    /// The Tidal mark.
    Tidal,
    /// The Deezer mark.
    Deezer,
    /// The Mixcloud mark.
    Mixcloud,
    /// The Last.fm mark.
    LastFm,
    /// The Pocket Casts mark.
    PocketCasts,
    /// The Overcast mark.
    Overcast,
    /// The Audible mark.
    Audible,
    /// The Audacity mark.
    Audacity,
}

impl GuiLibraryIcon {
    /// Every icon, in design D1's order: the type and section icons, the
    /// general icons, then the Service marks. Settings offers them in this
    /// order.
    pub const ALL: &[Self] = &[
        Self::Movies,
        Self::Tv,
        Self::Music,
        Self::MusicVideos,
        Self::HomeVideos,
        Self::Audiobooks,
        Self::Books,
        Self::Games,
        Self::Collections,
        Self::Playlists,
        Self::LiveTv,
        Self::Folder,
        Self::Queue,
        Self::Feeds,
        Self::Podcasts,
        Self::Overflow,
        Self::Star,
        Self::Heart,
        Self::Globe,
        Self::Trophy,
        Self::Baby,
        Self::Mic,
        Self::GraduationCap,
        Self::Flame,
        Self::Newspaper,
        Self::Plane,
        Self::Ghost,
        Self::Palette,
        Self::YouTube,
        Self::SoundCloud,
        Self::Spotify,
        Self::Patreon,
        Self::Emby,
        Self::Audiobookshelf,
        Self::Twitch,
        Self::Kick,
        Self::Vimeo,
        Self::Dailymotion,
        Self::TikTok,
        Self::Netflix,
        Self::HboMax,
        Self::ParamountPlus,
        Self::AppleTv,
        Self::Crunchyroll,
        Self::Plex,
        Self::Jellyfin,
        Self::AppleMusic,
        Self::ApplePodcasts,
        Self::YouTubeMusic,
        Self::Bandcamp,
        Self::Tidal,
        Self::Deezer,
        Self::Mixcloud,
        Self::LastFm,
        Self::PocketCasts,
        Self::Overcast,
        Self::Audible,
        Self::Audacity,
    ];

    /// The icon of an Emby collection type (design D1): the type compared
    /// without case, and the folder icon for a missing or an unknown one.
    #[must_use]
    pub fn from_collection_type(collection_type: Option<&str>) -> Self {
        match collection_type {
            Some(name) if name.eq_ignore_ascii_case("movies") => Self::Movies,
            Some(name) if name.eq_ignore_ascii_case("tvshows") => Self::Tv,
            Some(name) if name.eq_ignore_ascii_case("music") => Self::Music,
            Some(name) if name.eq_ignore_ascii_case("musicvideos") => Self::MusicVideos,
            Some(name) if name.eq_ignore_ascii_case("homevideos") => Self::HomeVideos,
            Some(name) if name.eq_ignore_ascii_case("audiobooks") => Self::Audiobooks,
            Some(name) if name.eq_ignore_ascii_case("books") => Self::Books,
            Some(name) if name.eq_ignore_ascii_case("games") => Self::Games,
            Some(name) if name.eq_ignore_ascii_case("boxsets") => Self::Collections,
            Some(name) if name.eq_ignore_ascii_case("playlists") => Self::Playlists,
            Some(name) if name.eq_ignore_ascii_case("livetv") => Self::LiveTv,
            Some(_) | None => Self::Folder,
        }
    }

    /// The icon a destination paints (design D1): the collection type of the
    /// Emby library it names, the audiobooks and podcast icons for an
    /// Audiobookshelf library of that kind, and the music icon for a Subsonic
    /// music folder. `None` for Home, which names no library, and for a Music
    /// destination no Service makes.
    #[must_use]
    pub fn for_destination(app: &App, kind: GuiDestinationKind) -> Option<Self> {
        match kind {
            GuiDestinationKind::Home => None,
            GuiDestinationKind::Feeds => Some(Self::Feeds),
            GuiDestinationKind::Shows { lib_idx } | GuiDestinationKind::Library { lib_idx } => {
                Some(Self::from_collection_type(
                    app.emby_library_collection_type(lib_idx),
                ))
            }
            GuiDestinationKind::Audiobooks { .. } => Some(Self::Audiobooks),
            GuiDestinationKind::Podcasts { .. } => Some(Self::Podcasts),
            GuiDestinationKind::Music { dest } => match dest.service {
                ServiceKind::Emby => Some(Self::from_collection_type(
                    app.emby_library_collection_type(dest.lib_idx),
                )),
                ServiceKind::Subsonic => Some(Self::Music),
                ServiceKind::Audiobookshelf => None,
            },
        }
    }

    /// The icon's stable text key: what the config file and Settings carry.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Movies => "film",
            Self::Tv => "tv",
            Self::Music => "music",
            Self::MusicVideos => "file-music",
            Self::HomeVideos => "video",
            Self::Audiobooks => "headphones",
            Self::Books => "book-open",
            Self::Games => "gamepad-2",
            Self::Collections => "layers",
            Self::Playlists => "list-music",
            Self::LiveTv => "radio-tower",
            Self::Folder => "folder",
            Self::Queue => "list-video",
            Self::Feeds => "rss",
            Self::Podcasts => "podcast",
            Self::Overflow => "ellipsis",
            Self::Star => "star",
            Self::Heart => "heart",
            Self::Globe => "globe",
            Self::Trophy => "trophy",
            Self::Baby => "baby",
            Self::Mic => "mic",
            Self::GraduationCap => "graduation-cap",
            Self::Flame => "flame",
            Self::Newspaper => "newspaper",
            Self::Plane => "plane",
            Self::Ghost => "ghost",
            Self::Palette => "palette",
            Self::YouTube => "youtube",
            Self::SoundCloud => "soundcloud",
            Self::Spotify => "spotify",
            Self::Patreon => "patreon",
            Self::Emby => "emby",
            Self::Audiobookshelf => "audiobookshelf",
            Self::Twitch => "twitch",
            Self::Kick => "kick",
            Self::Vimeo => "vimeo",
            Self::Dailymotion => "dailymotion",
            Self::TikTok => "tiktok",
            Self::Netflix => "netflix",
            Self::HboMax => "hbomax",
            Self::ParamountPlus => "paramountplus",
            Self::AppleTv => "appletv",
            Self::Crunchyroll => "crunchyroll",
            Self::Plex => "plex",
            Self::Jellyfin => "jellyfin",
            Self::AppleMusic => "applemusic",
            Self::ApplePodcasts => "applepodcasts",
            Self::YouTubeMusic => "youtubemusic",
            Self::Bandcamp => "bandcamp",
            Self::Tidal => "tidal",
            Self::Deezer => "deezer",
            Self::Mixcloud => "mixcloud",
            Self::LastFm => "lastdotfm",
            Self::PocketCasts => "pocketcasts",
            Self::Overcast => "overcast",
            Self::Audible => "audible",
            Self::Audacity => "audacity",
        }
    }

    /// The icon `key` names, or `None` for a key this build does not know.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|icon| icon.key() == key)
    }
}

/// The config key a Service library's icon choice is saved under (design D6):
/// `"<service>:<library id>"`, the Service named by its `secret_name`. The
/// Settings card and the tab projection both mint the text here, so the choice
/// one writes is the key the other reads.
#[must_use]
pub(crate) fn library_icon_key(identity: &TabIdentity) -> Option<String> {
    match identity {
        TabIdentity::ServiceLibrary { kind, library_id } => {
            Some(format!("{}:{library_id}", kind.secret_name()))
        }
        TabIdentity::Home | TabIdentity::Feeds => None,
    }
}

/// The icon a presented destination paints (design D1, D6): the choice the
/// user saved for its library when this build knows that icon, and the type's
/// icon otherwise.
///
/// An aggregate destination merges several libraries into one tab, and the
/// spec gives it the icon of its members' type, so it never takes one
/// library's choice: it paints what an automatic choice paints.
#[must_use]
pub(crate) fn destination_icon(app: &App, kind: GuiDestinationKind) -> Option<GuiLibraryIcon> {
    chosen_icon(app, kind).or_else(|| GuiLibraryIcon::for_destination(app, kind))
}

/// The choice the user saved for the destination, or `None` when it paints its
/// type's icon: no choice is saved, the saved text names no icon this build
/// knows, the destination merges several libraries, or it names no Service
/// library.
fn chosen_icon(app: &App, kind: GuiDestinationKind) -> Option<GuiLibraryIcon> {
    if is_aggregate(app, kind) {
        return None;
    }
    let key = library_icon_key(&destination_identity(app, kind)?)?;
    let text = app.with_config(|config| config.library_icons.get(&key).cloned())?;
    GuiLibraryIcon::from_key(&text)
}

/// Whether `kind` merges several libraries into one tab (design D1, D6).
fn is_aggregate(app: &App, kind: GuiDestinationKind) -> bool {
    match kind {
        // Home, Feeds, and an Audiobookshelf library each name one destination
        // of their own, whatever its kind.
        GuiDestinationKind::Home
        | GuiDestinationKind::Feeds
        | GuiDestinationKind::Audiobooks { .. }
        | GuiDestinationKind::Podcasts { .. } => false,
        GuiDestinationKind::Music { dest } => {
            super::aggregate::music_aggregate_members(app, dest).is_some()
        }
        GuiDestinationKind::Shows { lib_idx } | GuiDestinationKind::Library { lib_idx } => {
            super::aggregate::aggregate_members(app, lib_idx).is_some()
        }
    }
}

#[cfg(test)]
mod tests;
