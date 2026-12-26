//! Play, shuffle, and enqueue for a whole group of a Library list: the items
//! under one tree root or category header.

use crate::app::dispatch::notify::ToastSeverity;
use crate::app::{App, PlayOrigin};
use mbv_emby_model::EmbyItem;
use mbv_ui_model::ui_util::natural_sort_key;
use rand::seq::SliceRandom;

/// What a group's control asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupVerb {
    /// Replace the queue with the group, in order.
    Play,
    /// Replace the queue with the group, shuffled.
    Shuffle,
    /// Append the group at the queue's tail.
    Enqueue,
}

/// One member of a group: a playable item, or a folder that stands for every
/// playable item under it.
#[derive(Debug, Clone)]
pub enum GroupMember {
    Item(Box<EmbyItem>),
    Folder(String),
}

/// Album order for music, season and episode order for shows, and name order
/// for everything that carries no numbers.
fn sort_folder_items(items: &mut Vec<EmbyItem>) {
    items.retain(|item| !item.is_folder);
    items.sort_by_cached_key(|item| {
        (
            natural_sort_key(&item.artist),
            natural_sort_key(&item.album),
            item.parent_index_number,
            item.index_number,
            natural_sort_key(item.sort_key()),
        )
    });
}

impl App {
    /// Run `verb` over the members of one group, in the members' order.
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock is poisoned.
    pub fn run_emby_group(&mut self, lib_idx: usize, members: Vec<GroupMember>, verb: GroupVerb) {
        if lib_idx >= self.libs.len() {
            return;
        }
        let videos_only = self.is_tvshows_library(lib_idx);
        let mut items = Vec::new();
        for member in members {
            match member {
                GroupMember::Item(item) => items.push(*item),
                GroupMember::Folder(folder_id) => {
                    let Some(found) = self.group_folder_items(&folder_id, videos_only) else {
                        return;
                    };
                    items.extend(found);
                }
            }
        }
        if items.is_empty() {
            self.flash("Nothing to play".into(), ToastSeverity::Error);
            return;
        }
        let source = match verb {
            GroupVerb::Enqueue => return self.enqueue_lib_items(lib_idx, items, None),
            GroupVerb::Play => mbv_queue::QueueSource::Unknown,
            GroupVerb::Shuffle => {
                items.shuffle(&mut rand::rng());
                mbv_queue::QueueSource::Shuffle
            }
        };
        self.play_items_routed(items, 0, source, PlayOrigin::Library(lib_idx));
    }

    /// The playable items under `folder_id`, in folder order. `None` after a
    /// failure, which is already reported.
    fn group_folder_items(&mut self, folder_id: &str, videos_only: bool) -> Option<Vec<EmbyItem>> {
        let Some(client) = self.emby_client() else {
            self.flash("Emby is unavailable".into(), ToastSeverity::Warning);
            return None;
        };
        let fetched = {
            let client = client.lock().unwrap();
            if videos_only {
                client.get_all_videos_recursive(folder_id)
            } else {
                client.get_all_playable_recursive(folder_id)
            }
        };
        match fetched {
            Ok(mut items) => {
                sort_folder_items(&mut items);
                Some(items)
            }
            Err(e) => {
                self.flash(format!("Couldn't load items: {e}"), ToastSeverity::Error);
                None
            }
        }
    }

    /// The episodes of the podcast `show_id`, newest first, as
    /// `(library_item_id, episode_id)`. A show whose episodes have not landed
    /// is fetched now and cached.
    ///
    /// # Panics
    ///
    /// Panics when the config lock is poisoned.
    pub fn podcast_show_episodes_now(
        &mut self,
        index: usize,
        show_id: &str,
    ) -> Vec<(String, String)> {
        let cached = self
            .audiobookshelf_browse
            .get(index)
            .is_some_and(|state| state.detail_cache.contains_key(show_id));
        if !cached {
            let config = self.config.lock().unwrap().clone();
            let Some((setup, key)) =
                crate::app::dispatch::session::service_startup::audiobookshelf_setup_and_key(
                    &config,
                )
            else {
                return Vec::new();
            };
            let fetched = mbv_audiobookshelf::AudiobookshelfClient::new(&setup.server_url)
                .and_then(|client| {
                    client.podcast_detail_bounded(
                        &key,
                        show_id,
                        mbv_audiobookshelf::AudiobookshelfClient::REQUEST_HARD_BOUND,
                    )
                });
            match fetched {
                Ok(episodes) => {
                    if let Some(state) = self.audiobookshelf_browse.get_mut(index) {
                        state.detail_cache.insert(show_id.to_owned(), episodes);
                    }
                }
                Err(e) => {
                    self.flash(format!("Couldn't load episodes: {e}"), ToastSeverity::Error);
                    return Vec::new();
                }
            }
        }
        let Some(episodes) = self
            .audiobookshelf_browse
            .get(index)
            .and_then(|state| state.detail_cache.get(show_id))
        else {
            return Vec::new();
        };
        let mut episodes: Vec<_> = episodes.iter().collect();
        episodes.sort_by_key(|episode| std::cmp::Reverse(episode.published_at));
        episodes
            .into_iter()
            .map(|episode| (episode.library_item_id.clone(), episode.episode_id.clone()))
            .collect()
    }
}
