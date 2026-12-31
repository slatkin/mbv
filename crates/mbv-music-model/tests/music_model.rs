use mbv_music_model::{MusicKey, MusicService, majority_artist};
use rstest::rstest;
use std::collections::HashSet;

#[test]
fn music_keys_with_equal_ids_and_different_services_hash_apart() {
    let emby = MusicKey {
        service: MusicService::Emby,
        id: "same-id".to_string(),
    };
    let subsonic = MusicKey {
        service: MusicService::Subsonic,
        id: "same-id".to_string(),
    };
    assert_ne!(emby, subsonic);
    let mut set = HashSet::new();
    set.insert(emby);
    set.insert(subsonic);
    assert_eq!(set.len(), 2);
}

/// The artist vote Emby and Subsonic share (#1111): the majority name wins, the
/// first-seen name wins a tie, an empty name takes a sample slot without voting,
/// and only the first five rows are sampled.
#[rstest]
#[case::majority_wins(&["A", "B", "A", "A", "B"], Some("A"))]
#[case::first_seen_wins_a_tie(&["B", "A", "A", "B"], Some("B"))]
#[case::an_empty_name_takes_a_sample_slot(&["A", "A", "", "", "", "B", "B", "B"], Some("A"))]
#[case::the_sample_stops_after_five_rows(&["A", "B", "B", "B", "B", "A", "A", "A"], Some("B"))]
fn the_artist_vote_takes_the_majority_of_the_first_five_rows(
    #[case] names: &[&str],
    #[case] expected: Option<&str>,
) {
    assert_eq!(majority_artist(names.iter().copied()), expected);
}
