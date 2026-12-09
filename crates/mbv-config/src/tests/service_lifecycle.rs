//! The shared Service setup lifecycle (`service_lifecycle`): the contracts
//! both Audiobookshelf and Subsonic rely on, checked once with each Service
//! as a case.

use crate::{
    AudiobookshelfSetup, ConfigError, SubsonicSetup, save_audiobookshelf_setup_unlocked_at,
    save_subsonic_setup_unlocked_at,
};
use rstest::rstest;

#[derive(Clone, Copy)]
enum Service {
    Audiobookshelf,
    Subsonic,
}

impl Service {
    fn name(self) -> &'static str {
        match self {
            Self::Audiobookshelf => "audiobookshelf",
            Self::Subsonic => "subsonic",
        }
    }

    /// The unlocked setup save of this Service, as its transaction calls it.
    fn save(self, path: &std::path::Path) -> Result<(), ConfigError> {
        match self {
            Self::Audiobookshelf => save_audiobookshelf_setup_unlocked_at(
                &AudiobookshelfSetup::new("https://books.example.test"),
                path,
            ),
            Self::Subsonic => save_subsonic_setup_unlocked_at(
                &SubsonicSetup::new("https://music.example.test", "alice"),
                path,
            ),
        }
    }
}

/// Contract: the transactional setup save reports a section that is not a
/// table as a lifecycle error, never a panic. The settings save's `section`
/// helper unwraps, so this path must not call it.
#[rstest]
#[case::audiobookshelf(Service::Audiobookshelf)]
#[case::subsonic(Service::Subsonic)]
fn a_setup_save_reports_a_section_that_is_not_a_table(#[case] service: Service) {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    std::fs::write(&path, format!("{} = 3\n", service.name())).unwrap();

    let error = service.save(&path).unwrap_err();

    assert!(error.is_lifecycle(), "{error}");
    assert_eq!(
        error.to_string(),
        format!(
            "update {}: {} is not a table",
            path.display(),
            service.name()
        )
    );
}
