use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use mbv_config::Service;
use mbv_feed::FeedEntryState;
use mbv_feed::fetch_and_parse_entries;
use mbv_queue::{FeedEntry, QueueItem};
use mbv_ui_model::feed_tab::FeedTabRefreshResult;
use std::collections::HashMap;

impl App {
    /// Whether feed subscriptions are configured and the Feeds tab should
    /// be visible.
    pub fn has_feeds_subscriptions(&self) -> bool {
        !self.feed_tab.subscriptions.is_empty()
    }

    /// The 1-based tab position of the Feeds tab, or `None` when no
    /// subscriptions exist. The Subsonic Music folders sit between the
    /// Audiobookshelf libraries and Feeds (change `add-subsonic-service`,
    /// design D13), and the OPDS Books tab sits between those folders and
    /// Feeds (change `add-opds-ebook-reader`, design D4).
    pub fn feeds_tab_pos(&self) -> Option<usize> {
        let libraries = self.libs.len()
            + self.audiobookshelf_libraries.len()
            + self.subsonic_runtime.folders.len();
        self.tab_tail().feeds_position(libraries)
    }

    /// Copy configured subscriptions from the client config into the
    /// feed tab state. Called once at startup and when the config is
    /// reloaded.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn sync_feed_subscriptions(&mut self) {
        let subs = self.config.lock().unwrap().feeds.clone();
        self.feed_tab.subscriptions = subs;
        // Ensure per-subscription entries vec is the right length.
        let n = self.feed_tab.subscriptions.len();
        self.feed_tab.entries.resize_with(n, Vec::new);
    }

    fn replace_feed_entries(&mut self, index: usize, entries: Vec<FeedEntry>) {
        if let Some(slot) = self.feed_tab.entries.get_mut(index) {
            *slot = entries;
        }
    }

    /// Drain completed background fetch results from the channel.
    pub(crate) fn drain_feed_tab_results(&mut self) -> bool {
        let mut had_events = false;
        // Take the receiver once; we'll put it back after draining.
        let Some(rx) = self.feed_tab.refresh_rx.take() else {
            return false;
        };
        // Drain all available results.
        while let Ok(result) = rx.try_recv() {
            had_events = true;
            let feed_id = result.feed_id;
            let idx = result.subscription_index;
            let is_current_subscription = self
                .feed_tab
                .subscriptions
                .get(idx)
                .is_some_and(|subscription| subscription.url == feed_id);
            if is_current_subscription {
                match result.entries {
                    Ok(mut entries) => {
                        self.hydrate_feed_entries_for_subscription(&feed_id, &mut entries);
                        self.replace_feed_entries(idx, entries);
                    }
                    Err(e) => {
                        self.flash(
                            format!("Feed '{}' refresh failed: {e}", {
                                self.feed_tab
                                    .subscriptions
                                    .get(idx)
                                    .map_or("?", |s| s.name.as_str())
                            }),
                            ToastSeverity::Error,
                        );
                    }
                }
            }
            // Decrement outstanding count; loading stays true until every
            // spawned request has produced a result.
            self.feed_tab.pending_results = self.feed_tab.pending_results.saturating_sub(1);
        }
        // Re-insert the receiver so future results can arrive.
        self.feed_tab.refresh_rx = Some(rx);

        self.feed_tab.loading = self.feed_tab.pending_results > 0;

        if had_events {
            self.feed_tab.rebuild_all_entries();
        }
        had_events
    }

    /// Start a manual refresh of all configured feed subscriptions.
    /// Does nothing while the Feeds Service is disabled (spec
    /// `service-enablement`: a disabled Service SHALL NOT load its content) or
    /// if already loading.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn refresh_feeds(&mut self) {
        if !self.service_enabled(Service::Feeds) {
            self.flash("Feeds is disabled".into(), ToastSeverity::Neutral);
            return;
        }
        if self.feed_tab.loading {
            self.flash(
                "Feeds refresh already in progress".into(),
                ToastSeverity::Neutral,
            );
            return;
        }
        if self.feed_tab.subscriptions.is_empty() {
            self.flash(
                "No feed subscriptions configured".into(),
                ToastSeverity::Neutral,
            );
            return;
        }
        self.start_feed_fetch();
        self.flash("Refreshing feeds...".into(), ToastSeverity::Neutral);
    }

    /// Spawn one background fetch per configured feed subscription, marking the
    /// Feeds tab loading until every result drains. Shared by the manual
    /// `refresh_feeds` (which adds a user-facing flash) and the async startup
    /// auto-fetch (which stays silent). Does nothing while the Feeds Service is
    /// disabled, if already loading, or if no subscriptions are configured.
    /// The enabled check sits here, not only at the manual site, because a feed
    /// fetch needs nothing but the subscription list: unlike Emby and
    /// Audiobookshelf it survives the Service being disabled, so every caller
    /// must be gated.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub(in crate::app) fn start_feed_fetch(&mut self) {
        if !self.service_enabled(Service::Feeds) {
            return;
        }
        if self.feed_tab.loading || self.feed_tab.subscriptions.is_empty() {
            return;
        }
        self.feed_tab.loading = true;
        self.feed_tab.pending_results = self.feed_tab.subscriptions.len();
        let tx = self.feed_tab.refresh_tx.clone();
        for (idx, sub) in self.feed_tab.subscriptions.iter().enumerate() {
            let url = sub.url.clone();
            let feed_id = url.clone();
            let tx = tx.clone();
            let kind = sub.kind;
            std::thread::spawn(move || {
                let result = fetch_and_parse_entries(&url, kind, &feed_id);
                let _ = tx.send(FeedTabRefreshResult {
                    feed_id,
                    subscription_index: idx,
                    entries: result.map_err(mbv_ui_model::UiModelError::operation_source),
                });
            });
        }
    }

    /// Play the exact entry selected by the Feeds Interactive Component.
    pub fn play_feed_entry(&mut self, entry: FeedEntry) {
        if entry.primary_source().is_none() {
            self.flash(
                "Feed entry has no playable source".into(),
                ToastSeverity::Error,
            );
            return;
        }
        // Hydrate stored position/played before appending to the queue.
        let entry = self.hydrate_feed_entry_state(entry);
        self.submit_queue_item(QueueItem::Feed(entry), true, None);
    }

    /// Enqueue the exact entry selected by the Feeds Interactive Component.
    /// `before` is the owner slot the entry enters ahead of, and `None` admits
    /// it at the tail (`gui-native-drag-and-drop` design D12).
    pub fn enqueue_feed_entry(&mut self, entry: FeedEntry, before: Option<u64>) {
        if entry.primary_source().is_none() {
            self.flash(
                "Feed entry has no playable source".into(),
                ToastSeverity::Error,
            );
            return;
        }
        self.submit_queue_item(QueueItem::Feed(entry), false, before);
    }

    /// Play a feed selection in its supplied order. The first entry starts the
    /// playback run once; subsequent entries append instead of replacing the
    /// queue and moving playback to the last selected entry.
    pub fn play_feed_entries(&mut self, entries: Vec<FeedEntry>) {
        let mut playable = Vec::with_capacity(entries.len());
        for entry in entries {
            if entry.primary_source().is_none() {
                self.flash(
                    "Feed entry has no playable source".into(),
                    ToastSeverity::Error,
                );
            } else {
                playable.push(self.hydrate_feed_entry_state(entry));
            }
        }
        if playable.is_empty() {
            return;
        }
        let first = playable.remove(0);
        self.play_feed_entry(first);
        for entry in playable {
            self.submit_queue_item(QueueItem::Feed(entry), false, None);
        }
    }

    /// Enqueue a feed selection in its supplied order, ahead of the owner slot
    /// `before` names (`None` at the tail, `gui-native-drag-and-drop` design
    /// D12).
    pub fn enqueue_feed_entries(&mut self, entries: Vec<FeedEntry>, before: Option<u64>) {
        for entry in entries {
            self.enqueue_feed_entry(entry, before);
        }
    }

    /// The Emby user id that keys local feed-entry state, or an empty sentinel
    /// for a feed-only client with no Emby Service. The store is machine-local,
    /// so the sentinel only has to be stable, not globally unique.
    fn feed_state_user_id(&self) -> String {
        self.config
            .lock()
            .unwrap()
            .emby_setup
            .as_ref()
            .map(|setup| setup.user_id.clone())
            .unwrap_or_default()
    }

    /// Copy stored playback state into one entry before it is played or queued.
    /// A missing feed identity or a missing stored row leaves the entry exactly
    /// as fetched.
    pub(in crate::app) fn hydrate_feed_entry_state(&mut self, mut entry: FeedEntry) -> FeedEntry {
        let Some(feed_id) = entry.feed_id.clone() else {
            return entry;
        };
        let user_id = self.feed_state_user_id();
        if let Some(state) = self.feed_entry_state.get(&user_id, &feed_id, &entry.guid) {
            entry.position_ticks = state.position_ticks;
            entry.played = state.played;
            tracing::info!(name: "feed_state.entry.hydrated", target: "feed_state", guid = %entry.guid, feed_id = %feed_id, position_seconds = state.position_ticks / mbv_emby_model::TICKS_PER_SECOND, played = state.played, "feed entry state hydrated");
        }
        entry
    }

    /// Merge stored state into one subscription's freshly fetched entries with a
    /// single store read rather than one read per entry. Entries with no stored
    /// row stay as fetched (zero position, unplayed).
    pub(in crate::app) fn hydrate_feed_entries_for_subscription(
        &mut self,
        feed_id: &str,
        entries: &mut [FeedEntry],
    ) {
        let user_id = self.feed_state_user_id();
        let rows = self.feed_entry_state.scan(&user_id, feed_id);
        if rows.is_empty() {
            return;
        }
        let lookup: HashMap<&str, FeedEntryState> = rows
            .iter()
            .map(|(guid, state)| (guid.as_str(), *state))
            .collect();
        let mut hydrated = 0usize;
        for entry in entries.iter_mut() {
            if let Some(state) = lookup.get(entry.guid.as_str()) {
                entry.position_ticks = state.position_ticks;
                entry.played = state.played;
                hydrated += 1;
            }
        }
        if hydrated > 0 {
            tracing::info!(name: "feed_state.entries.hydrated", target: "feed_state", entry_count = hydrated, feed_id = %feed_id, "feed entry states hydrated");
        }
    }

    /// Store one entry's playback state and rewrite the state file. A failed
    /// write is logged and discarded: it never stops playback, and the
    /// previously written state stays intact.
    pub(in crate::app) fn write_feed_entry_state(
        &mut self,
        feed_id: &str,
        entry_guid: &str,
        position_ticks: i64,
        played: bool,
    ) {
        let user_id = self.feed_state_user_id();
        self.feed_entry_state.put(
            &user_id,
            feed_id,
            entry_guid,
            FeedEntryState {
                position_ticks,
                played,
            },
        );
        match self.feed_entry_state.save() {
            Ok(()) => {
                tracing::info!(name: "feed_state.entry.saved", target: "feed_state", guid = %entry_guid, feed_id = %feed_id, position_seconds = position_ticks / mbv_emby_model::TICKS_PER_SECOND, played, "feed entry state saved");
            }
            Err(error) => {
                tracing::warn!(name: "feed_state.entry.save_failed", target: "feed_state", guid = %entry_guid, feed_id = %feed_id, error = %error, "feed entry state save failed");
            }
        }
    }

    /// Resolve an addressable Feed queue slot, derive its lifecycle state,
    /// update queue progress, and write the resulting `FeedEntryState` without
    /// invoking Emby progress reporting. `completed` is true for known-runtime
    /// EOF or stop at/above 95% -- played entries store position zero.
    /// Unknown-runtime EOF keeps `played` false.
    pub(in crate::app) fn persist_feed_slot_lifecycle(
        &mut self,
        slot_id: mbv_queue::QueueSlotId,
        position_ticks: i64,
        completed: bool,
    ) {
        // Extract identity from the slot before any mutable borrow.
        let (feed_id, entry_guid, runtime) = {
            let queue = self.playback_queue();
            let Some(slot) = queue.slot(slot_id) else {
                return;
            };
            let QueueItem::Feed(ref entry) = slot.item else {
                return;
            };
            let Some(ref feed_id) = entry.feed_id else {
                return;
            };
            (
                feed_id.clone(),
                entry.guid.clone(),
                slot.item.runtime_ticks(),
            )
        };
        let (store_position, store_played) = if completed && runtime > 0 {
            (0, true)
        } else {
            (position_ticks, false)
        };
        self.write_feed_entry_state(&feed_id, &entry_guid, store_position, store_played);
    }
}
