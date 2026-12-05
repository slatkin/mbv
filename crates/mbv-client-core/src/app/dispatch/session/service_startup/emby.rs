use mbv_config::{EmbySetup, load_service_secret};
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_emby::EmbyClient;
use mbv_emby::{EmbyFailure, EmbyFailureClass};
use mbv_queue::ServiceKind;
use std::sync::mpsc;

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
        let result = authenticate_saved(&config).map_err(mbv_emby::EmbyError::from);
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
    let (setup, token) = saved_setup_and_token(&config)?;
    EmbyClient::new(config).authenticate_service_setup_bounded(
        token,
        &setup,
        EmbyClient::AUTHENTICATE_HARD_BOUND,
    )?;
    Ok(())
}

/// The provider identity the commit guard compares: the server and the user
/// record, not the whole record — the username is the server's own display
/// name, which an admin rename may change without the identity changing.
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
        let result = authenticate_saved(&config);
        let _ = tx.send(Completion { generation, result });
    });
    StartupReceiver { generation, rx }
}

/// The worker that reads the saved account's display name for a launch that
/// attached with a cached Emby client. That launch marks Emby Ready from the
/// saved credential and runs no startup worker, so nothing else asks the server
/// for the name the settings page's username field shows.
pub(in crate::app) struct AccountNameReceiver {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) rx: mpsc::Receiver<Option<String>>,
}

/// Read the account name the server gives for the saved user ID. The worker
/// sends `None` when the setup, the credential, or the request fails.
pub(in crate::app) fn start_account_name(
    config: crate::app::config::Config,
    generation: SetupGeneration,
) -> AccountNameReceiver {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let name = saved_setup_and_token(&config)
            .ok()
            .and_then(|(setup, token)| {
                EmbyClient::new(config)
                    .authenticate_service_setup_bounded(
                        token,
                        &setup,
                        EmbyClient::AUTHENTICATE_HARD_BOUND,
                    )
                    .ok()
            })
            .map(|client| client.config.username)
            .filter(|name| !name.is_empty());
        let _ = tx.send(name);
    });
    AccountNameReceiver { generation, rx }
}

pub(in crate::app) fn initial_state(configured: bool, credential_present: bool) -> ServiceState {
    match (configured, credential_present) {
        (false, _) => ServiceState::NotConfigured,
        (true, true) => ServiceState::Connecting,
        (true, false) => ServiceState::NeedsAuthentication,
    }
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

/// The committed Emby setup and its saved credential.
fn saved_setup_and_token(
    config: &crate::app::config::Config,
) -> Result<(EmbySetup, String), EmbyFailure> {
    let setup = config
        .emby_setup
        .clone()
        .ok_or_else(|| EmbyFailure::unavailable("missing Emby Service setup"))?;
    let token = load_service_secret(ServiceKind::Emby)
        .ok_or_else(|| EmbyFailure::unavailable("missing Emby Service credential"))?;
    Ok((setup, token))
}

fn authenticate_saved(config: &crate::app::config::Config) -> Result<Startup, EmbyFailure> {
    let (setup, token) = saved_setup_and_token(config)?;
    authenticate(config.clone(), setup, token)
}

fn authenticate(
    config: crate::app::config::Config,
    mut setup: EmbySetup,
    token: String,
) -> Result<Startup, EmbyFailure> {
    let client = EmbyClient::new(config);
    let client = client.authenticate_service_setup_bounded(
        token,
        &setup,
        EmbyClient::AUTHENTICATE_HARD_BOUND,
    )?;
    // The account name is never stored. The server gives it for the saved
    // user ID, and the setup carries it for the settings page's username
    // field, on every path that validates the saved credential.
    if !client.config.username.is_empty() {
        setup.username.clone_from(&client.config.username);
    }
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
}
