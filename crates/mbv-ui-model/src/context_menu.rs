use mbv_emby_model::EmbyItem;
use mbv_queue::{FeedEntry, QueueItem, QueueSlotId};

#[derive(Clone, Debug)]
pub enum BulkRemoveTarget {
    ContinueWatching(Box<EmbyItem>),
    Queue(QueueSlotId),
}
use crate::filesystem::FilesystemItemTarget;
use crate::geom::Rect;

use crate::media_list::SelectionOrigin;
use crate::targets::HomeItemTarget;

/// Values resolved when a context menu opens. The overlay never re-resolves
/// these values after focus changes.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextActionSnapshot<T> {
    pub origin: SelectionOrigin,
    pub values: Vec<T>,
}

/// Destination-qualified targets supplied by row context-menu requests.
#[derive(Clone, Debug, PartialEq)]
pub enum ContextMenuTargets {
    Home(Vec<HomeItemTarget>),
    Emby(Vec<EmbyItem>),
    Queue(Vec<QueueSlotId>),
    Feeds(Vec<FeedEntry>),
    Audiobookshelf(Vec<AudiobookshelfMenuTarget>),
}

/// One Audiobookshelf row a context menu targets, resolved to its
/// provider-native identity (standard-media-context-menus design D1). A
/// dedicated type keeps Emby or Feed identities from reaching an
/// Audiobookshelf action; `QueueItemContentId` would allow that mixture.
#[derive(Clone, Debug, PartialEq)]
pub enum AudiobookshelfMenuTarget {
    Episode {
        library_item_id: String,
        episode_id: String,
    },
    Book {
        library_item_id: String,
    },
}

impl AudiobookshelfMenuTarget {
    /// The menu target for one Audiobookshelf queue item's provider-native
    /// identity. Shared by the destination menu builders and the Home
    /// `Recently added` paths so the episode/book mapping lives in one place.
    #[must_use]
    pub fn for_item(item: &mbv_queue::AudiobookshelfItem) -> Self {
        match item {
            mbv_queue::AudiobookshelfItem::Episode(episode) => Self::Episode {
                library_item_id: episode.library_item_id.clone(),
                episode_id: episode.episode_id.clone(),
            },
            mbv_queue::AudiobookshelfItem::Book(book) => Self::Book {
                library_item_id: book.library_item_id.clone(),
            },
        }
    }
}
use unicode_width::UnicodeWidthStr;

use crate::settings::PanelFocus;

/// How a context menu's position is anchored. A keyboard-opened menu keeps a
/// selected-item anchor resolved from each fresh frame's layout; a
/// mouse-opened menu is independent of selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextMenuAnchor {
    /// Keyboard opening: anchor to the focused panel's selected item.
    SelectedItem(PanelFocus),
    /// Mouse opening: anchor to the pointer that the Client recorded. The
    /// click cell is Client state (design D6): the core never carries it.
    Pointer,
}

/// The containing panel a context menu is clamped inside. The library panel
/// and the queue panel are distinct surfaces with distinct geometry.
/// A request to locate a media item in its library destination ("Find in
/// Library", Global Search result activation, or Home Hero title link).
///
/// Every identity below is optional where a caller may not know it: a queue
/// item carries no library identity, and a Global Search hit carries only the
/// folders its result named. A lookup resolves the destination from the ids it
/// is given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FindInLibraryRequest {
    /// An Emby item identified by its Service id and type.
    Emby { item_id: String, item_type: String },
    /// A Subsonic track carrying its own library, folder pair, album, and
    /// track ids. `group_id` is absent in the album-only shape, and a search
    /// hit names only the folders it reached.
    Subsonic {
        library_id: String,
        group_id: Option<String>,
        artist_name: Option<String>,
        album_id: Option<String>,
        track_id: Option<String>,
    },
    /// An Audiobookshelf book identified by its `library_item_id`.
    AudiobookshelfBook {
        library_id: Option<String>,
        library_item_id: String,
    },
    /// An Audiobookshelf podcast episode identified by its show and episode
    /// ids. `episode_id` is absent for a podcast-level result.
    AudiobookshelfPodcast {
        library_id: Option<String>,
        library_item_id: String,
        episode_id: Option<String>,
    },
    /// A Feed subscription, identified by its URL alone.
    FeedSubscription { feed_url: String },
    /// A Feed entry identified by its subscription URL and entry guid.
    Feed { feed_url: String, guid: String },
    /// A Filesystem track (change `add-filesystem-service`, task 8.7):
    /// `origin` is the machine that holds the file, `library` the added folder's
    /// absolute path, and `path` the track's path relative to that folder.
    Filesystem {
        origin: String,
        library: String,
        path: String,
    },
}

