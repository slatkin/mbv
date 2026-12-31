use super::{App, LevelFillAction, LevelFillState, LibEvent, PAGE_SIZE};
use crate::app::MusicEvent;
use crate::app::music::fetch::{MAX_LEVEL_ALBUM_LISTINGS, fetch_bounded};
use crate::app::music::music_level_key;
use mbv_core::service_runtime::ServiceState;
use mbv_music_model::MusicLibraryRef;
use mbv_music_model::MusicService;

use super::level_artists::{level_artist_items_from_items, level_artists_from_items};

const MAX_LEVEL_ARTIST_WARMUPS: usize = 6;

impl App {
    /// Startup warm-up (design D5 of
    /// `fix-music-artist-resolution-batching`): once the Emby Service is
    /// Ready, fetch each configured music library's group-level listing (its
    /// root children — the same listing the group view's first level shows)
    /// on the existing worker-thread + `lib_tx` pattern. The arrival handler
    /// queues one level fill per group-level child and drains that queue
    /// through the bounded warm-up scheduler; fills dedupe through the shared
    /// `LevelFillState::action_for` decision (design D4), so a
    /// warm-up racing candidate creation — or a repeated Ready — does no
    /// double work. Best-effort and silent: a failed group-listing fetch
    /// names no levels, so it is a no-op; a failed per-level fill marks that
    /// level `Failed` through the arrival handler, and browsing proceeds via
    /// the existing settle/fallback path. Never gates startup.
    /// Warm-up bound: one `Recursive=true` request per group child (about 15
    /// on the reference library), with at most `MAX_LEVEL_ARTIST_WARMUPS` (6)
    /// in flight; design D1/D5 measured about 3.8 MB peak and 3 seconds.
    /// Re-warm only happens when the Service is replaced (`clear_emby_memory`
    /// clears level state); reconnects dedupe through `LevelFillState`.
    pub(in crate::app) fn spawn_music_group_warmup(&mut self) {
        let mut listed_libraries: Vec<MusicLibraryRef> = Vec::new();
        // An implicit-group library's one group is the library itself, so its
        // level fill queues directly: there is no group listing to fetch.
        for (lib_idx, library) in self.music_group_warmup_libraries() {
            if self.implicit_music_group(lib_idx).is_some() {
                self.enqueue_level_artist_warmup(&library, &library.library_id);
            } else {
                listed_libraries.push(library);
            }
        }
        if listed_libraries.is_empty() {
            return;
        }
        let Some(client) = self.emby_snapshot() else {
            return;
        };
        let tx = self.channels.lib_tx.clone();
        let generation = self.emby_runtime.generation();
        std::thread::spawn(move || {
            for library in listed_libraries {
                // The established root-children call, verbatim from the
                // music library's first browse level (`spawn_browse`'s
                // default arm: no item types, SortName ascending).
                if let Ok((mut items, _total)) = client.get_items_sorted(
                    &library.library_id,
                    None,
                    false,
                    0,
                    PAGE_SIZE,
                    "SortName",
                    "Ascending",
                ) {
                    crate::app::dispatch::library::browse::retain_grouped_music_items(
                        &mut items, true,
                    );
                    let _ = tx.send(LibEvent::Music(MusicEvent::GroupWarmupListed {
                        generation,
                        library,
                        groups: items,
                    }));
                }
                // A failed listing fetch is silent: no level ids are known,
                // so there is nothing to mark `Failed`.
            }
        });
    }

    /// The libraries whose group levels warm up at Service Ready (design
    /// D5): every Emby music library while the configured music levels
    /// are grouped (start with `"group"`, or the implicit-group `["album"]`) —
    /// the same gate the group view itself uses.
    fn music_group_warmup_libraries(&self) -> Vec<(usize, MusicLibraryRef)> {
        (0..self.libs.len())
            .filter(|&lib_idx| self.is_grouped_music_library(lib_idx))
            .filter_map(|lib_idx| {
                self.emby_music_library_ref(lib_idx)
                    .map(|library| (lib_idx, library))
            })
            .collect()
    }

