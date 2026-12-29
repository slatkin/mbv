use mbv_emby_model::EmbyItem;
use mbv_queue::ServiceKind;

use crate::context_menu::FindInLibraryRequest;

/// One Service Global Search can query (expand-global-search-services design
/// D1). The variants are declared in the canonical presentation order, and
/// every surface that lists Services reads [`Self::ALL`] instead of writing an
/// order of its own.
///
/// `Filesystem` is the one Service Global Search queries nothing of (change
/// `add-filesystem-service` adds no folder search), so [`Self::ALL`] never lists
/// it: a Filesystem track's [`FindInLibraryRequest`] target names it instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SearchService {
    Emby,
    Audiobookshelf,
    Subsonic,
    Filesystem,
    Feeds,
}

impl SearchService {
    /// The canonical order every surface lists the Services in.
    pub const ALL: [Self; 4] = [
        Self::Emby,
        Self::Audiobookshelf,
        Self::Subsonic,
        Self::Feeds,
    ];

    /// The user-facing Service name, taken from the Service's own kind so one
    /// vocabulary names it everywhere. Feeds names no [`ServiceKind`], so it is
    /// `Feeds` here, never `RSS`.
    #[must_use]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Emby => ServiceKind::Emby.display_name(),
            Self::Audiobookshelf => ServiceKind::Audiobookshelf.display_name(),
            Self::Subsonic => ServiceKind::Subsonic.display_name(),
            Self::Filesystem => ServiceKind::Filesystem.display_name(),
            Self::Feeds => "Feeds",
        }
    }
}

/// What one Global Search run searches: every Service, or just one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SearchScope {
    #[default]
    All,
    Service(SearchService),
}

impl SearchScope {
    /// Whether this scope searches `service`: every Service under
    /// [`Self::All`], and its own alone under [`Self::Service`].
    #[must_use]
    pub fn covers(self, service: SearchService) -> bool {
        match self {
            Self::All => true,
            Self::Service(scoped) => scoped == service,
        }
    }
}

/// One Global Search result: its own identity, the two display lines, the
/// library target activation opens, and the item the hit's own row menu is
/// built from.
///
/// The two identity fields are separate facts: `target` names ids alone, which
/// is all activation and every Audiobookshelf, Subsonic, or Feeds menu builder
/// reads, while `menu_item` carries the one item a builder reads in full.
#[derive(Clone, Debug, PartialEq)]
pub struct GlobalSearchHit {
    /// Service-qualified identity of the hit, unique within one response.
    pub key: String,
    pub title: String,
    /// The second display line: the media kind and the context that tells two
    /// same-named rows apart. Every Service answers one.
    pub subtitle: String,
    pub target: FindInLibraryRequest,
    /// The Emby item the hit's own row menu is built from, because Emby's menu
    /// builder reads the item itself — its folder flag, played state, and
    /// favourite flag — and no store holds a searched item its destination
    /// library never listed. `None` for every other Service, whose menu
    /// builders resolve from the ids `target` already carries.
    pub menu_item: Option<Box<EmbyItem>>,
}

impl GlobalSearchHit {
    /// The Service that answered: the one `target`'s kind names, so a hit
    /// carries one Service fact and never a second that could disagree.
    #[must_use]
    pub fn service(&self) -> SearchService {
        match &self.target {
            FindInLibraryRequest::Emby { .. } => SearchService::Emby,
            FindInLibraryRequest::Subsonic { .. } => SearchService::Subsonic,
            FindInLibraryRequest::AudiobookshelfBook { .. }
            | FindInLibraryRequest::AudiobookshelfPodcast { .. } => SearchService::Audiobookshelf,
            FindInLibraryRequest::FeedSubscription { .. } | FindInLibraryRequest::Feed { .. } => {
                SearchService::Feeds
            }
            // A Global Search answers no Filesystem hit, because no search
            // reads a folder (change `add-filesystem-service`); a Filesystem
            // target is a queue item's alone.
            FindInLibraryRequest::Filesystem { .. } => SearchService::Filesystem,
        }
    }
}

