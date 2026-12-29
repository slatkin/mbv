use mbv_queue::ServiceKind;

/// Which left-panel tab is selected.
///
/// `Home` is the Continue Watching / home view. `Library { service, index }`
/// holds one library destination: the Service that owns it and that Service's
/// own 0-based index — `App::libs` for Emby, `App::audiobookshelf_libraries`
/// for Audiobookshelf, and the server's folder list for Subsonic. A Filesystem
/// folder's index counts the added folders that can be read, in the order they
/// were added (change `add-filesystem-service`, design D4). `OpdsBooks`
/// is the OPDS Service's one Books catalog (change `add-opds-ebook-reader`,
/// design D4), and `Feeds` the synthetic tab appended after libraries when feed
/// subscriptions exist (#471). Both follow every Service library, Books
/// directly before Feeds. A Service joins the strip through the section list
/// its callers pass, never through a variant here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabSelection {
    Home,
    Library { service: ServiceKind, index: usize },
    OpdsBooks,
    Feeds,
}

/// The synthetic tabs that follow the Service libraries, in strip order
/// (change `add-opds-ebook-reader`, design D4): the OPDS Service's Books
/// catalog, then Feeds. The strip reads one value, so a tab that presents
/// shifts the tabs after it and no caller spells the order twice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TabTail {
    /// Whether the Books destination presents: the OPDS Service is Ready.
    pub books: bool,
    /// Whether the Feeds destination presents: feed subscriptions exist.
    pub feeds: bool,
}

impl TabTail {
    /// The strip's trailing tabs for a `books` and `feeds` presence.
    #[must_use]
    pub fn new(books: bool, feeds: bool) -> Self {
        Self { books, feeds }
    }

    /// The count of trailing tabs this tail presents.
    #[must_use]
    pub fn len(self) -> usize {
        usize::from(self.books) + usize::from(self.feeds)
    }

    /// Whether the tail presents no trailing tab.
    #[must_use]
    pub fn is_empty(self) -> bool {
        !self.books && !self.feeds
    }

    /// The position the Books tab takes after `libraries` Service libraries,
    /// or `None` while it presents none.
    #[must_use]
    pub fn books_position(self, libraries: usize) -> Option<usize> {
        self.books.then_some(libraries + 1)
    }

    /// The position the Feeds tab takes after `libraries` Service libraries,
    /// or `None` while it presents none.
    #[must_use]
    pub fn feeds_position(self, libraries: usize) -> Option<usize> {
        self.feeds
            .then_some(libraries + 1 + usize::from(self.books))
    }
}

impl TabSelection {
    /// The library destination of `service` at `index`.
    #[must_use]
    pub fn library(service: ServiceKind, index: usize) -> Self {
        Self::Library { service, index }
    }

    /// `true` when the Home / Continue Watching tab is selected.
    #[must_use]
    pub fn is_home(self) -> bool {
        matches!(self, Self::Home)
    }

    /// `true` when the Feeds tab is selected.
    #[must_use]
    pub fn is_feeds(self) -> bool {
        matches!(self, Self::Feeds)
    }

    /// `true` when the OPDS Books destination is selected.
    #[must_use]
    pub fn is_opds_books(self) -> bool {
        matches!(self, Self::OpdsBooks)
    }

    /// The selected library's 0-based index in `service`'s own catalog, or
    /// `None` on Home, on Feeds, on the OPDS Books catalog, and on every other
    /// Service's library.
    #[must_use]
    pub fn library_index(self, service: ServiceKind) -> Option<usize> {
        match self {
            Self::Home | Self::OpdsBooks | Self::Feeds => None,
            Self::Library {
                service: owner,
                index,
            } => (owner == service).then_some(index),
        }
    }

    /// The tab a Subsonic Music folder id names (spec
    /// `subsonic-music-library`). A folder id is the server's own id, so a
    /// server that re-lists its folders can move it: an id the listed folders
    /// no longer hold restores Home rather than another folder's Music.
    #[must_use]
    pub fn from_subsonic_folder_id(folder_id: &str, folder_ids: &[String]) -> Self {
        folder_ids
            .iter()
            .position(|listed| listed == folder_id)
            .map_or(Self::Home, |index| {
                Self::library(ServiceKind::Subsonic, index)
            })
    }

    /// The tab a Filesystem folder path names (spec
    /// `filesystem-music-library`, change `add-filesystem-service` design D4).
    /// `folders` is the added folders that can be read, in the order they were
    /// added, so the index it answers counts those alone: a folder removed
    /// since the launch state was saved, or one that can no longer be read,
    /// restores Home rather than another folder's Music.
    #[must_use]
    pub fn from_filesystem_folder_path(folder: &str, folders: &[String]) -> Self {
        folders
            .iter()
            .position(|listed| listed == folder)
            .map_or(Self::Home, |index| {
                Self::library(ServiceKind::Filesystem, index)
            })
    }

