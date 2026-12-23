use mbv_config::FeedSubscription;
use mbv_queue::FeedEntry;
use std::sync::mpsc;

/// Watched-state filter for the Feeds tab. Cycles
/// `All -> Watched -> Unwatched -> All` on unmodified `w`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WatchedFilter {
    #[default]
    All,
    Watched,
    Unwatched,
}

impl WatchedFilter {
    /// Number of variants; also the width of the Selector row's watched-filter
    /// pill block, so feed-group pills start at this offset.
    pub const COUNT: usize = 3;

    /// Next filter in the cycle.
    #[must_use]
    pub fn cycle(self) -> Self {
        match self {
            Self::All => Self::Watched,
            Self::Watched => Self::Unwatched,
            Self::Unwatched => Self::All,
        }
    }

    /// The row position this filter paints in the Selector row's watched
    /// filter pill block (the inverse of [`WatchedFilter::from_position`]).
    #[must_use]
    pub fn position(self) -> usize {
        match self {
            Self::All => 0,
            Self::Watched => 1,
            Self::Unwatched => 2,
        }
    }

    #[must_use]
    pub fn from_position(position: usize) -> Option<Self> {
        match position {
            0 => Some(Self::All),
            1 => Some(Self::Watched),
            2 => Some(Self::Unwatched),
            _ => None,
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Watched => "Played",
            Self::Unwatched => "Unplayed",
        }
    }

    #[must_use]
    pub fn matches(self, played: bool) -> bool {
        match self {
            Self::All => true,
            Self::Watched => played,
            Self::Unwatched => !played,
        }
    }
}

/// Result sent from a background fetch thread back to the Feeds tab.
#[derive(Debug)]
pub struct FeedTabRefreshResult {
    pub feed_id: String,
    pub subscription_index: usize,
    pub entries: Result<Vec<FeedEntry>, crate::UiModelError>,
}

/// Mutable state held by the Feeds tab.
#[derive(Debug)]
pub struct FeedTabState {
    /// Configured subscriptions copied from `Config.feeds` at startup.
    pub subscriptions: Vec<FeedSubscription>,
    /// All fetched entries, one vec per subscription (indexed by
    /// `subscription_index`).
    pub entries: Vec<Vec<FeedEntry>>,
    /// Combined entries for the "All" group, sorted by `pub_date_secs`
    /// descending with `None` dates last. Individual subscription entries use
    /// the same ordering.
    pub all_entries: Vec<FeedEntry>,
    /// True while a refresh is in progress.
    pub loading: bool,
    /// Number of background fetch results still expected. When this
    /// reaches zero, `loading` transitions to `false`.
    pub pending_results: usize,
    /// Channel receiver for background fetch results. `None` after first
    /// take (drained once per tick).
    pub refresh_rx: Option<mpsc::Receiver<FeedTabRefreshResult>>,
    /// Channel sender clone for spawning fetches.
    pub refresh_tx: mpsc::Sender<FeedTabRefreshResult>,
}

impl Default for FeedTabState {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            subscriptions: Vec::new(),
            entries: Vec::new(),
            all_entries: Vec::new(),
            loading: false,
            pending_results: 0,
            refresh_rx: Some(rx),
            refresh_tx: tx,
        }
    }
}

impl FeedTabState {
    /// Rebuild `all_entries` from per-subscription `entries`, sorting each
    /// subscription and the combined list by `pub_date_secs` descending
    /// (None dates last).
    pub fn rebuild_all_entries(&mut self) {
        self.all_entries.clear();
        for sub_entries in &mut self.entries {
            sort_entries_newest_first(sub_entries);
            self.all_entries.extend(sub_entries.iter().cloned());
        }
        sort_entries_newest_first(&mut self.all_entries);
    }
}

/// The order the Feeds tab lists entries in, and the order any surface that
/// answers from them sorts by: newest `pub_date_secs` first, an entry with no
/// date last.
#[must_use]
pub fn newest_first(a: Option<u64>, b: Option<u64>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(a), Some(b)) => b.cmp(&a), // newest first
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

fn sort_entries_newest_first(entries: &mut [FeedEntry]) {
    entries.sort_by(|a, b| newest_first(a.pub_date_secs, b.pub_date_secs));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, pub_date_secs: Option<u64>) -> FeedEntry {
        FeedEntry {
            guid: title.to_string(),
            title: title.to_string(),
            enclosure_url: None,
            link: Some(format!("https://example.test/{title}")),
            mime_type: None,
            duration_ticks: None,
            pub_date_secs,
            feed_kind: Some(mbv_queue::FeedKind::Video),
            feed_id: None,
            position_ticks: 0,
            played: false,
        }
    }

    #[test]
    fn all_group_sorted_newest_first_with_none_last() {
        let mut state = FeedTabState {
            entries: vec![
                vec![entry("old", Some(100)), entry("new", Some(300))],
                vec![entry("nodate", None), entry("mid", Some(200))],
            ],
            ..Default::default()
        };
        state.rebuild_all_entries();
        let titles: Vec<&str> = state.all_entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, vec!["new", "mid", "old", "nodate"]);
    }
}
