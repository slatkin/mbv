//! Unified "Find in Library" domain target resolution.
//!
//! Resolves a [`FindInLibraryRequest`] — from the Queue menu, Global Search
//! activation, or Home Hero title link — into a Service-level
//! [`LibraryFindTarget`] with zero GUI layout or row-key knowledge.

use crate::app::state::events::LibraryFindTarget;
use crate::app::{App, BrowseEvent, LibEvent};
use mbv_emby::EmbyClient;
use mbv_emby_model::EmbyItem;
use mbv_queue::ServiceKind;
use mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseKind;
use mbv_ui_model::context_menu::FindInLibraryRequest;

/// Library catalog metadata needed to classify an Emby item's destination
/// without reading GUI state.
#[derive(Debug, Clone)]
pub(in crate::app) struct EmbyLibraryMeta {
    pub(in crate::app) idx: usize,
    pub(in crate::app) id: String,
    pub(in crate::app) collection_type: String,
    pub(in crate::app) is_feed_home_video: bool,
    pub(in crate::app) implicit_music_group: bool,
}

impl App {
    /// Resolve a "Find in Library" request into a [`LibraryFindTarget`].
    ///
    /// Emby items resolve asynchronously (fetching the item record and its
    /// ancestor chain); Subsonic, Audiobookshelf, and Feeds items resolve
    /// synchronously against the loaded Service catalogs. Any resolution
    /// failure surfaces the library error and leaves the current view
    /// unchanged.
    pub fn find_in_library(&mut self, request: FindInLibraryRequest) {
        match request {
            FindInLibraryRequest::Emby { item_id, item_type } => {
                self.spawn_resolve_emby_find(item_id, item_type);
            }
            FindInLibraryRequest::Subsonic {
                library_id,
                group_id,
                artist_name,
                album_id,
                track_id,
            } => {
                self.resolve_subsonic_find(&library_id, group_id, artist_name, album_id, track_id);
            }
            FindInLibraryRequest::AudiobookshelfBook {
                library_id,
                library_item_id,
            } => {
                self.resolve_audiobookshelf_book_find(library_id.as_deref(), library_item_id);
            }
            FindInLibraryRequest::AudiobookshelfPodcast {
                library_id,
                library_item_id,
                episode_id,
            } => {
                self.resolve_audiobookshelf_podcast_find(
                    library_id.as_deref(),
                    library_item_id,
                    episode_id,
                );
            }
            FindInLibraryRequest::FeedSubscription { feed_url } => {
                self.resolve_feed_find_subscription(feed_url);
            }
            FindInLibraryRequest::Feed { feed_url, guid } => {
                self.resolve_feed_find(feed_url, guid);
            }
        }
    }

    fn spawn_resolve_emby_find(&self, item_id: String, item_type: String) {
        let Some(client) = self.emby_snapshot() else {
            let _ = self
                .channels
                .lib_tx
                .send(LibEvent::Error("Emby is unavailable".into()));
            return;
        };
        let tx = self.channels.lib_tx.clone();
        let libs: Vec<EmbyLibraryMeta> = self
            .libs
            .iter()
            .enumerate()
            .map(|(idx, lib)| EmbyLibraryMeta {
                idx,
                id: lib.library.id.clone(),
                collection_type: lib.library.collection_type.clone(),
                is_feed_home_video: self.is_feed_home_video_library(idx),
                implicit_music_group: self.implicit_music_group(idx).is_some(),
            })
            .collect();
        std::thread::spawn(move || {
            let event = match resolve_emby_find_worker(&client, &item_id, &item_type, &libs) {
                Ok(target) => LibEvent::Browse(BrowseEvent::FindResolved(target)),
                Err(error) => LibEvent::Error(error.to_string()),
            };
            let _ = tx.send(event);
        });
    }

    /// Resolve a Subsonic artist, album, or track find: `library_id` names the
    /// music folder that holds it, and the request's own ids carry the rest of
    /// the path. A folder the server no longer lists is the library-error path.
    fn resolve_subsonic_find(
        &mut self,
        library_id: &str,
        group_id: Option<String>,
        artist_name: Option<String>,
        album_id: Option<String>,
        track_id: Option<String>,
    ) {
        let Some(folder_index) = self
            .subsonic_music_folder_ids()
            .iter()
            .position(|listed| listed == library_id)
        else {
            let _ = self.channels.lib_tx.send(LibEvent::Error(
                "The folder that holds this item is no longer listed".into(),
            ));
            return;
        };
        self.pending_library_find = Some(LibraryFindTarget::Music {
            service: ServiceKind::Subsonic,
            lib_idx: folder_index,
            group_id: group_id.filter(|group| !group.is_empty()),
            artist_id: None,
            artist_name: artist_name.filter(|name| !name.is_empty()),
            album_id,
            track_id,
        });
    }

