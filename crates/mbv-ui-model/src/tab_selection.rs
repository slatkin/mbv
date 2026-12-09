use mbv_queue::ServiceKind;

/// Which left-panel tab is selected.
///
/// `Home` is the Continue Watching / home view. `Library { service, index }`
/// holds one library destination: the Service that owns it and that Service's
/// own 0-based index — `App::libs` for Emby, `App::audiobookshelf_libraries`
/// for Audiobookshelf, and the server's folder list for Subsonic. `Feeds` is
/// the synthetic tab appended after libraries when feed subscriptions exist
/// (#471). A Service joins the strip through the section list its callers pass,
/// never through a variant here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabSelection {
    Home,
    Library { service: ServiceKind, index: usize },
    Feeds,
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

    /// The selected library's 0-based index in `service`'s own catalog, or
    /// `None` on Home, on Feeds, and on every other Service's library.
    #[must_use]
    pub fn library_index(self, service: ServiceKind) -> Option<usize> {
        match self {
            Self::Home | Self::Feeds => None,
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

    /// The tab at strip position `pos` (spec `service-browse-dispatch`).
    ///
    /// Home is 0, then `sections` in the order given — each Service with how
    /// many libraries it lists — and Feeds last when `feeds` holds.
    #[must_use]
    pub fn from_position_with_counts(
        pos: usize,
        sections: &[(ServiceKind, usize)],
        feeds: bool,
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
        if feeds { Self::Feeds } else { Self::Home }
    }

    /// The strip position of this tab, the inverse of
    /// [`Self::from_position_with_counts`].
    ///
    /// `sections` is the same ordered list, and `feeds_pos` the Feeds tab's
    /// position when it holds one.
    #[must_use]
    pub fn to_position_with_counts(
        self,
        sections: &[(ServiceKind, usize)],
        feeds_pos: Option<usize>,
    ) -> usize {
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
            Self::Feeds => feeds_pos.unwrap_or(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// The strip order every caller lists, Home first and Feeds last.
    fn sections(emby: usize, audio: usize, subsonic: usize) -> [(ServiceKind, usize); 3] {
        [
            (ServiceKind::Emby, emby),
            (ServiceKind::Audiobookshelf, audio),
            (ServiceKind::Subsonic, subsonic),
        ]
    }

    fn assert_positions_round_trip(emby: usize, audio: usize, subsonic: usize, feeds: bool) {
        let sections = sections(emby, audio, subsonic);
        let total = 1 + emby + audio + subsonic + usize::from(feeds);
        let feeds_pos = feeds.then_some(total - 1);
        let mut seen: Vec<TabSelection> = Vec::new();
        for pos in 0..total {
            let sel = TabSelection::from_position_with_counts(pos, &sections, feeds);
            assert!(
                !seen.contains(&sel),
                "position {pos} collides for {sel:?} with emby={emby} audio={audio} subsonic={subsonic} feeds={feeds}"
            );
            seen.push(sel);
            assert_eq!(
                sel.to_position_with_counts(&sections, feeds_pos),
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
        let sections = sections(2, 2, 1);
        let feeds_pos = Some(6);
        assert_eq!(
            TabSelection::Home.to_position_with_counts(&sections, feeds_pos),
            0
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Emby, 0)
                .to_position_with_counts(&sections, feeds_pos),
            1
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Emby, 1)
                .to_position_with_counts(&sections, feeds_pos),
            2
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Audiobookshelf, 0)
                .to_position_with_counts(&sections, feeds_pos),
            3
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Audiobookshelf, 1)
                .to_position_with_counts(&sections, feeds_pos),
            4
        );
        assert_eq!(
            TabSelection::library(ServiceKind::Subsonic, 0)
                .to_position_with_counts(&sections, feeds_pos),
            5
        );
        assert_eq!(
            TabSelection::Feeds.to_position_with_counts(&sections, feeds_pos),
            6
        );
        assert_eq!(
            TabSelection::from_position_with_counts(3, &sections, true),
            TabSelection::library(ServiceKind::Audiobookshelf, 0)
        );
        assert_eq!(
            TabSelection::from_position_with_counts(5, &sections, true),
            TabSelection::library(ServiceKind::Subsonic, 0)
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
}
