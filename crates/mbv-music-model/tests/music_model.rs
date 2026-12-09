use mbv_music_model::{MusicKey, majority_artist};
use mbv_queue::ServiceKind;
use rstest::rstest;
use std::collections::HashSet;

#[test]
fn music_keys_with_equal_ids_and_different_services_hash_apart() {
    let emby = MusicKey {
        service: ServiceKind::Emby,
        id: "same-id".to_string(),
    };
    let audiobookshelf = MusicKey {
        service: ServiceKind::Audiobookshelf,
        id: "same-id".to_string(),
    };
    assert_ne!(emby, audiobookshelf);
    let mut set = HashSet::new();
    set.insert(emby);
    set.insert(audiobookshelf);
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