    /// Resolve an Audiobookshelf book find. A named `library_id` (a Global
    /// Search hit) is authoritative, so a library that is gone is the
    /// library-error path rather than a landing in a different one; a request
    /// without one (a Queue item) matches the loaded catalog, then any Books
    /// library.
    fn resolve_audiobookshelf_book_find(
        &mut self,
        library_id: Option<&str>,
        library_item_id: String,
    ) {
        let lib_idx = self.pick_audiobookshelf_find_library(
            library_id,
            AudiobookshelfBrowseKind::Book,
            |idx| {
                self.audiobookshelf_book_browse_state(idx)
                    .is_some_and(|state| {
                        state
                            .books
                            .iter()
                            .any(|book| book.library_item_id == library_item_id)
                    })
            },
            "The Audiobooks library that holds this book is no longer listed",
            "No Audiobooks library is available",
        );
        let lib_idx = match lib_idx {
            Ok(lib_idx) => lib_idx,
            Err(error) => {
                let _ = self.channels.lib_tx.send(LibEvent::Error(error.into()));
                return;
            }
        };
        self.pending_library_find = Some(LibraryFindTarget::AudiobookshelfBook {
            lib_idx,
            library_item_id,
        });
    }

    /// Resolve an Audiobookshelf podcast show or episode find, matching
    /// `library_id` against the Podcasts libraries the way the book path does.
    /// `episode_id` travels as it arrived: absent for a show-level hit.
    fn resolve_audiobookshelf_podcast_find(
        &mut self,
        library_id: Option<&str>,
        show_id: String,
        episode_id: Option<String>,
    ) {
        let lib_idx = self.pick_audiobookshelf_find_library(
            library_id,
            AudiobookshelfBrowseKind::Podcast,
            |idx| {
                self.audiobookshelf_browse_state(idx).is_some_and(|state| {
                    state
                        .shows
                        .iter()
                        .any(|show| show.library_item_id == show_id)
                })
            },
            "The Podcasts library that holds this show is no longer listed",
            "No Podcasts library is available",
        );
        let lib_idx = match lib_idx {
            Ok(lib_idx) => lib_idx,
            Err(error) => {
                let _ = self.channels.lib_tx.send(LibEvent::Error(error.into()));
                return;
            }
        };
        self.pending_library_find = Some(LibraryFindTarget::AudiobookshelfPodcast {
            lib_idx,
            show_id,
            episode_id,
        });
    }

    /// The library an Audiobookshelf find lands in, in three steps: the named
    /// `library_id` when it still names a library of `kind`, then the library
    /// of that kind whose loaded catalog `holds_item` claims, then any library
    /// of that kind. A miss answers `named_error` when the request named a
    /// library and `unnamed_error` when it did not.
    fn pick_audiobookshelf_find_library(
        &self,
        library_id: Option<&str>,
        kind: AudiobookshelfBrowseKind,
        holds_item: impl Fn(usize) -> bool,
        named_error: &'static str,
        unnamed_error: &'static str,
    ) -> Result<usize, &'static str> {
        let picked = match library_id {
            Some(library_id) => (0..self.audiobookshelf_libraries.len()).find(|&idx| {
                self.audiobookshelf_libraries[idx].id == library_id
                    && self.audiobookshelf_kind_at(idx) == Some(kind)
            }),
            None => (0..self.audiobookshelf_libraries.len())
                .find(|&idx| self.audiobookshelf_kind_at(idx) == Some(kind) && holds_item(idx))
                .or_else(|| {
                    (0..self.audiobookshelf_libraries.len())
                        .find(|&idx| self.audiobookshelf_kind_at(idx) == Some(kind))
                }),
        };
        match (picked, library_id.is_some()) {
            (Some(lib_idx), _) => Ok(lib_idx),
            (None, true) => Err(named_error),
            (None, false) => Err(unnamed_error),
        }
    }

    /// Resolve a Feed subscription find: the subscription itself, with no
    /// entry to focus.
    fn resolve_feed_find_subscription(&mut self, feed_url: String) {
        if !self.feed_is_configured(&feed_url) {
            let _ = self.channels.lib_tx.send(LibEvent::Error(
                "The feed subscription for this entry is no longer configured".into(),
            ));
            return;
        }
        self.pending_library_find = Some(LibraryFindTarget::FeedSubscription { feed_url });
    }

    fn resolve_feed_find(&mut self, feed_url: String, guid: String) {
        if !self.feed_is_configured(&feed_url) {
            let _ = self.channels.lib_tx.send(LibEvent::Error(
                "The feed subscription for this entry is no longer configured".into(),
            ));
            return;
        }
        self.pending_library_find = Some(LibraryFindTarget::FeedEntry { feed_url, guid });
    }

    /// Whether `feed_url` names a configured Feed subscription.
    fn feed_is_configured(&self, feed_url: &str) -> bool {
        self.feeds_state()
            .subscriptions
            .iter()
            .any(|subscription| subscription.url == feed_url)
    }
}