impl FindInLibraryRequest {
    /// Derive the library lookup request for a queue item, or `None` for item
    /// kinds that belong to no library (Twitch, or a legacy identity-less Feed
    /// entry). A queue item never knows its library id, so every derived request
    /// leaves `library_id` absent.
    #[must_use]
    pub fn from_queue_item(item: &QueueItem) -> Option<Self> {
        match item {
            QueueItem::Emby(emby) => Some(Self::Emby {
                item_id: emby.id.clone(),
                item_type: emby.item_type.clone(),
            }),
            QueueItem::Subsonic(track) => Some(Self::Subsonic {
                library_id: track.library_id.clone(),
                group_id: (!track.group_id.is_empty()).then(|| track.group_id.clone()),
                artist_name: None,
                album_id: Some(track.album_id.clone()),
                track_id: Some(track.track_id.clone()),
            }),
            QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Book(book)) => {
                Some(Self::AudiobookshelfBook {
                    library_id: None,
                    library_item_id: book.library_item_id.clone(),
                })
            }
            QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Episode(episode)) => {
                Some(Self::AudiobookshelfPodcast {
                    library_id: None,
                    library_item_id: episode.library_item_id.clone(),
                    episode_id: Some(episode.episode_id.clone()),
                })
            }
            QueueItem::Feed(entry) => entry.feed_id.as_ref().map(|feed_url| Self::Feed {
                feed_url: feed_url.clone(),
                guid: entry.guid.clone(),
            }),
            // A Filesystem track carries the machine that holds its file, its
            // folder, and its own path there, which is all its find needs
            // (change `add-filesystem-service`, task 8.7).
            QueueItem::Filesystem(track) => Some(Self::Filesystem {
                origin: track.origin.clone(),
                library: track.library.clone(),
                path: track.path.clone(),
            }),
            // A Twitch item belongs to no library, so it names no destination.
            QueueItem::Twitch(_) => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum ContextAction {
    Play,
    PlaySelection(Vec<EmbyItem>),
    ShuffleSelection(Vec<EmbyItem>),
    EnqueueSelection(Vec<EmbyItem>),
    RemoveSelection(Vec<BulkRemoveTarget>),
    MarkPlayedSelection(Vec<String>),
    MarkUnplayedSelection(Vec<String>),
    /// Play the queue item at this explicit index (split-queue-cursor-
    /// ownership D2): the queue menu retains the index resolved when the
    /// menu opened (the right-clicked slot), so a follow update to
    /// `queue_cursor` cannot redirect playback to another row.
    PlayQueue(usize),
    PlayFolder(String),
    ShuffleFolder(String),
    /// Shuffle the Music row the menu belongs to (change
    /// `add-subsonic-service` design D3, D12): an album of the shared Music
    /// flow, or the artist an artist row groups. The row's own
    /// `MusicRowTarget` names what plays, so the entry carries no folder id and
    /// the seam's executor runs it.
    ShuffleMusicRow,
    Enqueue,
    EnqueueFolder(Box<EmbyItem>),
    MarkPlayed(String),
    MarkUnplayed(String),
    /// Set or clear the item's Emby per-user favourite flag (emby-favourites
    /// design D2): the entry carries the stable item id, and the executor
    /// writes the server's returned state over every App-held copy.
    Favourite(String),
    Unfavourite(String),
    RemoveFromContinueWatching,
    RemoveFromQueue(usize),
    /// Empty the whole Bound queue through the same prompt the `c` chord
    /// raises (`App::request_clear_queue`). The GUI row menu's clear entry
    /// sends it; the TUI's row menu does not list it today.
    ClearQueue,
    /// Locate a media item in its library destination ("Find in Library").
    FindInLibrary(FindInLibraryRequest),
    FeedsPlay(Vec<FeedEntry>),
    FeedsShuffle(Vec<FeedEntry>),
    FeedsEnqueue(Vec<FeedEntry>),
    FeedsMarkPlayed(Vec<FeedEntry>),
    FeedsMarkUnplayed(Vec<FeedEntry>),
    AudiobookshelfPlay(Vec<AudiobookshelfMenuTarget>),
    AudiobookshelfShuffle(Vec<AudiobookshelfMenuTarget>),
    AudiobookshelfEnqueue(Vec<AudiobookshelfMenuTarget>),
    AudiobookshelfMarkPlayed(Vec<AudiobookshelfMenuTarget>),
    AudiobookshelfMarkUnplayed(Vec<AudiobookshelfMenuTarget>),
    /// Home mixed-Service selection play (spec `home-latest-sections`,
    /// "Home actions resolve the row's own section and Service identity"): a
    /// multi-selection spanning Services offers only Play and Enqueue,
    /// and both carry the shell-resolved queue items in display order.
    HomePlaySelection(Vec<QueueItem>),
    /// Home mixed-Service selection enqueue (same terms as
    /// [`ContextAction::HomePlaySelection`]).
    HomeEnqueueSelection(Vec<QueueItem>),
    /// Reorder the Bound queue once at random with the playing slot first
    /// (queue-content-shuffle design D6).
    ShuffleQueue,
    /// Select the queue visual slot's system-audio visualizer (the visual
    /// slot's chrome menu). The menu resolves the current selection when it
    /// builds, so this action carries the target content, never a toggle.
    ShowVisualizer,
    /// Select the queue visual slot's artwork (the visual slot's chrome
    /// menu).
    ShowMediaArt,
    /// Hide the queue visual slot (the visual slot's chrome menu). The `h`
    /// action toggles the same persisted state.
    HideVisualSlot,
    /// Rename one Filesystem library item (change
    /// `filesystem-item-rename-delete`, task 2.1): the target names the item
    /// by its library folder, its absolute path on disk, and its kind.
    FilesystemRename(FilesystemItemTarget),
    /// Delete one or more Filesystem library items (same change): every
    /// target is named the same way, so one confirmation covers the whole
    /// selection.
    FilesystemDelete(Vec<FilesystemItemTarget>),
}

impl ContextAction {
    /// Whether the action shuffles the row's items (gui-row-hover-actions
    /// design D4): a row's hover Shuffle control runs the row menu's own
    /// shuffle entry, so it finds that entry by this question rather than by
    /// its label or its index. Every variant is named, so a new action has to
    /// say whether it shuffles.
    #[must_use]
    pub fn is_shuffle(&self) -> bool {
        match self {
            Self::ShuffleSelection(_)
            | Self::ShuffleFolder(_)
            | Self::ShuffleMusicRow
            | Self::FeedsShuffle(_)
            | Self::AudiobookshelfShuffle(_) => true,
            Self::Play
            | Self::PlaySelection(_)
            | Self::EnqueueSelection(_)
            | Self::RemoveSelection(_)
            | Self::MarkPlayedSelection(_)
            | Self::MarkUnplayedSelection(_)
            | Self::PlayQueue(_)
            | Self::PlayFolder(_)
            | Self::Enqueue
            | Self::EnqueueFolder(_)
            | Self::MarkPlayed(_)
            | Self::MarkUnplayed(_)
            | Self::Favourite(_)
            | Self::Unfavourite(_)
            | Self::RemoveFromContinueWatching
            | Self::RemoveFromQueue(_)
            | Self::ClearQueue
            | Self::FindInLibrary(_)
            | Self::FeedsPlay(_)
            | Self::FeedsEnqueue(_)
            | Self::FeedsMarkPlayed(_)
            | Self::FeedsMarkUnplayed(_)
            | Self::AudiobookshelfPlay(_)
            | Self::AudiobookshelfEnqueue(_)
            | Self::AudiobookshelfMarkPlayed(_)
            | Self::AudiobookshelfMarkUnplayed(_)
            | Self::HomePlaySelection(_)
            | Self::HomeEnqueueSelection(_)
            | Self::ShuffleQueue
            | Self::ShowVisualizer
            | Self::ShowMediaArt
            | Self::HideVisualSlot
            | Self::FilesystemRename(_)
            | Self::FilesystemDelete(_) => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ContextMenuEntry {
    pub label: &'static str,
    pub action: Option<ContextAction>,
    /// The key chord that selects the entry directly, when its surface paints
    /// one (add-tauri-gui-client row 6.2: the GUI Client's row menu shows the
    /// canvas's key hints). `None` for a menu whose entries select through
    /// cursor navigation only — the TUI Client's menus.
    pub key_hint: Option<&'static str>,
}

/// The Rename and Delete entries one Filesystem target offers, with the labels
/// the surface paints (change `filesystem-item-rename-delete`): every menu
/// that offers both builds the same pair, so one helper mints it.
#[must_use]
pub fn filesystem_rename_delete_entries(
    target: &FilesystemItemTarget,
    rename_label: &'static str,
    delete_label: &'static str,
) -> [ContextMenuEntry; 2] {
    [
        ContextMenuEntry {
            label: rename_label,
            action: Some(ContextAction::FilesystemRename(target.clone())),
            key_hint: None,
        },
        ContextMenuEntry {
            label: delete_label,
            action: Some(ContextAction::FilesystemDelete(vec![target.clone()])),
            key_hint: None,
        },
    ]
}

#[must_use]
pub fn is_bulk_action(action: Option<&ContextAction>) -> bool {
    match action {
        Some(
            ContextAction::PlaySelection(_)
            | ContextAction::ShuffleSelection(_)
            | ContextAction::EnqueueSelection(_)
            | ContextAction::RemoveSelection(_)
            | ContextAction::MarkPlayedSelection(_)
            | ContextAction::MarkUnplayedSelection(_)
            // A Home mixed-Service action is always a multi-selection
            // action (spec `home-latest-sections`); it is never built
            // for one row.
            | ContextAction::HomePlaySelection(_)
            | ContextAction::HomeEnqueueSelection(_),
        ) => true,
        // A Feeds or Audiobookshelf action is bulk when it carries more
        // than one entry (standard-media-context-menus design D2).
        Some(
            ContextAction::FeedsPlay(entries)
            | ContextAction::FeedsShuffle(entries)
            | ContextAction::FeedsEnqueue(entries)
            | ContextAction::FeedsMarkPlayed(entries)
            | ContextAction::FeedsMarkUnplayed(entries),
        ) => entries.len() > 1,
        Some(
            ContextAction::AudiobookshelfPlay(targets)
            | ContextAction::AudiobookshelfShuffle(targets)
            | ContextAction::AudiobookshelfEnqueue(targets)
            | ContextAction::AudiobookshelfMarkPlayed(targets)
            | ContextAction::AudiobookshelfMarkUnplayed(targets),
        ) => targets.len() > 1,
        // A Filesystem delete is bulk when it carries more than one target;
        // a rename always names a single item and falls through to false.
        Some(ContextAction::FilesystemDelete(targets)) => targets.len() > 1,
        _ => false,
    }
}

/// One multiselect row: `(name_lower, display_name, is_hidden)`.
pub type MultiSelectItem = (String, String, bool);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MultiSelectKind {
    HiddenLibraries,
    MyLanguages,
    FeedViewLibraries,
}

#[derive(Clone, Debug)]
pub struct MultiSelectPopup {
    pub kind: MultiSelectKind,
    pub items: Vec<MultiSelectItem>,
    pub cursor: usize,
}

#[derive(Clone, Debug)]
pub enum LibraryRouteStage {
    /// (`library_name_lower`, `display_name`, `current_device_or_none`)
    PickLibrary {
        items: Vec<(String, String, Option<String>)>,
    },
    /// index 0 is always the synthetic "Local (no route)" entry.
    /// Each entry pairs a device's display name (UX only -- #256 never
    /// persists it) with its live-resolved endpoint (what actually gets
    /// written to config on commit). `None` means the device is visible
    /// in the live session list but `session_direct_endpoint` couldn't
    /// resolve it to a connectable address (e.g. no advertised
    /// direct-connect port, or an unparseable host) -- shown greyed out
    /// with a reason rather than silently omitted, and not committable.
    PickDevice {
        library_lower: String,
        devices: Vec<(String, Option<String>)>,
    },
}

#[derive(Debug)]
pub struct LibraryRoutePopup {
    pub stage: LibraryRouteStage,
    pub cursor: usize,
}

#[derive(Debug)]
pub struct ContextMenu {
    pub anchor: ContextMenuAnchor,
    pub entries: Vec<ContextMenuEntry>,
    pub cursor: usize,
    /// The containing panel a menu is clamped inside, when the opener knows
    /// it: the queue visual slot's chrome menu clamps to the queue column
    /// instead of the destination-derived panel. `None` keeps the shell's
    /// destination-derived panel for every row menu.
    pub bounds: Option<Rect>,
}

impl ContextMenu {
    #[must_use]
    pub fn first_selectable(entries: &[ContextMenuEntry]) -> usize {
        entries
            .iter()
            .position(|entry| entry.action.is_some())
            .unwrap_or(0)
    }

    /// Rendered menu size: widest entry label + 4 (2 leading + 2 trailing
    /// spaces, matching `render_context_menu`'s `" {} "` item format), and
    /// `entries.len() + 2` rows (one blank top/bottom border row each).
    #[must_use]
    pub fn rendered_size(entries: &[ContextMenuEntry]) -> (u16, u16) {
        let width = u16::try_from(
            entries
                .iter()
                .map(|entry| UnicodeWidthStr::width(entry.label))
                .max()
                .unwrap_or(4)
                + 4,
        )
        .unwrap_or(u16::MAX);
        let height = u16::try_from(entries.len())
            .unwrap_or(u16::MAX)
            .saturating_add(2);
        (width.max(4), height.max(1))
    }

    /// Pure, saturating placement of a menu of the given rendered `size`
    /// against a containing `panel` rect, from either a selected-item
    /// `anchor` rect or a pointer `(x, y)`.
    ///
    /// For a selected item:
    /// 1. right-align the menu to the selected rect's right edge;
    /// 2. open from the selected rect's top when the full menu fits below;
    /// 3. otherwise align the menu bottom to the selected rect's bottom;
    /// 4. clamp the result inside the panel.
    ///
    /// For a pointer: place the menu at the click point, then clamp inside
    /// the panel. Exact anchor alignment wins when compatible with
    /// visibility; panel bounds win otherwise. When the menu exceeds a panel
    /// dimension, that panel edge wins and the terminal renderer may clip.
    #[must_use]
    pub fn place(
        panel: Rect,
        size: (u16, u16),
        anchor: Option<&Rect>,
        pointer: Option<(u16, u16)>,
    ) -> (u16, u16) {
        let (width, height) = size;

        // Desired top-left corner. A selected item right-aligns the menu
        // (its right edge coincides with the item's right edge) and opens
        // downward when it fits, else upward. A pointer places the menu with
        // its top-left at the click point.
        let (want_x, want_y) = if let Some(anchor) = anchor {
            let x = anchor.right().saturating_sub(width);
            let fits_below = anchor.bottom() + height <= panel.bottom();
            let y = if fits_below {
                anchor.y
            } else {
                anchor.bottom().saturating_sub(height)
            };
            (x, y)
        } else if let Some((px, py)) = pointer {
            (px, py)
        } else {
            (panel.x, panel.y)
        };

        // Clamp inside the panel. Exact anchor alignment wins when it stays
        // visible; panel bounds win otherwise.
        let x = want_x.max(panel.x).min(panel.right().saturating_sub(width));
        let y = want_y
            .max(panel.y)
            .min(panel.bottom().saturating_sub(height));
        (x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::FindInLibraryRequest;
    use mbv_emby_model::test_support::make_item;
    use mbv_queue::{
        AudiobookshelfBookQueueItem, AudiobookshelfEpisodeCatalog, AudiobookshelfItem,
        AudiobookshelfQueueItem, EpisodeResume, FeedEntry, QueueItem, SubsonicQueueItem,
        TwitchItem,
    };
    use rstest::rstest;

    fn emby() -> QueueItem {
        let mut item = make_item("Movie 1", "Movie");
        item.id = "item-1".into();
        QueueItem::Emby(Box::new(item))
    }

    fn subsonic(group_id: &str) -> QueueItem {
        QueueItem::Subsonic(Box::new(SubsonicQueueItem {
            library_id: "music".into(),
            group_id: group_id.into(),
            album_id: "album-1".into(),
            track_id: "track-1".into(),
            title: "Track".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_secs: 200,
            cover_id: None,
            suffix: None,
        }))
    }

    fn audiobookshelf_book() -> QueueItem {
        QueueItem::Audiobookshelf(AudiobookshelfItem::Book(AudiobookshelfBookQueueItem {
            library_item_id: "book-1".into(),
            title: "Book".into(),
            author: None,
            duration_ticks: None,
            position_ticks: 0,
            played: false,
            is_finished: false,
            cover_path: None,
        }))
    }

    fn audiobookshelf_episode() -> QueueItem {
        let catalog = AudiobookshelfEpisodeCatalog {
            library_item_id: "show-1".into(),
            episode_id: "episode-1".into(),
            title: "Episode".into(),
            show_title: None,
            author: None,
            description: None,
            duration_ticks: None,
            pub_date_secs: None,
            cover_path: None,
        };
        QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(
            AudiobookshelfQueueItem::from_catalog(catalog, EpisodeResume::NOT_STARTED),
        ))
    }

    fn feed(feed_id: Option<&str>) -> QueueItem {
        QueueItem::Feed(FeedEntry {
            guid: "guid-1".into(),
            title: "Entry".into(),
            enclosure_url: None,
            link: None,
            mime_type: None,
            duration_ticks: None,
            pub_date_secs: None,
            feed_kind: None,
            feed_id: feed_id.map(str::to_owned),
            position_ticks: 0,
            played: false,
            image_url: None,
        })
    }

    fn filesystem() -> QueueItem {
        QueueItem::Filesystem(Box::new(mbv_queue::FilesystemQueueItem {
            origin: "machine-1".into(),
            library: "/library/music".into(),
            path: "De La Soul/First Album/1-01 One.flac".into(),
            title: "One".into(),
            artist: "De La Soul".into(),
            album: "First Album".into(),
            duration_secs: Some(120),
            extension: "flac".into(),
            share: None,
        }))
    }

    fn twitch() -> QueueItem {
        QueueItem::Twitch(TwitchItem {
            url: "https://twitch.tv/streamer".into(),
            title: "Stream".into(),
        })
    }

    #[rstest]
    #[case(
        emby(),
        Some(FindInLibraryRequest::Emby {
            item_id: "item-1".into(),
            item_type: "Movie".into(),
        })
    )]
    #[case(
        subsonic("group-1"),
        Some(FindInLibraryRequest::Subsonic {
            library_id: "music".into(),
            group_id: Some("group-1".into()),
            artist_name: None,
            album_id: Some("album-1".into()),
            track_id: Some("track-1".into()),
        })
    )]
    #[case(
        subsonic(""),
        Some(FindInLibraryRequest::Subsonic {
            library_id: "music".into(),
            group_id: None,
            artist_name: None,
            album_id: Some("album-1".into()),
            track_id: Some("track-1".into()),
        })
    )]
    #[case(
        audiobookshelf_book(),
        Some(FindInLibraryRequest::AudiobookshelfBook {
            library_id: None,
            library_item_id: "book-1".into(),
        })
    )]
    #[case(
        audiobookshelf_episode(),
        Some(FindInLibraryRequest::AudiobookshelfPodcast {
            library_id: None,
            library_item_id: "show-1".into(),
            episode_id: Some("episode-1".into()),
        })
    )]
    #[case(
        feed(Some("https://example.test/feed.xml")),
        Some(FindInLibraryRequest::Feed {
            feed_url: "https://example.test/feed.xml".into(),
            guid: "guid-1".into(),
        })
    )]
    #[case(feed(None), None)]
    #[case(
        filesystem(),
        Some(FindInLibraryRequest::Filesystem {
            origin: "machine-1".into(),
            library: "/library/music".into(),
            path: "De La Soul/First Album/1-01 One.flac".into(),
        })
    )]
    #[case(twitch(), None)]
    fn from_queue_item_maps_every_item_kind(
        #[case] item: QueueItem,
        #[case] expected: Option<FindInLibraryRequest>,
    ) {
        assert_eq!(FindInLibraryRequest::from_queue_item(&item), expected);
    }
}