    /// The tab at strip position `pos` (spec `service-browse-dispatch`).
    ///
    /// Home is 0, then `sections` in the order given — each Service with how
    /// many libraries it lists — then the tail: the Books tab, and Feeds when
    /// `tail` presents each.
    #[must_use]
    pub fn from_position_with_counts(
        pos: usize,
        sections: &[(ServiceKind, usize)],
        tail: TabTail,
    ) -> Self {
        if pos == 0 {
            return Self::Home;
        }
        let mut offset = 0;
        for (service, count) in sections {
            if pos <= offset + count {
                return Self::library(*service, pos - offset - 1);
            }
            offset += count;
        }
        if tail.books_position(offset) == Some(pos) {
            return Self::OpdsBooks;
        }
        if tail.feeds { Self::Feeds } else { Self::Home }
    }

    /// The strip position of this tab, the inverse of
    /// [`Self::from_position_with_counts`].
    ///
    /// `sections` is the same ordered list, and `tail` the trailing tabs the
    /// strip presents.
    #[must_use]
    pub fn to_position_with_counts(
        self,
        sections: &[(ServiceKind, usize)],
        tail: TabTail,
    ) -> usize {
        let libraries: usize = sections.iter().map(|(_, count)| count).sum();
        match self {
            Self::Home => 0,
            Self::Library { service, index } => {
                let offset: usize = sections
                    .iter()
                    .take_while(|(listed, _)| *listed != service)
                    .map(|(_, count)| count)
                    .sum();
                offset + index + 1
            }
            Self::OpdsBooks => tail.books_position(libraries).unwrap_or(0),
            Self::Feeds => tail.feeds_position(libraries).unwrap_or(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// The strip order every caller lists, Home first and Feeds last.
    fn sections(
        emby: usize,
        audio: usize,
        subsonic: usize,
        filesystem: usize,
    ) -> [(ServiceKind, usize); 4] {
        [
            (ServiceKind::Emby, emby),
            (ServiceKind::Audiobookshelf, audio),
            (ServiceKind::Subsonic, subsonic),
            (ServiceKind::Filesystem, filesystem),
        ]
    }

    fn assert_positions_round_trip(
        emby: usize,
        audio: usize,
        subsonic: usize,
        filesystem: usize,
        books: bool,
        feeds: bool,
    ) {
        let sections = sections(emby, audio, subsonic, filesystem);
        let tail = TabTail::new(books, feeds);
        let total = 1 + emby + audio + subsonic + filesystem + tail.len();
        let mut seen: Vec<TabSelection> = Vec::new();
        for pos in 0..total {
            let sel = TabSelection::from_position_with_counts(pos, &sections, tail);
            assert!(
                !seen.contains(&sel),
                "position {pos} collides for {sel:?} with emby={emby} audio={audio} subsonic={subsonic} filesystem={filesystem} books={books} feeds={feeds}"
            );
            seen.push(sel);
            assert_eq!(
                sel.to_position_with_counts(&sections, tail),
                pos,
                "round trip failed for {sel:?} at {pos} (emby={emby} audio={audio} subsonic={subsonic} filesystem={filesystem} books={books} feeds={feeds})"
            );
        }
    }

    /// The count-aware mapping must assign every visible Home / Emby /
    /// Audiobookshelf / Subsonic / Filesystem / Books / Feeds destination a
    /// unique position and round-trip it, for zero, one, and multiple
    /// destinations from each Service and either tail tab present.
    #[rstest]
    fn count_aware_mixed_strip_positions_are_unique_and_round_trip(
        #[values(0, 1, 2)] emby: usize,
        #[values(0, 1, 2)] audio: usize,
        #[values(0, 1, 2)] subsonic: usize,
        #[values(0, 1, 2)] filesystem: usize,
        #[values(false, true)] books: bool,
        #[values(false, true)] feeds: bool,
    ) {
        assert_positions_round_trip(emby, audio, subsonic, filesystem, books, feeds);
    }

    /// Documents the displayed strip order: Home, then Emby libraries, then
    /// Audiobookshelf libraries, then Subsonic Music folders, then Filesystem
    /// folders, then the Books catalog, then Feeds, with no shared positions.
    #[test]
    fn count_aware_strip_orders_services_then_filesystem_then_books_then_feeds() {
        let sections = sections(2, 2, 1, 2);
        let tail = TabTail::new(true, true);
        assert_eq!(
            TabSelection::Home.to_position_with_counts(&sections, tail),
            0
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Emby, 0).to_position_with_counts(&sections, tail),
            1
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Emby, 1).to_position_with_counts(&sections, tail),
            2
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Audiobookshelf, 0)
                .to_position_with_counts(&sections, tail),
            3
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Audiobookshelf, 1)
                .to_position_with_counts(&sections, tail),
            4
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Subsonic, 0)
                .to_position_with_counts(&sections, tail),
            5
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Filesystem, 0)
                .to_position_with_counts(&sections, tail),
            6
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Filesystem, 1)
                .to_position_with_counts(&sections, tail),
            7
        );
        assert_eq!(
            TabSelection::OpdsBooks.to_position_with_counts(&sections, tail),
            8
        );
        assert_eq!(
            TabSelection::Feeds.to_position_with_counts(&sections, tail),
            9
        );
        assert_eq!(
            TabSelection::from_position_with_counts(3, &sections, tail),
            TabSelection::library(ServiceKind::Audiobookshelf, 0)
        );
        assert_eq!(
            TabSelection::from_position_with_counts(5, &sections, tail),
            TabSelection::library(ServiceKind::Subsonic, 0)
        );
        assert_eq!(
            TabSelection::from_position_with_counts(7, &sections, tail),
            TabSelection::library(ServiceKind::Filesystem, 1)
        );
        assert_eq!(
            TabSelection::from_position_with_counts(8, &sections, tail),
            TabSelection::OpdsBooks
        );
        assert_eq!(
            TabSelection::from_position_with_counts(9, &sections, tail),
            TabSelection::Feeds
        );
    }

    /// The Books tab sits directly after every Service library and directly
    /// before Feeds, and the strip goes back to Feeds' old position when OPDS
    /// presents no Books catalog (change `add-opds-ebook-reader`, design D4).
    #[test]
    fn books_precedes_feeds_and_leaves_the_strip_alone_when_absent() {
        let sections = sections(1, 0, 1, 0);
        let with_books = TabTail::new(true, true);
        let without_books = TabTail::new(false, true);
        assert_eq!(
            TabSelection::OpdsBooks.to_position_with_counts(&sections, with_books),
            3
        );
        assert_eq!(
            TabSelection::Feeds.to_position_with_counts(&sections, with_books),
            4
        );
        assert_eq!(
            TabSelection::Feeds.to_position_with_counts(&sections, without_books),
            3
        );
        assert_eq!(
            TabSelection::OpdsBooks.to_position_with_counts(&sections, without_books),
            0
        );
        assert_eq!(
            TabSelection::from_position_with_counts(3, &sections, with_books),
            TabSelection::OpdsBooks
        );
        assert_eq!(
            TabSelection::from_position_with_counts(3, &sections, without_books),
            TabSelection::Feeds
        );
    }

    /// A library tab answers only the index of the Service that owns it, so no
    /// caller can read another Service's library through it.
    #[test]
    fn library_index_answers_only_its_own_service() {
        let emby = TabSelection::library(ServiceKind::Emby, 2);
        assert_eq!(emby.library_index(ServiceKind::Emby), Some(2));
        assert_eq!(emby.library_index(ServiceKind::Audiobookshelf), None);
        assert_eq!(TabSelection::Home.library_index(ServiceKind::Emby), None);
        assert_eq!(TabSelection::Feeds.library_index(ServiceKind::Emby), None);
    }

    /// A folder id the server still lists selects that folder's tab; an id it
    /// no longer lists restores Home (spec `subsonic-music-library`, "A
    /// stored folder is gone").
    #[rstest]
    #[case::listed("2", TabSelection::library(ServiceKind::Subsonic, 1))]
    #[case::unknown("9", TabSelection::Home)]
    fn subsonic_folder_id_restores_its_tab_or_home(
        #[case] folder_id: &str,
        #[case] expected: TabSelection,
    ) {
        let listed = ["1".to_string(), "2".to_string()];
        assert_eq!(
            TabSelection::from_subsonic_folder_id(folder_id, &listed),
            expected
        );
    }

    /// A folder path the added readable folders still hold selects that
    /// folder's tab; a folder removed or unreadable since restores Home (spec
    /// `filesystem-music-library`, change `add-filesystem-service` design D4).
    #[rstest]
    #[case::listed("/music/rock", TabSelection::library(ServiceKind::Filesystem, 1))]
    #[case::removed("/music/gone", TabSelection::Home)]
    #[case::unreadable("/mnt/absent", TabSelection::Home)]
    fn filesystem_folder_path_restores_its_tab_or_home(
        #[case] folder: &str,
        #[case] expected: TabSelection,
    ) {
        let listed = ["/music".to_string(), "/music/rock".to_string()];
        assert_eq!(
            TabSelection::from_filesystem_folder_path(folder, &listed),
            expected
        );
    }
}
