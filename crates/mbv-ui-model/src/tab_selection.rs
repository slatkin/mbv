/// Which left-panel tab is selected.
///
/// `Home` is the Continue Watching / home view. `EmbyLibrary(usize)` holds
/// the 0-based index into `App::libs`; `AudiobookshelfLibrary(usize)` holds
/// the 0-based index into `App::audiobookshelf_libraries`;
/// `SubsonicLibrary(usize)` holds the 0-based position of one Subsonic Music
/// folder in the server's folder list. `Feeds` is the synthetic tab appended
/// after libraries when feed subscriptions exist (#471). The strip order is
/// Home, Emby libraries, Audiobookshelf libraries, Subsonic Music folders,
/// then Feeds (change `add-subsonic-service`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabSelection {
    Home,
    EmbyLibrary(usize),
    AudiobookshelfLibrary(usize),
    SubsonicLibrary(usize),
    Feeds,
}

impl TabSelection {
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

    /// The 0-based Emby library index, or `None` on Home,
    /// Audiobookshelf, Subsonic, and Feeds.
    #[must_use]
    pub fn emby_library_index(self) -> Option<usize> {
        match self {
            Self::Home
            | Self::Feeds
            | Self::AudiobookshelfLibrary(_)
            | Self::SubsonicLibrary(_) => None,
            Self::EmbyLibrary(i) => Some(i),
        }
    }

    #[must_use]
    pub fn audiobookshelf_index(self) -> Option<usize> {
        match self {
            Self::AudiobookshelfLibrary(i) => Some(i),
            Self::Home | Self::EmbyLibrary(_) | Self::SubsonicLibrary(_) | Self::Feeds => None,
        }
    }

    /// The 0-based Subsonic Music folder index, or `None` on every other tab.
    #[must_use]
    pub fn subsonic_index(self) -> Option<usize> {
        match self {
            Self::SubsonicLibrary(i) => Some(i),
            Self::Home | Self::EmbyLibrary(_) | Self::AudiobookshelfLibrary(_) | Self::Feeds => {
                None
            }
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
            .map_or(Self::Home, Self::SubsonicLibrary)
    }

    #[must_use]
    pub fn from_position_with_counts(
        pos: usize,
        emby: usize,
        audio: usize,
        subsonic: usize,
        feeds: bool,
    ) -> Self {
        if pos == 0 {
            Self::Home
        } else if pos <= emby {
            Self::EmbyLibrary(pos - 1)
        } else if pos <= emby + audio {
            Self::AudiobookshelfLibrary(pos - emby - 1)
        } else if pos <= emby + audio + subsonic {
            Self::SubsonicLibrary(pos - emby - audio - 1)
        } else if feeds {
            Self::Feeds
        } else {
            Self::Home
        }
    }

    #[must_use]
    pub fn to_position_with_counts(
        self,
        emby: usize,
        audio: usize,
        feeds_pos: Option<usize>,
    ) -> usize {
        match self {
            Self::Home => 0,
            Self::EmbyLibrary(i) => i + 1,
            Self::AudiobookshelfLibrary(i) => emby + i + 1,
            Self::SubsonicLibrary(i) => emby + audio + i + 1,
            Self::Feeds => feeds_pos.unwrap_or(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn assert_positions_round_trip(emby: usize, audio: usize, subsonic: usize, feeds: bool) {
        let total = 1 + emby + audio + subsonic + usize::from(feeds);
        let feeds_pos = feeds.then_some(total - 1);
        let mut seen: Vec<TabSelection> = Vec::new();
        for pos in 0..total {
            let sel = TabSelection::from_position_with_counts(pos, emby, audio, subsonic, feeds);
            assert!(
                !seen.contains(&sel),
                "position {pos} collides for {sel:?} with emby={emby} audio={audio} subsonic={subsonic} feeds={feeds}"
            );
            seen.push(sel);
            assert_eq!(
                sel.to_position_with_counts(emby, audio, feeds_pos),
                pos,
                "round trip failed for {sel:?} at {pos} (emby={emby} audio={audio} subsonic={subsonic} feeds={feeds})"
            );
        }
    }

    /// The count-aware mapping must assign every visible Home / Emby /
    /// Audiobookshelf / Subsonic / Feeds destination a unique position and
    /// round-trip it, for zero, one, and multiple destinations from each
    /// Remote Service.
    #[rstest]
    fn count_aware_mixed_strip_positions_are_unique_and_round_trip(
        #[values(0, 1, 2)] emby: usize,
        #[values(0, 1, 2)] audio: usize,
        #[values(0, 1, 2)] subsonic: usize,
        #[values(false, true)] feeds: bool,
    ) {
        assert_positions_round_trip(emby, audio, subsonic, feeds);
    }

    /// Documents the displayed strip order: Home, then Emby libraries, then
    /// Audiobookshelf libraries, then Subsonic Music folders, then Feeds, with
    /// no shared positions.
    #[test]
    fn count_aware_strip_orders_emby_then_audiobookshelf_then_subsonic_then_feeds() {
        let emby = 2;
        let audio = 2;
        let subsonic = 1;
        let feeds_pos = Some(6);
        assert_eq!(
            TabSelection::Home.to_position_with_counts(emby, audio, feeds_pos),
            0
        );
        assert_eq!(
            TabSelection::EmbyLibrary(0).to_position_with_counts(emby, audio, feeds_pos),
            1
        );
        assert_eq!(
            TabSelection::EmbyLibrary(1).to_position_with_counts(emby, audio, feeds_pos),
            2
        );
        assert_eq!(
            TabSelection::AudiobookshelfLibrary(0).to_position_with_counts(emby, audio, feeds_pos),
            3
        );
        assert_eq!(
            TabSelection::AudiobookshelfLibrary(1).to_position_with_counts(emby, audio, feeds_pos),
            4
        );
        assert_eq!(
            TabSelection::SubsonicLibrary(0).to_position_with_counts(emby, audio, feeds_pos),
            5
        );
        assert_eq!(
            TabSelection::Feeds.to_position_with_counts(emby, audio, feeds_pos),
            6
        );
        assert_eq!(
            TabSelection::from_position_with_counts(3, emby, audio, subsonic, true),
            TabSelection::AudiobookshelfLibrary(0)
        );
        assert_eq!(
            TabSelection::from_position_with_counts(5, emby, audio, subsonic, true),
            TabSelection::SubsonicLibrary(0)
        );
    }

    /// A folder id the server still lists selects that folder's tab; an id it
    /// no longer lists restores Home (spec `subsonic-music-library`, "A
    /// stored folder is gone").
    #[rstest]
    #[case::listed("2", TabSelection::SubsonicLibrary(1))]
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
}
