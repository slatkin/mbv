//! The Queue credentials a Client attaches to a queue edit (design D7 of
//! `mbvd-queue-credentials`).
//!
//! Packaged `mbvd` holds its own Emby setup, so it plays an Emby item without
//! a credential from the edit. For the other Service kinds it holds no setup:
//! it plays them with the credential that arrives with the queue edit, so the
//! Client sends one credential for each of those kinds among the added items.
//! A credential holds the setup the user saved and the secret beside it. The
//! Client sends only the secret that each Service accepts per request: an
//! Audiobookshelf API key, and for Subsonic one token and salt pair. A
//! password never goes on the wire, and no Emby credential is sent at all
//! (spec `packaged-queue-credentials`, *The Client never sends a password*).

use mbv_config::{AudiobookshelfSetup, SubsonicSetup};
use mbv_ctrl::{QueueCredential, ServiceSecret};
use mbv_queue::{QueueItem, ServiceKind};
use mbv_remote_player::QueueOp;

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
    audiobookshelf: Option<SetupAndSecret<AudiobookshelfSetup>>,
    subsonic: Option<SetupAndSecret<SubsonicSetup>>,
}

impl App {
    /// Fill the Queue credentials of a Replace or an Append: one credential
    /// for each Service kind among its items that holds a setup and a secret
    /// (design D7 of `mbvd-queue-credentials`). `App::queue_op` calls it only
    /// for an owner that advertised the capability, so an edit to any other
    /// owner reads no Service secret. Every other operation carries no
    /// credential.
    ///
    /// # Panics
    ///
    /// Panics if the configuration lock is poisoned: an earlier holder
    /// panicked while it held the lock.
    pub(in crate::app) fn attach_queue_credentials(&self, operation: &mut QueueOp) {
        match operation {
            QueueOp::Replace {
                items, credentials, ..
            } => *credentials = self.queue_credentials_for(items.iter().map(|slot| &slot.item)),
            QueueOp::Append {
                items, credentials, ..
            } => *credentials = self.queue_credentials_for(items.iter()),
            QueueOp::RemoveSlot { .. }
            | QueueOp::RemoveSlots { .. }
            | QueueOp::MoveSlot { .. }
            | QueueOp::MoveSlots { .. }
            | QueueOp::PlaySlot { .. }
            | QueueOp::PlayQueue { .. }
            | QueueOp::Clear
            | QueueOp::SourceUpdate { .. }
            | QueueOp::Refresh
            | QueueOp::ApplyProgress { .. } => {}
        }
    }

    /// The Queue credentials for the Service kinds among `items`. Only the
    /// secrets of those kinds are read.
    pub(in crate::app) fn queue_credentials_for<'a>(
        &self,
        items: impl IntoIterator<Item = &'a QueueItem>,
    ) -> Vec<QueueCredential> {
        let kinds = service_kinds(items);
        let sources = self.service_credentials(&kinds);
        credentials_for(&kinds, &sources)
    }

    /// The setup and the secret of each Service kind in `kinds`, read where
    /// the Client reads them: the saved setup of its configuration, and the
    /// Service secret through its `mbv-config` loader. The configuration lock
    /// is released before any file is read.
    fn service_credentials(&self, kinds: &[ServiceKind]) -> ServiceCredentials {
        let (audiobookshelf, subsonic) = {
            let config = self.config.lock().unwrap();
            (
                config.audiobookshelf_setup.clone(),
                config.subsonic_setup.clone(),
            )
        };
        ServiceCredentials {
            audiobookshelf: with_secret(audiobookshelf, ServiceKind::Audiobookshelf, kinds),
            subsonic: with_secret(subsonic, ServiceKind::Subsonic, kinds),
        }
    }
}

/// The setup with its Service secret, or `None` when `kinds` does not name
/// `kind` or when either one is missing.
fn with_secret<T>(
    setup: Option<T>,
    kind: ServiceKind,
    kinds: &[ServiceKind],
) -> Option<SetupAndSecret<T>> {
    if !kinds.contains(&kind) {
        return None;
    }
    let setup = setup?;
    let secret = mbv_config::load_service_secret(kind)?;
    Some((setup, secret))
}

/// The Service kinds among `items` that take a Queue credential, in the fixed
/// order Audiobookshelf, Subsonic (design D7). Emby is skipped: the Client
/// sends no Emby credential (design D8 of `mbvd-emby-stored-setup`), because
/// packaged `mbvd` plays Emby with the setup it holds.
fn service_kinds<'a>(items: impl IntoIterator<Item = &'a QueueItem>) -> Vec<ServiceKind> {
    let mut present = Vec::new();
    for kind in items
        .into_iter()
        .filter_map(QueueItem::service_kind)
        .filter(|kind| *kind != ServiceKind::Emby)
    {
        if !present.contains(&kind) {
            present.push(kind);
        }
    }
    ServiceKind::ALL
        .into_iter()
        .filter(|kind| present.contains(kind))
        .collect()
}

/// One Queue credential for each kind in `kinds` that `sources` holds.
fn credentials_for(kinds: &[ServiceKind], sources: &ServiceCredentials) -> Vec<QueueCredential> {
    kinds
        .iter()
        .filter_map(|kind| credential_for(*kind, sources))
        .collect()
}
/// The Queue credential of one Service kind, built from its setup and secret.
/// A kind that holds no setup or no secret gives `None`.
fn credential_for(kind: ServiceKind, sources: &ServiceCredentials) -> Option<QueueCredential> {
    match kind {
        // Emby takes no credential from the edit (design D8 of
        // `mbvd-emby-stored-setup`). Filesystem needs none either: the item
        // carries the share URL another machine serves, or the path the owner
        // reads itself (`add-filesystem-service` design D2, D6).
        ServiceKind::Emby | ServiceKind::Filesystem => None,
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