    /// The Subsonic warm-up at Ready (design D7 of `add-subsonic-service`):
    /// every Music folder the runtime lists is one library. In the album-only
    /// shape the folder is the one implicit group, so its level fill queues
    /// directly; in the group shape the folder's `getIndexes` listing names the
    /// groups, and each entry that is a group queues one fill. Fills dedupe
    /// through the shared `LevelFillState::action_for` decision and drain
    /// through the same bounded queue as the Emby warm-up, so at most
    /// `MAX_LEVEL_ARTIST_WARMUPS` of them are in flight.
    ///
    /// Best-effort and silent: a failed group listing names no groups, so it
    /// is a no-op, and browsing proceeds through the settle/fallback path. A
    /// result the replaced setup outlived lands nothing. A runtime with no
    /// folder list yet warms nothing up: the setup commit or the startup that
    /// lists the folders calls this again once they arrive.
    pub(in crate::app) fn spawn_subsonic_music_group_warmup(&mut self) {
        if self.subsonic_runtime.gate.state != ServiceState::Ready {
            return;
        }
        let folders = self.subsonic_runtime.folders.clone();
        if folders.is_empty() {
            return;
        }
        if self.subsonic_shape_album_only() {
            for folder in folders {
                let library = MusicLibraryRef {
                    service: MusicService::Subsonic,
                    library_id: folder.id.clone(),
                };
                self.enqueue_level_artist_warmup(&library, &folder.id);
            }
            return;
        }
        let Some(client) = self.subsonic_runtime.gate.committed.clone() else {
            return;
        };
        let generation = self.subsonic_runtime.generation();
        let tx = self.channels.lib_tx.clone();
        std::thread::spawn(move || {
            let folder_ids: Vec<String> = folders.iter().map(|folder| folder.id.clone()).collect();
            // At most `MAX_LEVEL_ALBUM_LISTINGS` folder listings are in flight,
            // and the answers land in the runtime's own folder order, so the
            // groups queue in it.
            let listings = fetch_bounded(&folder_ids, MAX_LEVEL_ALBUM_LISTINGS, |folder_id| {
                client.root_children(folder_id)
            });
            for (folder, listing) in folders.into_iter().zip(listings) {
                // A failed listing names no groups: nothing queues, so the
                // warm-up stays silent.
                if let Ok(entries) = listing {
                    let _ = tx.send(LibEvent::Music(MusicEvent::SubsonicGroupWarmupListed {
                        generation,
                        library: MusicLibraryRef {
                            service: MusicService::Subsonic,
                            library_id: folder.id.clone(),
                        },
                        entries,
                    }));
                }
            }
        });
    }

    /// Drop one Service's album-artist caches, level fills, and queued or
    /// running level warm-ups. The other Services' entries stay.
    pub(in crate::app) fn clear_level_artist_state(&mut self, service: MusicService) {
        self.album_artist_cache
            .retain(|key, _| key.service != service);
        self.album_artist_levels
            .retain(|key, _| key.service != service);
        self.pending_level_artist_warmups
            .retain(|(library, _)| library.service != service);
        self.level_artist_warmups_in_flight
            .retain(|key| key.service != service);
    }

    /// Enqueues one background album-artist request per music level for the
    /// bounded startup warm-up. Candidate requests call `music_fill_level`
    /// directly and share its level-state dedupe.
    pub(in crate::app) fn enqueue_level_artist_warmup(
        &mut self,
        library: &MusicLibraryRef,
        level: &str,
    ) {
        let level_key = music_level_key(library, level);
        if matches!(
            LevelFillState::action_for(self.album_artist_levels.get(&level_key)),
            LevelFillAction::NoWork
        ) || self.level_artist_warmups_in_flight.contains(&level_key)
            || self
                .pending_level_artist_warmups
                .iter()
                .any(|(queued_library, queued_level)| {
                    music_level_key(queued_library, queued_level) == level_key
                })
        {
            return;
        }
        self.pending_level_artist_warmups
            .push_back((library.clone(), level.to_owned()));
        self.drain_level_artist_warmups();
    }

    /// Starts queued warm-up fills while the bounded fan-out has capacity.
    /// `music_fill_level` remains the sole gate for actual requests, so a
    /// candidate that wins a race with a pending warm-up removes the pending
    /// duplicate and the drain skips already-loading levels.
    pub(in crate::app) fn drain_level_artist_warmups(&mut self) {
        while self.level_artist_warmups_in_flight.len() < MAX_LEVEL_ARTIST_WARMUPS {
            let Some((library, level)) = self.pending_level_artist_warmups.pop_front() else {
                break;
            };
            let level_key = music_level_key(&library, &level);
            if matches!(
                LevelFillState::action_for(self.album_artist_levels.get(&level_key)),
                LevelFillAction::NoWork
            ) {
                continue;
            }
            self.music_fill_level(&library, &level);
            if matches!(
                self.album_artist_levels.get(&level_key),
                Some(LevelFillState::Loading { .. })
            ) {
                self.level_artist_warmups_in_flight.insert(level_key);
            }
        }
    }

