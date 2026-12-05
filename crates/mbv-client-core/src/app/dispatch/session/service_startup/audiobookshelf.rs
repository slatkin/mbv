use crate::app::AudiobookshelfEvent;
use mbv_audiobookshelf::{AudiobookshelfClient, ProgressFinishedUpdate};
use mbv_config::load_service_secret;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_queue::ServiceKind;
use mbv_ui_model::context_menu::AudiobookshelfMenuTarget;
use std::sync::mpsc;

#[derive(Debug)]
pub(in crate::app) enum AudiobookshelfCompletionKind {
    Startup,
    Test,
}

#[derive(Debug)]
pub(crate) struct AudiobookshelfCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) kind: AudiobookshelfCompletionKind,
    pub(in crate::app) result:
        Result<mbv_audiobookshelf::AudiobookshelfUser, mbv_audiobookshelf::AudiobookshelfError>,
}

pub(in crate::app) struct AudiobookshelfValidatedCandidate {
    pub(in crate::app) setup: mbv_config::AudiobookshelfSetup,
    pub(in crate::app) user: mbv_audiobookshelf::AudiobookshelfUser,
    pub(in crate::app) api_key: String,
}

pub(in crate::app) struct AudiobookshelfPendingReplacement {
    pub(in crate::app) candidate: AudiobookshelfValidatedCandidate,
    pub(in crate::app) previous_state: ServiceState,
}

pub(in crate::app) struct AudiobookshelfSetupCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) previous_state: ServiceState,
    pub(in crate::app) result:
        Result<AudiobookshelfValidatedCandidate, mbv_audiobookshelf::AudiobookshelfError>,
}

pub(in crate::app) struct AudiobookshelfStartupReceiver {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) rx: mpsc::Receiver<AudiobookshelfCompletion>,
}

/// The catalog worker's answer: the libraries it read with their podcast and
/// book progress maps, or the failure it hit. The completion type, the
/// catalog load's channel, and the Clients' test seeds all carry this one
/// shape.
pub type AudiobookshelfCatalogOutcome = Result<
    (
        Vec<mbv_audiobookshelf::AudiobookshelfLibrary>,
        std::collections::HashMap<(String, String), mbv_audiobookshelf::AudiobookshelfProgress>,
        std::collections::HashMap<String, mbv_audiobookshelf::AudiobookshelfBookProgress>,
    ),
    mbv_audiobookshelf::AudiobookshelfError,
>;

pub(in crate::app) struct AudiobookshelfCatalogCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) result: AudiobookshelfCatalogOutcome,
}

pub(in crate::app) struct AudiobookshelfCatalogReceiver {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) rx: mpsc::Receiver<AudiobookshelfCatalogCompletion>,
}

/// One finished-state mark worker's completion (standard-media-context-menus
/// design D5): the setup generation it was issued under, the resolved menu
/// targets it covered, the finished flag it wrote, and the request result.
pub(in crate::app) struct AudiobookshelfMarkCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) targets: Vec<AudiobookshelfMenuTarget>,
    pub(in crate::app) finished: bool,
    pub(in crate::app) result: Result<(), mbv_audiobookshelf::AudiobookshelfError>,
}

pub(in crate::app) struct AudiobookshelfMarkReceiver {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) rx: mpsc::Receiver<AudiobookshelfMarkCompletion>,
}

/// Resolves the configured Audiobookshelf setup, loads its Bearer secret,
/// and constructs a client. Shared by the startup paths below and by Home's
/// fetch; the missing-setup and missing-secret error classes match
/// `start_audiobookshelf`'s established precedent (`Protocol` /
/// `Unavailable`).
pub(in crate::app) fn audiobookshelf_client(
    config: &crate::app::config::Config,
) -> Result<(AudiobookshelfClient, String), mbv_audiobookshelf::AudiobookshelfError> {
    let setup = config.audiobookshelf_setup.as_ref().ok_or(
        mbv_audiobookshelf::AudiobookshelfError::from_class(
            mbv_audiobookshelf::AudiobookshelfFailureClass::Protocol,
        ),
    )?;
    let key = load_service_secret(ServiceKind::Audiobookshelf).ok_or(
        mbv_audiobookshelf::AudiobookshelfError::from_class(
            mbv_audiobookshelf::AudiobookshelfFailureClass::Unavailable,
        ),
    )?;
    let client = AudiobookshelfClient::new(&setup.server_url)?;
    Ok((client, key))
}

/// Resolves the configured Audiobookshelf setup and loads its Bearer secret
/// without constructing a client, for call sites that early-return silently
/// on missing setup/credentials rather than surfacing a typed error.
pub(in crate::app) fn audiobookshelf_setup_and_key(
    config: &crate::app::config::Config,
) -> Option<(mbv_config::AudiobookshelfSetup, String)> {
    let setup = config.audiobookshelf_setup.clone()?;
    let key = load_service_secret(ServiceKind::Audiobookshelf)?;
    Some((setup, key))
}

