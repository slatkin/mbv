use crate::app::AudiobookshelfEvent;
use crate::app::dispatch::session::snapcast_setup_input::SnapcastSetupInput;
use mbv_audiobookshelf::{AudiobookshelfClient, ProgressFinishedUpdate};
use mbv_config::{EmbySetup, Service, load_service_secret};
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_emby::EmbyClient;
use mbv_emby::{EmbyFailure, EmbyFailureClass};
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

/// The validated Snapserver endpoint of a successful Snapcast setup
/// validation (`add-snapcast-service`, design D3/D7): the worker validated
/// exactly this host, port, and TLS, so the completion carries them for the
/// save and the worker start.
#[derive(Debug)]
pub struct SnapcastValidatedCandidate {
    pub(in crate::app) host: String,
    pub(in crate::app) port: u16,
    pub(in crate::app) tls: Option<mbv_config::SnapcastTls>,
}

#[derive(Debug)]
pub struct SnapcastSetupCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) previous_state: ServiceState,
    pub(in crate::app) result: Result<SnapcastValidatedCandidate, mbv_snapcast::SnapcastError>,
}

/// Snapcast setup validation off the core thread (spec `snapcast-service`):
/// one-shot connect and RPC-version check through `mbv_snapcast::validate`,
/// no reconnect. The worker always sends one completion before exiting; the
/// drain generation-gates it.
/// The answer of a Snapcast setup Test (the Service page's Test button): the
/// typed values checked against the Snapserver with nothing saved. The
/// worker always sends one completion before exiting.
#[derive(Debug)]
pub struct SnapcastSetupTestCompletion {
    pub(in crate::app) result: Result<(), mbv_snapcast::SnapcastError>,
}

pub(in crate::app) fn start_snapcast_setup_test(
    input: SnapcastSetupInput,
) -> mpsc::Receiver<SnapcastSetupTestCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = mbv_snapcast::validate(&input.endpoint());
        let _ = tx.send(SnapcastSetupTestCompletion { result });
    });
    rx
}

pub(in crate::app) fn start_snapcast_validation(
    input: SnapcastSetupInput,
    generation: SetupGeneration,
    previous_state: ServiceState,
) -> mpsc::Receiver<SnapcastSetupCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result =
            mbv_snapcast::validate(&input.endpoint()).map(|()| SnapcastValidatedCandidate {
                host: input.host,
                port: input.port,
                tls: input.tls,
            });
        let _ = tx.send(SnapcastSetupCompletion {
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

#[derive(Debug)]
pub struct Completion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) result: Result<Startup, EmbyFailure>,
}

#[derive(Debug)]
pub(in crate::app) struct Startup {
    pub(in crate::app) client: EmbyClient,
    pub(in crate::app) bootstrap: mbv_emby::EmbyBootstrap,
    pub(in crate::app) setup: EmbySetup,
}

#[derive(Debug)]
pub struct SetupCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) previous_state: ServiceState,
    pub(in crate::app) result: Result<Startup, mbv_emby::EmbyError>,
}

/// The answer of an Emby setup Test (the Service page's Test button): the
/// typed values checked against the Service with nothing saved. The worker
/// always sends one completion before exiting.
#[derive(Debug)]
pub struct EmbySetupTestCompletion {
    pub(in crate::app) result: Result<(), mbv_emby::EmbyError>,
}

pub(in crate::app) fn start_emby_setup_test(
    config: crate::app::config::Config,
    server_url: String,
    username: String,
    password: String,
) -> mpsc::Receiver<EmbySetupTestCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = EmbyClient::new(config)
            .exchange_credentials_bounded(
                &server_url,
                &username,
                &password,
                EmbyClient::AUTHENTICATE_HARD_BOUND,
            )
            .map(|exchange| {
                drop(exchange);
            });
        let _ = tx.send(EmbySetupTestCompletion { result });
    });
    rx
}

pub(in crate::app) fn start_setup(
    config: crate::app::config::Config,
    server_url: String,
    username: String,
    password: String,
    generation: SetupGeneration,
    previous_state: ServiceState,
) -> mpsc::Receiver<SetupCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| {
            let probe = EmbyClient::new(config.clone());
            let exchange = probe.exchange_credentials_bounded(
                &server_url,
                &username,
                &password,
                EmbyClient::AUTHENTICATE_HARD_BOUND,
            )?;
            let setup = EmbySetup::new(&exchange.server_url, &exchange.user_id)
                .with_username(&exchange.username);
            let mut client = EmbyClient::new(config);
            client.apply_credential_exchange(&exchange);
            let bootstrap =
                client.load_startup_data_bounded(EmbyClient::AUTHENTICATE_HARD_BOUND)?;
            Ok(Startup {
                client,
                bootstrap,
                setup,
            })
        })();
        let _ = tx.send(SetupCompletion {
            generation,
            previous_state,
            result,
        });
    });
    rx
}