/// One Service's answer to one Global Search query. `query_id` names the query
/// that asked, so an answer to a superseded query is discarded the way
/// [`SearchSidebar::apply_drain`] discards a stale Emby response.
#[derive(Clone, Debug, PartialEq)]
pub struct GlobalSearchResponse {
    pub query_id: u64,
    pub service: SearchService,
    pub result: Result<Vec<GlobalSearchHit>, String>,
}

#[derive(Debug)]
pub struct SearchSidebar {
    pub query: String,
    pub results: Vec<EmbyItem>,
    pub loading: bool,
    pub type_filter: usize,
    pub last_drain_error: Option<String>,
}

#[must_use]
pub fn is_navigable_type(item_type: &str) -> bool {
    matches!(
        item_type,
        "Series"
            | "Episode"
            | "Season"
            | "Movie"
            | "Video"
            | "Audio"
            | "MusicAlbum"
            | "MusicArtist"
    )
}

impl Default for SearchSidebar {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchSidebar {
    #[must_use]
    pub fn new() -> Self {
        Self {
            query: String::new(),
            results: Vec::new(),
            loading: false,
            type_filter: 0,
            last_drain_error: None,
        }
    }

    pub fn on_query_changed(&mut self) {
        self.loading = true;
        self.results.clear();
        self.type_filter = 0;
        self.last_drain_error = None;
    }

    /// Apply one drained search response. Returns whether it applied
    /// (wheel-scrolls-viewport 5.4a): `false` for the stale-query discard,
    /// with the filtered view untouched.
    pub fn apply_drain(
        &mut self,
        query: &str,
        result: Result<Vec<EmbyItem>, crate::UiModelError>,
    ) -> bool {
        // A faster keystroke can dispatch a newer query while an older one
        // is still in flight; responses race on arrival order, not send
        // order. Discard anything that isn't answering the live query,
        // and leave `loading` untouched -- a request for the current query
        // may still be in flight.
        if query != self.query {
            return false;
        }
        self.loading = false;
        self.type_filter = 0;
        match result {
            Ok(items) => {
                self.results = items
                    .into_iter()
                    .filter(|item| is_navigable_type(&item.item_type))
                    .collect();
                self.last_drain_error = None;
            }
            Err(error) => {
                self.last_drain_error = Some(error.to_string());
            }
        }
        true
    }

    #[must_use]
    pub fn available_types(&self) -> Vec<&str> {
        let mut seen = std::collections::HashSet::new();
        let mut types: Vec<&str> = self
            .results
            .iter()
            .filter_map(|r| {
                let t = r.item_type.as_str();
                seen.insert(t).then_some(t)
            })
            .collect();
        types.sort_by_key(|t| Self::type_sort_key(t));
        types
    }

    #[must_use]
    pub fn filtered_results(&self) -> Vec<&EmbyItem> {
        let types = self.available_types();
        let filter = if self.type_filter == 0 {
            None
        } else {
            types.get(self.type_filter - 1).copied()
        };
        self.results
            .iter()
            .filter(|r| filter.is_none_or(|t| r.item_type == t))
            .collect()
    }

