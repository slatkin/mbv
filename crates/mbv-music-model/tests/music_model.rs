use mbv_music_model::MusicKey;
use mbv_queue::ServiceKind;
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