/// The provider identity the commit guard compares: the server and the user
/// record, not the whole record — the username is the server's own display
/// name, which an admin rename may change without the identity changing.
/// The Emby setup worker an empty password field arms (change
/// `per-source-settings-pages`): the saved credential is the secret the user
/// kept, so the worker validates it against the committed setup instead of
/// exchanging a fresh password, and reports what a typed save reports. It
/// saves nothing: the completion arm decides, as a typed save's does.
pub(in crate::app) fn start_saved_credential_setup(
    config: crate::app::config::Config,
    generation: SetupGeneration,
    previous_state: ServiceState,
) -> mpsc::Receiver<SetupCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = config
            .emby_setup
            .as_ref()
            .ok_or_else(|| EmbyFailure::unavailable("missing Emby Service setup"))
            .and_then(|setup| {
                load_service_secret(ServiceKind::Emby)
                    .ok_or_else(|| EmbyFailure::unavailable("missing Emby Service credential"))
                    .and_then(|token| authenticate(config.clone(), setup.clone(), token))
            })
            .map_err(mbv_emby::EmbyError::from);
        let _ = tx.send(SetupCompletion {
            generation,
            previous_state,
            result,
        });
    });
    rx
}

/// The Emby setup Test an empty password field arms (change
/// `per-source-settings-pages`): the saved credential is checked against the
/// committed setup with nothing saved, as a typed Test checks the typed
/// values. The result lands in the form's success or error line.
pub(in crate::app) fn start_emby_saved_credential_test(
    config: crate::app::config::Config,
) -> mpsc::Receiver<EmbySetupTestCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = check_saved_emby_credential(config).map_err(mbv_emby::EmbyError::from);
        let _ = tx.send(EmbySetupTestCompletion { result });
    });
    rx
}

/// Validate the saved Emby credential against the committed setup, with
/// nothing saved.
fn check_saved_emby_credential(config: crate::app::config::Config) -> Result<(), EmbyFailure> {
    let setup = config
        .emby_setup
        .clone()
        .ok_or_else(|| EmbyFailure::unavailable("missing Emby Service setup"))?;
    let token = load_service_secret(ServiceKind::Emby)
        .ok_or_else(|| EmbyFailure::unavailable("missing Emby Service credential"))?;
    EmbyClient::new(config).authenticate_service_setup_bounded(
        token,
        &setup,
        EmbyClient::AUTHENTICATE_HARD_BOUND,
    )?;
    Ok(())
}

pub(in crate::app) fn setup_identity_allows_commit(
    existing: Option<&EmbySetup>,
    candidate: &EmbySetup,
) -> bool {
    existing.is_none_or(|existing| {
        existing.server_url == candidate.server_url && existing.user_id == candidate.user_id
    })
}

pub(in crate::app) struct StartupReceiver {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) rx: mpsc::Receiver<Completion>,
}

pub(in crate::app) fn start(
    config: crate::app::config::Config,
    generation: SetupGeneration,
) -> StartupReceiver {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = config
            .emby_setup
            .as_ref()
            .ok_or_else(|| EmbyFailure::unavailable("missing Emby Service setup"))
            .and_then(|setup| {
                load_service_secret(ServiceKind::Emby)
                    .ok_or_else(|| EmbyFailure::unavailable("missing Emby Service credential"))
                    .and_then(|token| authenticate(config.clone(), setup.clone(), token))
            });
        let _ = tx.send(Completion { generation, result });
    });
    StartupReceiver { generation, rx }
}

pub(in crate::app) fn initial_state(configured: bool, credential_present: bool) -> ServiceState {
    match (configured, credential_present) {
        (false, _) => ServiceState::NotConfigured,
        (true, true) => ServiceState::Connecting,
        (true, false) => ServiceState::NeedsAuthentication,
    }
}

/// Initial routing uses only validated setup, the `[services]` flags, and local
/// feed subscriptions (change `per-source-settings-pages`, design D4; spec
/// `gui-settings-screen` *The screen opens at Services when nothing is set
/// up*). A configured Remote Service the user turned off asks for nothing, and
/// a disabled Feeds Service asks for nothing whatever subscriptions it still
/// holds, so the screen opens at the Services group's first page. Legacy `[server]` data is
/// intentionally not consulted.
pub(in crate::app) fn should_open_services(config: &crate::app::config::Config) -> bool {
    let remote_enabled = (config.emby_setup.is_some() && config.service_enabled(Service::Emby))
        || (config.audiobookshelf_setup.is_some()
            && config.service_enabled(Service::Audiobookshelf));
    !remote_enabled && (!config.service_enabled(Service::Feeds) || config.feeds.is_empty())
}

pub(in crate::app) fn startup_status(state: ServiceState) -> &'static str {
    match state {
        ServiceState::NotConfigured => {
            "Emby is not configured; local and feed playback remain available"
        }
        ServiceState::Connecting => {
            "Emby is initializing; local and feed playback remain available"
        }
        // A disabled Service starts nothing, so it reports the choice rather
        // than a failure (change `per-source-settings-pages`, design D3).
        ServiceState::Disabled => "Emby is disabled; local and feed playback remain available",
        ServiceState::Ready => "Emby is ready",
        ServiceState::NeedsAuthentication => {
            "Emby needs authentication; local and feed playback remain available"
        }
        ServiceState::Unavailable => {
            "Emby is unavailable; local and feed playback remain available"
        }
    }
}