    fn type_sort_key(t: &str) -> u8 {
        match t {
            "Movie" => 0,
            "Series" => 1,
            "Season" => 2,
            "Episode" => 3,
            "Video" => 4,
            "Audio" => 5,
            "MusicAlbum" => 6,
            "MusicArtist" => 7,
            _ => 8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SearchService, SearchSidebar};
    use mbv_emby_model::test_support::make_item;

    #[test]
    fn search_services_list_in_canonical_order() {
        assert_eq!(
            SearchService::ALL.map(SearchService::display_name),
            ["Emby", "Audiobookshelf", "Subsonic", "Feeds"]
        );
    }

    #[test]
    fn available_types_list_video_with_the_video_types() {
        let mut sidebar = SearchSidebar::new();
        sidebar.apply_drain(
            "",
            Ok(vec![
                make_item("Artist 1", "MusicArtist"),
                make_item("Clip 1", "Video"),
                make_item("Movie 1", "Movie"),
                make_item("Album 1", "MusicAlbum"),
            ]),
        );

        assert_eq!(
            sidebar.available_types(),
            ["Movie", "Video", "MusicAlbum", "MusicArtist"]
        );
    }

    #[test]
    fn global_drain_replaces_results_and_resets_state() {
        let mut sidebar = SearchSidebar::new();
        sidebar.type_filter = 2;
        sidebar.loading = true;
        sidebar.results = vec![make_item("Stale", "Movie")];

        let items = vec![
            make_item("Movie 1", "Movie"),
            make_item("Series 1", "Series"),
        ];
        sidebar.apply_drain("", Ok(items));

        assert!(!sidebar.loading);
        assert_eq!(sidebar.type_filter, 0);
        assert_eq!(sidebar.results.len(), 2);
    }

    #[test]
    fn global_drain_error_clears_loading_preserves_results() {
        let mut sidebar = SearchSidebar::new();
        sidebar.loading = true;
        let prior = vec![make_item("Previous", "Movie")];
        sidebar.results = prior.clone();

        sidebar.apply_drain("", Err(crate::UiModelError::operation("API timeout")));

        assert!(!sidebar.loading);
        assert_eq!(sidebar.last_drain_error.as_deref(), Some("API timeout"));
        let prior_names: Vec<&str> = prior.iter().map(|r| r.name.as_str()).collect();
        let actual_names: Vec<&str> = sidebar.results.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(actual_names, prior_names);
    }

    #[test]
    fn successful_drain_clears_last_drain_error() {
        let mut sidebar = SearchSidebar::new();
        sidebar.loading = true;
        sidebar.last_drain_error = Some("API timeout".into());

        sidebar.apply_drain("", Ok(vec![make_item("Movie 1", "Movie")]));

        assert!(sidebar.last_drain_error.is_none());
    }

    #[test]
    fn on_query_changed_clears_last_drain_error() {
        let mut sidebar = SearchSidebar::new();
        sidebar.last_drain_error = Some("API timeout".into());
        sidebar.query = "new".into();

        sidebar.on_query_changed();

        assert!(sidebar.last_drain_error.is_none());
    }

    #[test]
    fn global_drain_filters_unnavigable_types() {
        let mut sidebar = SearchSidebar::new();
        let items = vec![
            make_item("Movie 1", "Movie"),
            make_item("Series 1", "Series"),
            make_item("Audio 1", "Audio"),
            make_item("Album 1", "MusicAlbum"),
            make_item("Home video 1", "Video"),
            make_item("BoxSet 1", "BoxSet"),
            make_item("Book 1", "Book"),
            make_item("Photo 1", "Photo"),
        ];

        sidebar.apply_drain("", Ok(items));

        assert_eq!(sidebar.results.len(), 5);
        let types: Vec<&str> = sidebar
            .results
            .iter()
            .map(|r| r.item_type.as_str())
            .collect();
        assert!(types.contains(&"Movie"));
        assert!(types.contains(&"Series"));
        assert!(types.contains(&"Audio"));
        assert!(types.contains(&"MusicAlbum"));
        assert!(types.contains(&"Video"));
        assert!(!types.contains(&"BoxSet"));
        assert!(!types.contains(&"Book"));
        assert!(!types.contains(&"Photo"));
    }

    #[test]
    fn stale_response_is_discarded_current_response_applies() {
        let mut sidebar = SearchSidebar::new();
        sidebar.query = "a".into();
        sidebar.loading = true;
        sidebar.results = vec![make_item("Older", "Movie")];
        // A newer keystroke arrives before the "a" response does.
        sidebar.query = "ab".into();

        assert!(!sidebar.apply_drain("a", Ok(vec![make_item("Stale", "Movie")])));

        assert!(sidebar.loading, "stale response must not touch loading");
        assert_eq!(sidebar.results, [make_item("Older", "Movie")]);

        assert!(sidebar.apply_drain("ab", Ok(vec![make_item("Fresh", "Movie")])));

        assert!(!sidebar.loading);
        assert_eq!(sidebar.results.len(), 1);
        assert_eq!(sidebar.results[0].name, "Fresh");
    }
}