fn resolve_emby_find_worker(
    client: &EmbyClient,
    item_id: &str,
    requested_type: &str,
    libs: &[EmbyLibraryMeta],
) -> Result<LibraryFindTarget, mbv_emby::EmbyError> {
    let item = client
        .get_items_by_ids(&[item_id.to_owned()])?
        .into_iter()
        .next()
        .ok_or_else(|| mbv_emby::EmbyError::resolve(format!("Item {item_id} no longer exists")))?;
    let ancestors = client.get_ancestors(item_id).ok();
    resolve_emby_find_target(&item, requested_type, ancestors.as_deref(), libs)
}

/// Pure Emby item → [`LibraryFindTarget`] mapping over the fetched item,
/// optional nearest→root ancestor chain, and library metadata.
pub(in crate::app) fn resolve_emby_find_target(
    item: &EmbyItem,
    requested_type: &str,
    ancestors: Option<&[EmbyItem]>,
    libs: &[EmbyLibraryMeta],
) -> Result<LibraryFindTarget, mbv_emby::EmbyError> {
    let effective_type = if item.item_type.is_empty() {
        requested_type
    } else {
        item.item_type.as_str()
    };
    let fallback_ctype = match effective_type {
        "Series" | "Episode" | "Season" => "tvshows",
        "Movie" => "movies",
        "Audio" | "MusicAlbum" | "MusicArtist" => "music",
        // Server item types are open strings; unknown kinds rely on ancestor folder matching.
        // ast-grep-ignore: mbv-dispatch-no-wildcard-arm
        _ => "",
    };
    let lib = find_library(ancestors, libs, fallback_ctype)
        .ok_or_else(|| mbv_emby::EmbyError::resolve("No matching library for this item"))?;

    match effective_type {
        "Series" => Ok(LibraryFindTarget::EmbyTv {
            lib_idx: lib.idx,
            series_id: item.id.clone(),
            season_id: None,
            episode_id: None,
        }),
        "Season" => {
            let series_id = resolve_series_id(item, ancestors)?;
            Ok(LibraryFindTarget::EmbyTv {
                lib_idx: lib.idx,
                series_id,
                season_id: Some(item.id.clone()),
                episode_id: None,
            })
        }
        "Episode" => {
            let series_id = resolve_series_id(item, ancestors)?;
            let season_id = owning_ancestor(ancestors, "Season")
                .map(|season| season.id.clone())
                .or_else(|| {
                    (!item.parent_id.is_empty() && item.parent_id != series_id)
                        .then(|| item.parent_id.clone())
                });
            Ok(LibraryFindTarget::EmbyTv {
                lib_idx: lib.idx,
                series_id,
                season_id,
                episode_id: Some(item.id.clone()),
            })
        }
        "MusicArtist" => Ok(LibraryFindTarget::Music {
            service: ServiceKind::Emby,
            lib_idx: lib.idx,
            group_id: None,
            artist_id: Some(item.id.clone()),
            artist_name: Some(item.display_name()),
            album_id: None,
            track_id: None,
        }),
        "MusicAlbum" => {
            let group_id = (!lib.implicit_music_group)
                .then(|| top_folder_inside_library(ancestors, &lib.id, Some(&item.id)))
                .flatten();
            Ok(LibraryFindTarget::Music {
                service: ServiceKind::Emby,
                lib_idx: lib.idx,
                group_id,
                artist_id: None,
                artist_name: None,
                album_id: Some(item.id.clone()),
                track_id: None,
            })
        }
        "Audio" => {
            let album_id = resolve_album_id(item, ancestors)?;
            let group_id = (!lib.implicit_music_group)
                .then(|| top_folder_inside_library(ancestors, &lib.id, Some(&album_id)))
                .flatten();
            Ok(LibraryFindTarget::Music {
                service: ServiceKind::Emby,
                lib_idx: lib.idx,
                group_id,
                artist_id: None,
                artist_name: None,
                album_id: Some(album_id),
                track_id: Some(item.id.clone()),
            })
        }
        // Movies, homevideos, and other Emby video/folder kinds.
        // ast-grep-ignore: mbv-dispatch-no-wildcard-arm
        _ if lib.is_feed_home_video => {
            let folder_id =
                top_folder_inside_library(ancestors, &lib.id, Some(&item.id)).or_else(|| {
                    (!item.parent_id.is_empty() && item.parent_id != lib.id)
                        .then(|| item.parent_id.clone())
                });
            Ok(LibraryFindTarget::EmbyHomevideo {
                lib_idx: lib.idx,
                folder_id,
                item_id: item.id.clone(),
            })
        }
        // ast-grep-ignore: mbv-dispatch-no-wildcard-arm
        _ => Ok(LibraryFindTarget::EmbyItem {
            lib_idx: lib.idx,
            item_id: item.id.clone(),
        }),
    }
}