fn authenticate(
    config: crate::app::config::Config,
    setup: EmbySetup,
    token: String,
) -> Result<Startup, EmbyFailure> {
    let client = EmbyClient::new(config);
    let client = client.authenticate_service_setup_bounded(
        token,
        &setup,
        EmbyClient::AUTHENTICATE_HARD_BOUND,
    )?;
    let bootstrap = client.load_startup_data_bounded(EmbyClient::AUTHENTICATE_HARD_BOUND)?;
    Ok(Startup {
        client,
        bootstrap,
        setup,
    })
}

pub(in crate::app) fn classify_failure(error: &EmbyFailure) -> ServiceState {
    match error.class {
        EmbyFailureClass::AuthenticationRejected => ServiceState::NeedsAuthentication,
        EmbyFailureClass::Unavailable => ServiceState::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[test]
    fn classifies_typed_auth_and_connectivity_failures() {
        assert_eq!(
            classify_failure(&EmbyFailure {
                class: EmbyFailureClass::AuthenticationRejected,
                message: "HTTP 401 unauthorized".into(),
            }),
            ServiceState::NeedsAuthentication
        );
        assert_eq!(
            classify_failure(&EmbyFailure::unavailable("timed out after 5s")),
            ServiceState::Unavailable
        );
    }

    #[test]
    fn configured_credentials_start_connecting() {
        assert_eq!(initial_state(true, true), ServiceState::Connecting);
        assert_eq!(
            initial_state(true, false),
            ServiceState::NeedsAuthentication
        );
    }

    #[test]
    fn empty_setup_is_the_only_initial_services_route() {
        let mut config = crate::app::config::Config::default();
        assert!(should_open_services(&config));

        config.server_url = "https://legacy.example.test".into();
        assert!(should_open_services(&config));

        config.feeds.push(mbv_config::FeedSubscription {
            name: "News".into(),
            url: "https://example.test/feed".into(),
            kind: mbv_queue::FeedKind::Audio,
        });
        assert!(!should_open_services(&config));

        config.feeds.clear();
        config.emby_setup = Some(EmbySetup::new("https://emby.example.test", "user-id"));
        assert!(!should_open_services(&config));
    }

    /// A configuration with `service`'s Remote setup present and its flag set
    /// to `enabled`: the state the Service page's Enable toggle leaves behind.
    fn configured_remote(service: Service, enabled: bool) -> crate::app::config::Config {
        let mut config = crate::app::config::Config::default();
        match service {
            Service::Emby => {
                config.emby_setup = Some(EmbySetup::new("https://emby.example.test", "user-id"));
            }
            Service::Audiobookshelf => {
                config.audiobookshelf_setup = Some(mbv_config::AudiobookshelfSetup::new(
                    "https://abs.example.test",
                ));
            }
            Service::Feeds | Service::Snapcast => {}
        }
        config.set_service_enabled(service, enabled);
        config
    }

    /// Contract (spec `gui-settings-screen` *The screen opens at Services when
    /// nothing is set up*, change `per-source-settings-pages` row 7.1): the rule
    /// keys on enabled Services, so a configured Remote Service the user turned
    /// off still opens the screen at the Services group's first page, and one left on keeps it closed.
    /// One `#[case]` per Service and flag.
    #[rstest]
    #[case::emby_disabled(Service::Emby, false, true)]
    #[case::emby_enabled(Service::Emby, true, false)]
    #[case::audiobookshelf_disabled(Service::Audiobookshelf, false, true)]
    #[case::audiobookshelf_enabled(Service::Audiobookshelf, true, false)]
    fn a_remote_service_counts_once_it_is_enabled(
        #[case] service: Service,
        #[case] enabled: bool,
        #[case] opens: bool,
    ) {
        assert_eq!(
            should_open_services(&configured_remote(service, enabled)),
            opens
        );
    }

    /// Contract (spec `gui-settings-screen` *The screen opens at Services when
    /// nothing is set up*, change `per-source-settings-pages` row 7.1): an
    /// enabled Feeds Service with subscriptions keeps the closed screen, and a
    /// disabled one opens it at the Services group's first page whatever subscriptions remain.
    #[test]
    fn feeds_counts_only_while_it_is_enabled_and_has_subscriptions() {
        let mut config = crate::app::config::Config::default();
        config.feeds.push(mbv_config::FeedSubscription {
            name: "News".into(),
            url: "https://example.test/feed".into(),
            kind: mbv_queue::FeedKind::Audio,
        });
        assert!(!should_open_services(&config));

        config.set_service_enabled(Service::Feeds, false);
        assert!(should_open_services(&config));
    }
}
