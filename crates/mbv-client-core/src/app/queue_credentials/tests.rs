//! The Queue credentials a queue edit carries (design D7 of
//! `mbvd-queue-credentials`). The setup loaders are mocked: the tests build
//! the setup and secret values directly, so no test reads a configuration
//! directory.

use mbv_config::{AudiobookshelfSetup, EmbySetup, SubsonicSetup};
use mbv_ctrl::QueueCredential;
use mbv_queue::{
    AudiobookshelfItem, AudiobookshelfQueueItem, QueueItem, ServiceKind, SubsonicQueueItem,
};

use super::{ServiceCredentials, credentials_for, service_kinds};

const EMBY_TOKEN: &str = "emby-token";
const ABS_API_KEY: &str = "abs-api-key";
const SUBSONIC_PASSWORD: &str = "subsonic-password";

fn emby_item() -> QueueItem {
    let item = mbv_emby_model::test_support::make_item("Movie", "Movie");
    QueueItem::Emby(Box::new(item))
}

fn audiobookshelf_item() -> QueueItem {
    QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(AudiobookshelfQueueItem {
        library_item_id: "show-a".into(),
        episode_id: "episode-1".into(),
        title: "Episode 1".into(),
        show_title: None,
        author: None,
        description: None,
        duration_ticks: None,
        position_ticks: 0,
        played: false,
        pub_date_secs: None,
        is_finished: false,
        cover_path: None,
    }))
}

fn subsonic_item() -> QueueItem {
    QueueItem::Subsonic(Box::new(SubsonicQueueItem {
        library_id: "folder-1".into(),
        group_id: String::new(),
        album_id: "album-1".into(),
        track_id: "track-1".into(),
        title: "Track".into(),
        artist: "Artist".into(),
        album: "Album".into(),
        duration_secs: 120,
        cover_id: None,
        suffix: Some("flac".into()),
    }))
}

fn audiobookshelf_setup() -> (AudiobookshelfSetup, String) {
    (
        AudiobookshelfSetup::new("http://abs.test:13378"),
        ABS_API_KEY.into(),
    )
}

/// The setup and secret of each Service kind, as the Client's configuration
/// and Service secret files hold them.
fn sources() -> ServiceCredentials {
    ServiceCredentials {
        emby: Some((
            EmbySetup::new("http://emby.test:8096", "user-1"),
            EMBY_TOKEN.into(),
        )),
        audiobookshelf: Some(audiobookshelf_setup()),
        subsonic: Some((
            SubsonicSetup::new("http://music.test", "ada"),
            SUBSONIC_PASSWORD.into(),
        )),
    }
}

fn kinds_of(credentials: &[QueueCredential]) -> Vec<ServiceKind> {
    credentials.iter().map(QueueCredential::kind).collect()
}

/// Contract (spec `packaged-queue-credentials`, *The Client never sends a
/// password* and *Queue credential transport is additively negotiated*): a
/// mixed item list gives one credential for each Service kind that holds a
/// setup and a secret, and no credential for a kind that holds no setup.
#[rstest::rstest]
#[case::every_kind_holds_a_setup(
    true,
    vec![ServiceKind::Emby, ServiceKind::Audiobookshelf, ServiceKind::Subsonic]
)]
#[case::no_audiobookshelf_setup(false, vec![ServiceKind::Emby, ServiceKind::Subsonic])]
fn a_mixed_item_list_gives_one_credential_for_each_kind_with_a_setup(
    #[case] audiobookshelf_configured: bool,
    #[case] expected: Vec<ServiceKind>,
) {
    let mut sources = sources();
    sources.audiobookshelf = audiobookshelf_configured.then(audiobookshelf_setup);
    let items = [emby_item(), audiobookshelf_item(), subsonic_item()];

    let credentials = credentials_for(&service_kinds(&items), &sources);

    assert_eq!(kinds_of(&credentials), expected);
}

/// Contract (spec `packaged-queue-credentials`, *The Client never sends a
/// password*): the Subsonic credential holds the username with the token of
/// the password and its salt, and holds no password.
#[test]
fn a_subsonic_credential_carries_a_token_and_its_salt_but_no_password() {
    let credentials = credentials_for(&service_kinds(&[subsonic_item()]), &sources());

    let [
        QueueCredential::Subsonic {
            username,
            token,
            salt,
            ..
        },
    ] = credentials.as_slice()
    else {
        panic!("one Subsonic item gives one Subsonic credential");
    };
    assert_eq!(username, "ada");
    assert_eq!(
        token.as_str(),
        mbv_subsonic::token(SUBSONIC_PASSWORD, salt.as_str())
    );
    assert_ne!(token.as_str(), SUBSONIC_PASSWORD);
    assert_ne!(salt.as_str(), SUBSONIC_PASSWORD);
}