pub(in crate::app) fn start_audiobookshelf_catalog(
    config: crate::app::config::Config,
    generation: SetupGeneration,
) -> AudiobookshelfCatalogReceiver {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = audiobookshelf_client(&config).and_then(|(client, key)| {
            let libraries =
                client.libraries_bounded(&key, AudiobookshelfClient::REQUEST_HARD_BOUND)?;
            let progress =
                client.progress_bounded(&key, AudiobookshelfClient::REQUEST_HARD_BOUND)?;
            let book_progress =
                client.book_progress_bounded(&key, AudiobookshelfClient::REQUEST_HARD_BOUND)?;
            Ok((libraries, progress, book_progress))
        });
        let _ = tx.send(AudiobookshelfCatalogCompletion { generation, result });
    });
    AudiobookshelfCatalogReceiver { generation, rx }
}

/// Mark worker (standard-media-context-menus design D5): one target sends a
/// single `set_finished_bounded` call, more than one sends one batch call.
/// The worker always sends one completion before exiting; the drain
/// generation-gates it.
pub(in crate::app) fn start_audiobookshelf_mark(
    setup: mbv_config::AudiobookshelfSetup,
    api_key: String,
    generation: SetupGeneration,
    targets: Vec<AudiobookshelfMenuTarget>,
    finished: bool,
) -> AudiobookshelfMarkReceiver {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = AudiobookshelfClient::new(&setup.server_url).and_then(|client| {
            if let [target] = targets.as_slice() {
                match target {
                    AudiobookshelfMenuTarget::Episode {
                        library_item_id,
                        episode_id,
                    } => client.set_finished_bounded(
                        &api_key,
                        library_item_id,
                        Some(episode_id),
                        finished,
                        AudiobookshelfClient::REQUEST_HARD_BOUND,
                    ),
                    AudiobookshelfMenuTarget::Book { library_item_id } => client
                        .set_finished_bounded(
                            &api_key,
                            library_item_id,
                            None,
                            finished,
                            AudiobookshelfClient::REQUEST_HARD_BOUND,
                        ),
                }
            } else {
                let updates = targets
                    .iter()
                    .map(|target| match target {
                        AudiobookshelfMenuTarget::Episode {
                            library_item_id,
                            episode_id,
                        } => ProgressFinishedUpdate {
                            library_item_id: library_item_id.clone(),
                            episode_id: Some(episode_id.clone()),
                            is_finished: finished,
                        },
                        AudiobookshelfMenuTarget::Book { library_item_id } => {
                            ProgressFinishedUpdate {
                                library_item_id: library_item_id.clone(),
                                episode_id: None,
                                is_finished: finished,
                            }
                        }
                    })
                    .collect::<Vec<_>>();
                client.batch_set_finished_bounded(
                    &api_key,
                    &updates,
                    AudiobookshelfClient::REQUEST_HARD_BOUND,
                )
            }
        });
        let _ = tx.send(AudiobookshelfMarkCompletion {
            generation,
            targets,
            finished,
            result,
        });
    });
    AudiobookshelfMarkReceiver { generation, rx }
}

pub(in crate::app) fn start_audiobookshelf_shows(
    config: crate::app::config::Config,
    generation: SetupGeneration,
    request: u64,
    library_id: String,
    page: usize,
    tx: mpsc::Sender<crate::app::state::events::LibEvent>,
) {
    const PAGE_LIMIT: usize = 20;
    std::thread::spawn(move || {
        let result = audiobookshelf_client(&config).and_then(|(client, key)| {
            client.podcast_shows_bounded(
                &key,
                &library_id,
                page,
                PAGE_LIMIT,
                AudiobookshelfClient::REQUEST_HARD_BOUND,
            )
        });
        let _ = tx.send(crate::app::state::events::LibEvent::Audiobookshelf(
            AudiobookshelfEvent::ShowsFetched {
                generation,
                request,
                library_id,
                result,
            },
        ));
    });
}

/// Book-shaped sibling of `start_audiobookshelf_shows`: pages a book library's
/// catalog through `books_bounded` and reports `LibEvent::Audiobookshelf(AudiobookshelfEvent::BooksFetched)`.
pub(in crate::app) fn start_audiobookshelf_books(
    config: crate::app::config::Config,
    generation: SetupGeneration,
    request: u64,
    library_id: String,
    page: usize,
    tx: mpsc::Sender<crate::app::state::events::LibEvent>,
) {
    const PAGE_LIMIT: usize = 20;
    std::thread::spawn(move || {
        let result = audiobookshelf_client(&config).and_then(|(client, key)| {
            client.books_bounded(
                &key,
                &library_id,
                page,
                PAGE_LIMIT,
                AudiobookshelfClient::REQUEST_HARD_BOUND,
            )
        });
        let _ = tx.send(crate::app::state::events::LibEvent::Audiobookshelf(
            AudiobookshelfEvent::BooksFetched {
                generation,
                request,
                library_id,
                result,
            },
        ));
    });
}