fn resolve_series_id(
    item: &EmbyItem,
    ancestors: Option<&[EmbyItem]>,
) -> Result<String, mbv_emby::EmbyError> {
    if !item.series_id.is_empty() {
        return Ok(item.series_id.clone());
    }
    owning_ancestor(ancestors, "Series")
        .map(|series| series.id.clone())
        .ok_or_else(|| mbv_emby::EmbyError::resolve("Could not resolve the item's series"))
}

fn resolve_album_id(
    item: &EmbyItem,
    ancestors: Option<&[EmbyItem]>,
) -> Result<String, mbv_emby::EmbyError> {
    if !item.album_id.is_empty() {
        return Ok(item.album_id.clone());
    }
    owning_ancestor(ancestors, "MusicAlbum")
        .map(|album| album.id.clone())
        .ok_or_else(|| mbv_emby::EmbyError::resolve("Could not resolve the item's album"))
}

fn owning_ancestor<'a>(ancestors: Option<&'a [EmbyItem]>, item_type: &str) -> Option<&'a EmbyItem> {
    ancestors.and_then(|chain| {
        chain
            .iter()
            .find(|ancestor| ancestor.item_type == item_type)
    })
}

fn find_library<'a>(
    ancestors: Option<&[EmbyItem]>,
    libs: &'a [EmbyLibraryMeta],
    fallback_ctype: &str,
) -> Option<&'a EmbyLibraryMeta> {
    let own = ancestors
        .and_then(|chain| {
            chain
                .iter()
                .find(|ancestor| ancestor.item_type == "CollectionFolder")
        })
        .and_then(|folder| libs.iter().find(|lib| lib.id == folder.id));
    own.or_else(|| {
        (!fallback_ctype.is_empty())
            .then(|| {
                libs.iter()
                    .find(|lib| lib.collection_type == fallback_ctype)
            })
            .flatten()
    })
}

/// The top-level folder directly inside `lib_id` from a nearest→root ancestor
/// chain, excluding `exclude_id` (so an album directly under an album-only
/// library root returns `None`).
fn top_folder_inside_library(
    ancestors: Option<&[EmbyItem]>,
    lib_id: &str,
    exclude_id: Option<&str>,
) -> Option<String> {
    let chain = ancestors?;
    let candidate = if let Some(lib_pos) = chain.iter().position(|ancestor| ancestor.id == lib_id) {
        lib_pos.checked_sub(1).and_then(|idx| chain.get(idx))
    } else {
        let inside = &chain[..chain.len().saturating_sub(2)];
        inside.last()
    }?;
    (exclude_id != Some(candidate.id.as_str())).then(|| candidate.id.clone())
}
