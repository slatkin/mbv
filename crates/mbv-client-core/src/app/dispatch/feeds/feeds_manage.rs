use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use mbv_config::FeedSubscription;
use mbv_queue::FeedKind;
use mbv_ui_model::feeds_manage::{FeedAddDrain, FeedAddResult};
use mbv_ui_model::tab_selection::TabSelection;

fn require_feed_entries<T>(entries: &[T]) -> Result<(), mbv_ui_model::UiModelError> {
    if entries.is_empty() {
        Err(mbv_ui_model::UiModelError::operation(
            "response did not contain any valid RSS or Atom entries",
        ))
    } else {
        Ok(())
    }
}

/// The name an applied add stores: the typed `name` while it holds one, else
/// the fetched feed's `title`, else the resolved URL, because a subscription
/// always shows a name and a document may carry no title.
fn added_feed_name(typed: &str, title: &str, resolved_url: &str) -> String {
    if !typed.is_empty() {
        return typed.to_string();
    }
    let title = title.trim();
    if title.is_empty() {
        return resolved_url.to_string();
    }
    title.to_string()
}

impl App {
    /// Start a background add-feed fetch+parse (§6.2), off the UI thread;
    /// only a successful result -- matched against the pending id by the
    /// drain -- appends to `config.feeds` and persists. Failure surfaces via
    /// the drain. Returns the pending id when the fetch started, `None` for
    /// an in-flight add (one at a time), an empty URL, a URL already
    /// subscribed, or no open feed state.
    ///
    /// An empty `name` is not a refusal: the fetch reads the feed's own title,
    /// and [`added_feed_name`] stores it (design D11 of
    /// `per-source-settings-pages`).
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn begin_feed_add(&mut self, name: &str, url: &str, kind: FeedKind) -> Option<u64> {
        if self
            .feeds_manage
            .as_ref()
            .is_some_and(|p| p.pending_add.is_some())
        {
            return None;
        }
        let name = name.trim().to_string();
        let url = url.trim().to_string();
        if url.is_empty() {
            self.flash("Feed URL is required".into(), ToastSeverity::Error);
            return None;
        }
        // The URL is the subscription list's only stable identity (design
        // D5 of `add-gui-settings-screen`): edit and remove resolve by
        // first URL match, so a second subscription at the same URL could
        // never be addressed. Refuse the duplicate up front through the
        // same failed-add drain a fetch failure takes.
        if self
            .config
            .lock()
            .unwrap()
            .feeds
            .iter()
            .any(|s| s.url == url)
        {
            let id = self.mark_feed_add_pending()?;
            let _ = self.inbox.feed_add_sender().send(FeedAddResult {
                id,
                name,
                title: String::new(),
                url,
                kind,
                result: Err(mbv_ui_model::UiModelError::operation(
                    "a subscription with this URL already exists",
                )),
            });
            return Some(id);
        }
        let id = self.mark_feed_add_pending()?;
        let tx = self.inbox.feed_add_sender();
        std::thread::spawn(move || {
            let (resolved_url, title, result) = match mbv_feed::normalize_feed_url(&url)
                .map_err(mbv_ui_model::UiModelError::operation_source)
            {
                Ok(resolved_url) => {
                    match mbv_feed::fetch_and_parse_feed(&resolved_url, kind, &resolved_url)
                        .map_err(mbv_ui_model::UiModelError::operation_source)
                    {
                        Ok(feed) => (
                            resolved_url,
                            feed.title,
                            require_feed_entries(&feed.entries),
                        ),
                        Err(error) => (resolved_url, String::new(), Err(error)),
                    }
                }
                Err(error) => (url, String::new(), Err(error)),
            };
            let _ = tx.send(FeedAddResult {
                id,
                name,
                title,
                url: resolved_url,
                kind,
                result,
            });
        });
        self.flash("Fetching feed…".into(), ToastSeverity::Neutral);
        Some(id)
    }

    /// Mark a new add submission pending on the open popup, taking the next id
    /// from the App's counter. `None` when no popup is open.
    fn mark_feed_add_pending(&mut self) -> Option<u64> {
        let popup = self.feeds_manage.as_mut()?;
        let id = self.feed_add_next_id;
        self.feed_add_next_id += 1;
        popup.pending_add = Some(id);
        Some(id)
    }

    /// Edit changes only name and kind (§6.3) -- applied synchronously,
    /// unlike add, since the URL (and therefore feed validity) never
    /// changes here. The subscription is addressed by its URL, the config
    /// list's only stable identity. Returns whether the edit applied.
    ///
    /// An empty name is refused here as the backstop an edit has: the GUI
    /// form refuses it first, at the field, so this flash stays unseen from
    /// there (design D11 of `per-source-settings-pages`).
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn edit_feed(&mut self, url: &str, name: &str, kind: FeedKind) -> bool {
        let name = name.trim().to_string();
        if name.is_empty() {
            self.flash("Feed name can't be empty".into(), ToastSeverity::Error);
            return false;
        }
        let feeds: Vec<FeedSubscription> = {
            let c = self.config.lock().unwrap();
            let mut found = false;
            let feeds = c
                .feeds
                .iter()
                .map(|s| {
                    if s.url == url {
                        found = true;
                        FeedSubscription {
                            name: name.clone(),
                            url: s.url.clone(),
                            kind,
                        }
                    } else {
                        s.clone()
                    }
                })
                .collect();
            if !found {
                return false;
            }
            feeds
        };
        self.persist_feeds(feeds);
        self.flash(format!("Updated '{name}'"), ToastSeverity::Success);
        true
    }

