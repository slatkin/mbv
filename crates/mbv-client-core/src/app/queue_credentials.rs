//! The Queue credentials a Client attaches to a queue edit (design D7 of
//! `mbvd-queue-credentials`).
//!
//! Packaged `mbvd` holds no Service setup of its own. It plays a Service item
//! with the credential that arrives with the queue edit, so the Client sends
//! one credential for each Service kind among the added items. A credential
//! holds the setup the user saved and the secret beside it. The Client sends
//! only the secret that each Service accepts per request: an Emby access
//! token, an Audiobookshelf API key, and for Subsonic one token and salt pair.
//! A password never goes on the wire (spec `packaged-queue-credentials`,
//! *The Client never sends a password*).

use mbv_config::{AudiobookshelfSetup, EmbySetup, SubsonicSetup};
use mbv_ctrl::{QueueCredential, ServiceSecret};
use mbv_queue::{QueueItem, ServiceKind};

use super::App;

#[cfg(test)]
mod tests;

/// One Service setup with the Service secret that authenticates it.
type SetupAndSecret<T> = (T, String);

/// The Service setups and Service secrets of the Client, one entry for each
/// kind that holds both. A kind with no setup or no secret is `None`, and
/// gives no credential: the Player owner's reason then names that kind.
#[derive(Default)]
struct ServiceCredentials {
    emby: Option<SetupAndSecret<EmbySetup>>,
    audiobookshelf: Option<SetupAndSecret<AudiobookshelfSetup>>,
    subsonic: Option<SetupAndSecret<SubsonicSetup>>,
}

impl App {
    /// The Queue credentials that one queue edit carries: one credential for
    /// each Service kind among `items` that holds a setup and a secret
    /// (design D7 of `mbvd-queue-credentials`). The edit carries them to a
    /// Player owner only when that owner advertised the capability.
    ///
    /// # Panics
    ///
    /// Panics if the configuration lock is poisoned: an earlier holder
    /// panicked while it held the lock.
    pub fn queue_credentials_for(&self, items: &[QueueItem]) -> Vec<QueueCredential> {
        let sources = self.service_credentials();
        queue_credentials_for(items, &sources)
    }

    /// The setup and the secret of each Service kind, read where the Client
    /// reads them: the saved setup of its configuration, and the Service
    /// secret through its `mbv-config` loader. The configuration lock is
    /// released before any file is read.
    fn service_credentials(&self) -> ServiceCredentials {
        let (emby, audiobookshelf, subsonic) = {
            let config = self.config.lock().unwrap();
            (
                config.emby_setup.clone(),
                config.audiobookshelf_setup.clone(),
                config.subsonic_setup.clone(),
            )
        };
        ServiceCredentials {
            emby: with_secret(emby, ServiceKind::Emby),
            audiobookshelf: with_secret(audiobookshelf, ServiceKind::Audiobookshelf),
            subsonic: with_secret(subsonic, ServiceKind::Subsonic),
        }
    }
}

/// The setup with its Service secret, or `None` when either one is missing.
fn with_secret<T>(setup: Option<T>, kind: ServiceKind) -> Option<SetupAndSecret<T>> {
    let setup = setup?;
    let secret = mbv_config::load_service_secret(kind)?;
    Some((setup, secret))
}

/// One Queue credential for each Service kind among `items` that `sources`
/// holds, in the fixed order Emby, Audiobookshelf, Subsonic (design D7).
fn queue_credentials_for(
    items: &[QueueItem],
    sources: &ServiceCredentials,
) -> Vec<QueueCredential> {
    [
        ServiceKind::Emby,
        ServiceKind::Audiobookshelf,
        ServiceKind::Subsonic,
    ]
    .into_iter()
    .filter(|kind| items.iter().any(|item| service_kind(item) == Some(*kind)))
    .filter_map(|kind| credential_for(kind, sources))
    .collect()
}

/// The Queue credential of one Service kind, built from its setup and secret.
/// A kind that holds no setup or no secret gives `None`.
fn credential_for(kind: ServiceKind, sources: &ServiceCredentials) -> Option<QueueCredential> {
    match kind {
        ServiceKind::Emby => {
            let (setup, token) = sources.emby.as_ref()?;
            Some(QueueCredential::Emby {
                server_url: setup.server_url.clone(),
                user_id: setup.user_id.clone(),
                token: ServiceSecret::from(token.clone()),
            })
        }
        ServiceKind::Audiobookshelf => {
            let (setup, api_key) = sources.audiobookshelf.as_ref()?;
            Some(QueueCredential::Audiobookshelf {
                server_url: setup.server_url.clone(),
                api_key: ServiceSecret::from(api_key.clone()),
            })
        }
        ServiceKind::Subsonic => {
            // One fixed token and salt pair, made here from the password: the
            // password itself stays in this process (spec
            // `packaged-queue-credentials`, *The Client never sends a
            // password*).
            let (setup, password) = sources.subsonic.as_ref()?;
            let salt = mbv_subsonic::salt();
            let token = mbv_subsonic::token(password, &salt);
            Some(QueueCredential::Subsonic {
                server_url: setup.server_url.clone(),
                username: setup.username.clone(),
                token: ServiceSecret::from(token),
                salt: ServiceSecret::from(salt),
            })
        }
    }
}

/// The Service kind a queue item needs, or `None` for an item that no Remote
/// Service credential authenticates: a Feed entry or a Twitch URL.
fn service_kind(item: &QueueItem) -> Option<ServiceKind> {
    match item {
        QueueItem::Emby(_) => Some(ServiceKind::Emby),
        QueueItem::Audiobookshelf(_) => Some(ServiceKind::Audiobookshelf),
        QueueItem::Subsonic(_) => Some(ServiceKind::Subsonic),
        QueueItem::Feed(_) | QueueItem::Twitch(_) => None,
    }
}