    /// The Emby arm of `music_fill_level` (design D2): a single recursive
    /// Audio query over the whole level, bucketed per album and
    /// majority-voted per bucket, arriving as one
    /// `LibEvent::Music(MusicEvent::AlbumArtistLevelFetched)` that bulk-fills the cache.
    /// Deduped on the level-fill state (design D4) through the single
    /// shared decision (`LevelFillState::action_for`). The level's album
    /// items already in hand (the opened level's own listing) drive
    /// orphan-`Path` attribution only (design D3) — bucketing itself is by
    /// track `ParentId` verbatim, so the one fill covers every album in
    /// the level regardless of which page was listed when it was
    /// requested. A level with no opened listing (the startup warm-up) has
    /// none, which marks the fill orphan-risky.
    pub(in crate::app) fn emby_fill_level(&mut self, library: &MusicLibraryRef, level: &str) {
        // Each group child gets one `Recursive=true` request (about 15 on the
        // reference library); the queue permits at most
        // `MAX_LEVEL_ARTIST_WARMUPS` (6) in flight, about 3.8 MB peak and
        // 3 seconds per design D1/D5. Re-warm follows Service replacement
        // (`clear_emby_memory` clears level state); reconnects dedupe through
        // `LevelFillState`.
        let Some(lib_idx) = self.emby_library_index_of(&library.library_id) else {
            tracing::info!(
                name: "music.level_fill.stale_library",
                target: "music",
                library_id = %library.library_id,
                "the library is not a tab, so its level fill does not start"
            );
            return;
        };
        let albums = self.emby_level_albums_in_hand(lib_idx, level);
        // A candidate may start a level while it is still pending in the
        // warm-up queue. Remove that stale queue entry before the shared
        // action gate so a failed candidate request cannot be repeated as a
        // second warm-up request on the same level.
        let level_key = music_level_key(library, level);
        self.pending_level_artist_warmups
            .retain(|(queued_library, queued_level)| {
                music_level_key(queued_library, queued_level) != level_key
            });
        let orphan_upgrade = !albums.is_empty()
            && matches!(
                self.album_artist_levels.get(&level_key),
                Some(LevelFillState::Filled { orphan_risk: true })
            );
        if matches!(
            LevelFillState::action_for(self.album_artist_levels.get(&level_key)),
            LevelFillAction::NoWork
        ) && !orphan_upgrade
        {
            return;
        }
        self.album_artist_levels.insert(
            level_key.clone(),
            LevelFillState::Loading {
                orphan_risk: albums.is_empty(),
            },
        );
        let (server_url, token, agent) = {
            let Some(client) = self.emby_client() else {
                // No client: mark `Failed` so the next candidate creation
                // retries instead of waiting on a fill that can never start.
                self.album_artist_levels
                    .insert(level_key, LevelFillState::Failed);
                return;
            };
            let c = client.lock().unwrap();
            (c.config.server_url.clone(), c.token.clone(), c.http_agent())
        };
        let tx = self.channels.lib_tx.clone();
        let level_id = level.to_owned();
        let generation = self.emby_runtime.generation();
        std::thread::spawn(move || {
            let url = format!(
                "{server_url}/Items?ParentId={level_id}&IncludeItemTypes=Audio&Recursive=true&Fields=AlbumArtist,Artists,ArtistItems,AlbumArtists,ParentId,Path&SortBy=ParentIndexNumber,IndexNumber&SortOrder=Ascending&Limit=100000&api_key={token}"
            );
            // Warm-up requests share the Emby client's agent (design D6): its
            // 5 s connect and 30 s global bounds, and a 64 MiB body cap so a
            // misbehaving reply bounds memory; a truncated or timed-out body
            // fails to parse as an empty result and marks the level `Failed`
            // through the arrival handler.
            let items: Vec<serde_json::Value> = agent
                .get(&url)
                .call()
                .ok()
                .and_then(|r| {
                    r.into_body()
                        .into_with_config()
                        .limit(64 * 1024 * 1024)
                        .read_json::<serde_json::Value>()
                        .ok()
                })
                .and_then(|mut v| match v["Items"].take() {
                    serde_json::Value::Array(items) => Some(items),
                    _ => None,
                })
                .unwrap_or_default();

            let artists = level_artists_from_items(&items, &albums);
            let artist_items = level_artist_items_from_items(&items, &albums);
            let _ = tx.send(LibEvent::Music(MusicEvent::ArtistItemIdsFetched {
                artist_items,
            }));
            let _ = tx.send(LibEvent::Music(MusicEvent::AlbumArtistLevelFetched {
                level: level_key,
                generation,
                artists,
                track_counts: Vec::new(),
                covers: Vec::new(),
            }));
        });
    }

    /// The album items of `level` already in hand: the opened level's own
    /// listing, or nothing when no `lib_idx` level is open on `level`. Only
    /// the Emby fill's orphan-`Path` attribution reads them.
    fn emby_level_albums_in_hand(
        &self,
        lib_idx: usize,
        level: &str,
    ) -> Vec<mbv_emby_model::EmbyItem> {
        self.libs
            .get(lib_idx)
            .and_then(|lib| {
                lib.nav_stack
                    .iter()
                    .find(|browse| browse.parent_id == level)
            })
            .map_or_else(Vec::new, |browse| browse.items.clone())
    }
}