/// Fetches one podcast library's `/personalized` shelves and reports
/// `LibEvent::Audiobookshelf(AudiobookshelfEvent::ShelfFetched)`. The Podcasts destination's Latest
/// snapshot is built from the `Newest Episodes` shelf in the result.
pub fn start_audiobookshelf_shelves(
    config: crate::app::config::Config,
    generation: SetupGeneration,
    library_id: String,
    tx: mpsc::Sender<crate::app::state::events::LibEvent>,
) {
    std::thread::spawn(move || {
        let result = audiobookshelf_client(&config).and_then(|(client, key)| {
            client.shelves_bounded(&key, &library_id, AudiobookshelfClient::REQUEST_HARD_BOUND)
        });
        let _ = tx.send(crate::app::state::events::LibEvent::Audiobookshelf(
            AudiobookshelfEvent::ShelfFetched {
                generation,
                library_id,
                result,
            },
        ));
    });
}

pub(in crate::app) fn start_audiobookshelf(
    config: crate::app::config::Config,
    generation: SetupGeneration,
    kind: AudiobookshelfCompletionKind,
) -> AudiobookshelfStartupReceiver {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = audiobookshelf_client(&config).and_then(|(client, key)| {
            client.me_bounded(&key, AudiobookshelfClient::REQUEST_HARD_BOUND)
        });
        let _ = tx.send(AudiobookshelfCompletion {
            generation,
            kind,
            result,
        });
    });
    AudiobookshelfStartupReceiver { generation, rx }
}

/// The answer of an Audiobookshelf setup Test (the Service page's Test
/// button): the typed values checked against the Service with nothing saved.
/// The worker always sends one completion before exiting.
#[derive(Debug)]
pub struct AudiobookshelfSetupTestCompletion {
    pub(in crate::app) result: Result<(), mbv_audiobookshelf::AudiobookshelfError>,
}

pub(in crate::app) fn start_audiobookshelf_setup_test(
    server_url: String,
    api_key: String,
) -> mpsc::Receiver<AudiobookshelfSetupTestCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = mbv_audiobookshelf::AudiobookshelfClient::validate_setup_bounded(
            &server_url,
            &api_key,
            mbv_audiobookshelf::AudiobookshelfClient::REQUEST_HARD_BOUND,
        )
        .map(|candidate| {
            drop(candidate);
        });
        let _ = tx.send(AudiobookshelfSetupTestCompletion { result });
    });
    rx
}

pub(in crate::app) fn start_audiobookshelf_setup(
    server_url: String,
    api_key: String,
    generation: SetupGeneration,
    previous_state: ServiceState,
) -> mpsc::Receiver<AudiobookshelfSetupCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = mbv_audiobookshelf::AudiobookshelfClient::validate_setup_bounded(
            &server_url,
            &api_key,
            mbv_audiobookshelf::AudiobookshelfClient::REQUEST_HARD_BOUND,
        )
        .map(|candidate| {
            let (setup, user, api_key) = candidate.into_parts();
            AudiobookshelfValidatedCandidate {
                setup,
                user,
                api_key,
            }
        });
        let _ = tx.send(AudiobookshelfSetupCompletion {
            generation,
            previous_state,
            result,
        });
    });
    rx
}

pub(in crate::app) fn audiobookshelf_initial_state(
    configured: bool,
    credential_present: bool,
) -> ServiceState {
    match (configured, credential_present) {
        (false, _) => ServiceState::NotConfigured,
        (true, true) => ServiceState::Connecting,
        (true, false) => ServiceState::NeedsAuthentication,
    }
}

pub(in crate::app) fn classify_audiobookshelf_failure(
    error: &mbv_audiobookshelf::AudiobookshelfError,
) -> ServiceState {
    match error.class {
        mbv_audiobookshelf::AudiobookshelfFailureClass::AuthenticationRejected => {
            ServiceState::NeedsAuthentication
        }
        mbv_audiobookshelf::AudiobookshelfFailureClass::Connectivity
        | mbv_audiobookshelf::AudiobookshelfFailureClass::Server
        | mbv_audiobookshelf::AudiobookshelfFailureClass::Protocol
        | mbv_audiobookshelf::AudiobookshelfFailureClass::MalformedResponse
        | mbv_audiobookshelf::AudiobookshelfFailureClass::Unavailable
        | mbv_audiobookshelf::AudiobookshelfFailureClass::Persistence => ServiceState::Unavailable,
    }
}
