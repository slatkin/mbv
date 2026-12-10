use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::session::service_startup::{
    AudiobookshelfCompletionKind, AudiobookshelfSetupCompletion, AudiobookshelfValidatedCandidate,
};
use crate::app::tests;
use mbv_core::service_runtime::ServiceState;

fn completion(
    generation: mbv_core::service_runtime::SetupGeneration,
    kind: AudiobookshelfCompletionKind,
    result: Result<mbv_audiobookshelf::AudiobookshelfUser, mbv_audiobookshelf::AudiobookshelfError>,
) -> crate::app::dispatch::session::service_startup::AudiobookshelfCompletion {
    crate::app::dispatch::session::service_startup::AudiobookshelfCompletion {
        generation,
        kind,
        result,
    }
}

fn validated_candidate() -> AudiobookshelfValidatedCandidate {
    AudiobookshelfValidatedCandidate {
        setup: mbv_config::AudiobookshelfSetup::new("https://abs.example.test"),
        user: mbv_audiobookshelf::AudiobookshelfUser {
            id: "reader-id".into(),
            username: "reader".into(),
        },
        api_key: "abs-secret".into(),
    }
}

#[test]
fn stale_completion_after_removal_cannot_mutate_runtime() {
    let mut app = tests::make_app_stub();
    let generation = app.audiobookshelf_runtime.begin_setup();
    app.audiobookshelf_runtime.remove_setup();
    app.apply_audiobookshelf_completion(completion(
        generation,
        AudiobookshelfCompletionKind::Test,
        Ok(mbv_audiobookshelf::AudiobookshelfUser {
            id: "user-id".into(),
            username: "reader".into(),
        }),
    ));
    assert_eq!(
        app.audiobookshelf_runtime.state,
        ServiceState::NotConfigured
    );
    assert!(app.audiobookshelf_runtime.committed.is_none());
}

/// Contract (change `unify-service-setup-lifecycle` row 1.2, design D1): the
/// first-setup commit reaches Ready through the one post-Ready step, so it
/// opens the progress socket and loads the committed library under the
/// committed generation. Before the step was shared, the commit started the
/// socket alone and no library load, so its shelves stayed empty until the
/// next launch.
#[test]
fn a_first_setup_commit_starts_the_socket_under_the_committed_generation() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let generation = app.audiobookshelf_runtime.begin_setup();

    app.apply_audiobookshelf_setup_completion(AudiobookshelfSetupCompletion {
        generation,
        previous_state: ServiceState::NeedsAuthentication,
        result: Ok(validated_candidate()),
    });

    assert_eq!(app.audiobookshelf_runtime.state, ServiceState::Ready);
    assert_eq!(app.audiobookshelf_socket_generation, Some(generation));
    assert_eq!(
        app.setup
            .audiobookshelf_catalog_rx
            .as_ref()
            .map(|load| load.generation),
        Some(generation),
        "the same post-Ready step loads the library"
    );
}