    /// Raise the remove confirmation for the subscription at `url` (§6.3),
    /// addressed by the config list's only stable identity.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn request_feed_removal(&mut self, url: &str) {
        let (index, name) = {
            let c = self.config.lock().unwrap();
            match c.feeds.iter().enumerate().find(|(_, s)| s.url == url) {
                Some((index, sub)) => (index, sub.name.clone()),
                None => return,
            }
        };
        self.ask_confirm(crate::app::ConfirmModal::two_button(
            format!(
                "Remove subscription '{}'?",
                mbv_ui_model::ui_util::trunc_str(&name, 40)
            ),
            "Confirm",
            "Cancel",
            crate::app::ConfirmAction::RemoveFeedSubscription(index),
        ));
    }

    /// Drain every ready add-feed fetch result (§6.2). A result whose id no
    /// longer matches the current pending id -- the add was cancelled (Esc) or
    /// superseded by a later submission -- is discarded without touching
    /// config. A result that lands while no popup is open is dropped as
    /// `Idle`, as a closed popup's own channel used to drop it. Both Clients'
    /// tick hosts call it: the TUI's half then updates its component's stage,
    /// and the GUI reads the saved list from the config. It returns the last
    /// outcome that is not `Idle`, so a result that changed state is not hidden
    /// by a later result that did not.
    ///
    /// # Panics
    /// Panics if a `config` lock is poisoned: a previous holder panicked while
    /// holding it.
    pub fn drain_feed_add_results(&mut self) -> FeedAddDrain {
        let mut drained = FeedAddDrain::Idle;
        while let Some(result) = self.inbox.next_feed_add() {
            let outcome = self.apply_feed_add_result(result);
            if !matches!(outcome, FeedAddDrain::Idle) {
                drained = outcome;
            }
        }
        drained
    }

    /// Applies one add-feed fetch result; see [`App::drain_feed_add_results`].
    fn apply_feed_add_result(&mut self, result: FeedAddResult) -> FeedAddDrain {
        if self.feeds_manage.is_none() {
            return FeedAddDrain::Idle;
        }
        let current_pending = self.feeds_manage.as_ref().and_then(|p| p.pending_add);
        if current_pending != Some(result.id) {
            return FeedAddDrain::Discarded;
        }
        if let Some(popup) = &mut self.feeds_manage {
            popup.pending_add = None;
        }
        match result.result {
            Ok(()) => {
                let name = added_feed_name(&result.name, &result.title, &result.url);
                let feeds = {
                    let c = self.config.lock().unwrap();
                    let mut feeds = c.feeds.clone();
                    feeds.push(FeedSubscription {
                        name: name.clone(),
                        url: result.url,
                        kind: result.kind,
                    });
                    feeds
                };
                self.persist_feeds(feeds.clone());
                self.flash(format!("Added '{name}'"), ToastSeverity::Success);
                FeedAddDrain::Applied(feeds)
            }
            Err(e) => {
                self.flash(format!("Couldn't add feed: {e}"), ToastSeverity::Error);
                FeedAddDrain::Failed
            }
        }
    }

    /// Effect for `ConfirmAction::RemoveFeedSubscription`'s accept answer
    /// (§6.3): rewrites `config.feeds` without the removed entry.
    ///
    /// # Panics
    ///
    /// Panics while changing the configuration when its lock is poisoned.
    pub(in crate::app) fn remove_feed_confirmed(&mut self, index: usize) {
        let feeds: Vec<FeedSubscription> = {
            let c = self.config.lock().unwrap();
            if index >= c.feeds.len() {
                return;
            }
            c.feeds
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != index)
                .map(|(_, s)| s.clone())
                .collect()
        };
        self.persist_feeds(feeds);
    }

    /// Writes `feeds` into App's general config and persists it via the
    /// existing read-modify-write toml merge (§6.3), then runs the §6.4
    /// post-mutation resync.
    ///
    /// # Panics
    ///
    /// Panics while changing the configuration when its lock is poisoned.
    pub(in crate::app) fn persist_feeds(&mut self, feeds: Vec<FeedSubscription>) {
        let cfg = {
            let mut c = self.config.lock().unwrap();
            c.feeds = feeds;
            c.clone()
        };
        if let Err(e) =
            crate::app::config::save_config_section(&cfg, mbv_config::ConfigSection::Feeds)
        {
            tracing::warn!(name: "config.save.failed", target: "config", error = %e, "config save failed");
            self.flash(
                format!("Feed change saved but config save failed ({e})"),
                ToastSeverity::Error,
            );
        }
        self.after_feeds_mutation();
    }

    /// After every subscription mutation (§6.4): resync shell-owned Feed
    /// data, clear fetched entries (no auto-fetch), and fall back to Home if
    /// the last subscription was removed while Feeds is selected. The Feeds
    /// content owner resets its local selection when the subscription
    /// identity changes during the next shell sync.
    pub(in crate::app) fn after_feeds_mutation(&mut self) {
        self.sync_feed_subscriptions();
        let n = self.feed_tab.subscriptions.len();
        self.feed_tab.entries = vec![Vec::new(); n];
        self.feed_tab.all_entries.clear();
        if n == 0 && self.tab.is_feeds() {
            self.tab = TabSelection::Home;
        }
    }
}
