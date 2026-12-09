//! The Queue credentials the packaged owner holds for its queue (change
//! `mbvd-queue-credentials`, design D2, D3).
//!
//! A Queue credential arrives on a queue edit. The packaged owner holds at most
//! one credential for each Service kind, in memory only, and drops a credential
//! with the last slot of its kind. The store is never part of the queue state,
//! a broadcast, or a persisted value, and a rejection reason names identity
//! fields only (design D9).

use mbv_core::service_runtime::SetupGeneration;
use mbv_ctrl::QueueCredential;
use mbv_queue::{PlaybackQueue, QueueItem, ServiceKind};

/// The Queue credentials the owner holds, at most one for each Service kind.
/// It is always empty on `DaemonRole::Local`, which reads Service credentials
/// from its own storage.
#[derive(Clone, Default)]
pub(crate) struct QueueCredentials {
    held: Vec<QueueCredential>,
}

impl QueueCredentials {
    /// Replace the held credential of its kind with `credential`. A kind holds
    /// at most one credential.
    pub(crate) fn install(&mut self, credential: QueueCredential) {
        self.remove(credential.kind());
        self.held.push(credential);
    }

    /// The reason a queue edit with `candidate` is rejected, or `None` when the
    /// queue holds no credential of its kind or `candidate` belongs to the same
    /// account (design D2): the server URL, and the user id, the user name, or
    /// the API key, as that kind's identity defines them. The reason names
    /// identity fields only, never a secret (design D9).
    pub(crate) fn identity_conflict(&self, candidate: &QueueCredential) -> Option<String> {
        let held = self.get(candidate.kind())?;
        (!same_identity(held, candidate)).then(|| identity_conflict_reason(held))
    }

    /// The credential the queue holds for `kind`.
    pub(crate) fn get(&self, kind: ServiceKind) -> Option<&QueueCredential> {
        self.held
            .iter()
            .find(|credential| credential.kind() == kind)
    }

    /// Whether the queue holds a credential for `kind`.
    pub(crate) fn holds(&self, kind: ServiceKind) -> bool {
        self.get(kind).is_some()
    }

    /// Install `candidate` as the whole held set, and return the kinds whose
    /// held credential changed: one that arrived, one that left, and one whose
    /// secret was refreshed at the same account.
    pub(crate) fn adopt(&mut self, candidate: Self) -> Vec<ServiceKind> {
        let changed: Vec<ServiceKind> = ServiceKind::ALL
            .into_iter()
            .filter(|kind| self.get(*kind) != candidate.get(*kind))
            .collect();
        *self = candidate;
        changed
    }

    /// Drop the credential of `kind`, if the queue holds one.
    pub(crate) fn remove(&mut self, kind: ServiceKind) -> Option<QueueCredential> {
        let index = self
            .held
            .iter()
            .position(|credential| credential.kind() == kind)?;
        Some(self.held.remove(index))
    }

    /// The reason a queue edit is rejected because it adds an item of `kind`
    /// and neither the queue nor the edit holds a credential for it.
    fn missing_reason(kind: ServiceKind) -> String {
        format!(
            "no {} credential; an edit that adds a {} item must carry one",
            kind.display_name(),
            kind.display_name()
        )
    }
}

/// The Service runtime work one queue edit leaves for the event loop (design
/// D3 step 5): the kinds whose held credential changed, and the generation the
/// last install of each kind used.
#[derive(Default)]
pub(crate) struct ServiceRuntimes {
    changed: Vec<ServiceKind>,
    generations: Vec<(ServiceKind, SetupGeneration)>,
}

impl ServiceRuntimes {
    /// Record that the runtime of `kind` follows a changed credential set.
    pub(crate) fn mark(&mut self, kind: ServiceKind) {
        if !self.changed.contains(&kind) {
            self.changed.push(kind);
        }
    }

    /// The kinds marked since the last call, in Service-kind order.
    pub(crate) fn take(&mut self) -> Vec<ServiceKind> {
        let changed = std::mem::take(&mut self.changed);
        ServiceKind::ALL
            .into_iter()
            .filter(|kind| changed.contains(kind))
            .collect()
    }

    /// The generation the next install of `kind` uses: one past the last one
    /// this owner handed out and one past the live runtime's own, so work
    /// started by an earlier credential never reaches the new runtime (design
    /// D5, D5a).
    pub(crate) fn next_generation(
        &mut self,
        kind: ServiceKind,
        live: Option<SetupGeneration>,
    ) -> SetupGeneration {
        let used = self
            .generations
            .iter()
            .find(|(recorded, _)| *recorded == kind)
            .map(|(_, generation)| *generation);
        let base = match (used, live) {
            (Some(used), Some(live)) => SetupGeneration::new(used.value().max(live.value())),
            (Some(used), None) => used,
            (None, Some(live)) => live,
            (None, None) => SetupGeneration::default(),
        };
        let next = base.next();
        self.generations.retain(|(recorded, _)| *recorded != kind);
        self.generations.push((kind, next));
        next
    }
}

/// Drop every credential whose kind has no slot left in `queue`, and record
/// each dropped kind so its runtime goes too (design D3). Called after every
/// packaged queue mutation, through the event loop's runtime apply.
pub(crate) fn prune_credentials_to_queue(
    queue: &PlaybackQueue,
    credentials: &mut QueueCredentials,
    runtimes: &mut ServiceRuntimes,
) {
    for kind in ServiceKind::ALL {
        let present = queue
            .slots()
            .iter()
            .any(|slot| slot.item.service_kind() == Some(kind));
        if !present && credentials.remove(kind).is_some() {
            runtimes.mark(kind);
        }
    }
}

/// Whether two credentials of one kind belong to the same account (design D2).
fn same_identity(held: &QueueCredential, candidate: &QueueCredential) -> bool {
    match (held, candidate) {
        (
            QueueCredential::Emby {
                server_url: held_server,
                user_id: held_user,
                ..
            },
            QueueCredential::Emby {
                server_url,
                user_id,
                ..
            },
        ) => {
            mbv_config::same_server_url(held_server, server_url)
                && held_user.trim() == user_id.trim()
        }
        (
            QueueCredential::Subsonic {
                server_url: held_server,
                username: held_user,
                ..
            },
            QueueCredential::Subsonic {
                server_url,
                username,
                ..
            },
        ) => {
            mbv_config::same_server_url(held_server, server_url)
                && held_user.trim() == username.trim()
        }
        (
            QueueCredential::Audiobookshelf {
                server_url: held_server,
                api_key: held_key,
            },
            QueueCredential::Audiobookshelf {
                server_url,
                api_key,
            },
        ) => mbv_config::same_server_url(held_server, server_url) && held_key == api_key,
        // One credential for each kind: two different kinds never share an
        // account.
        _ => false,
    }
}

/// The account `credential` names, as a reason may print it: the user id or
/// the user name, or nothing for an API key, which is itself the identity and
/// a secret (design D2).
fn account_name(credential: &QueueCredential) -> Option<&str> {
    match credential {
        QueueCredential::Emby { user_id, .. } => Some(user_id.as_str()),
        QueueCredential::Subsonic { username, .. } => Some(username.as_str()),
        QueueCredential::Audiobookshelf { .. } => None,
    }
}

fn server_url(credential: &QueueCredential) -> &str {
    match credential {
        QueueCredential::Emby { server_url, .. }
        | QueueCredential::Audiobookshelf { server_url, .. }
        | QueueCredential::Subsonic { server_url, .. } => server_url,
    }
}

/// The reason a queue edit with a different account is rejected: the kind, the
/// server the queue holds, and the account the queue holds (design D2).
fn identity_conflict_reason(held: &QueueCredential) -> String {
    let kind = held.kind().display_name();
    let server = mbv_config::normalize_server_url(server_url(held));
    match account_name(held) {
        Some(account) => format!(
            "the queue holds {kind} on {server} for {account}; a different account needs a queue replacement"
        ),
        None => format!(
            "the queue holds {kind} on {server} with another API key; a new key needs a queue replacement"
        ),
    }
}

/// Which queue edit stages a credential set.
#[derive(Clone, Copy)]
pub(crate) enum CredentialEdit {
    /// The edit installs its own credentials and drops every held one.
    Replace,
    /// The edit adds to the held set.
    Append,
}

/// The credential set a queue edit stages (design D3 step 3). The `Local` role
/// takes no Queue credential, so it rejects one outright. The packaged role
/// installs the carried credentials on a replacement and merges them into the
/// held set on an append, where a different account for a held kind rejects the
/// whole edit.
pub(crate) fn candidate_credentials(
    role: crate::DaemonRole,
    held: &QueueCredentials,
    carried: &[QueueCredential],
    edit: CredentialEdit,
) -> Result<QueueCredentials, String> {
    if role == crate::DaemonRole::Local {
        return if carried.is_empty() {
            Ok(QueueCredentials::default())
        } else {
            Err("this Player owner does not take Service credentials".to_string())
        };
    }
    let mut candidate = match edit {
        CredentialEdit::Replace => QueueCredentials::default(),
        CredentialEdit::Append => held.clone(),
    };
    for credential in carried {
        if matches!(edit, CredentialEdit::Append)
            && let Some(reason) = candidate.identity_conflict(credential)
        {
            return Err(reason);
        }
        candidate.install(credential.clone());
    }
    Ok(candidate)
}

/// The reason a queue edit is rejected because it adds an item whose Service
/// kind has no credential, neither held by the queue nor carried by the edit
/// (design D3 step 4). A Service item is never dropped silently. The `Local`
/// role keeps its own rule: it admits an item by the runtime it installed, so
/// an item without a Queue credential is not its rejection.
pub(crate) fn missing_credential_reason<'a>(
    role: crate::DaemonRole,
    candidate: &QueueCredentials,
    items: impl IntoIterator<Item = &'a QueueItem>,
) -> Option<String> {
    if role != crate::DaemonRole::Packaged {
        return None;
    }
    items
        .into_iter()
        .filter_map(QueueItem::service_kind)
        .find(|kind| !candidate.holds(*kind))
        .map(QueueCredentials::missing_reason)
}

/// The report a rejected credential gives: its Service kind, never its value
/// (design D5a, D9).
pub(crate) fn rejected_credential_report(kind: ServiceKind) -> String {
    format!("the {} credential is no longer valid", kind.display_name())
}

/// Whether a daemon error is Emby's explicit rejection of the credential it
/// presented (design D5a). A transient failure is not a rejection, so it keeps
/// the credential.
pub(crate) fn is_emby_rejection(error: &crate::DaemonLibError) -> bool {
    std::error::Error::source(error)
        .and_then(|source| source.downcast_ref::<mbv_emby::EmbyError>())
        .is_some_and(mbv_emby::EmbyError::is_auth)
}

/// Tell the event loop when `error` is Emby's explicit rejection of its
/// credential (design D5a). A transient failure reports nothing and keeps the
/// credential.
pub(crate) fn report_emby_rejection(
    tx: &std::sync::mpsc::Sender<crate::DaemonEvent>,
    error: &crate::DaemonLibError,
) {
    if is_emby_rejection(error) {
        send_credential_rejection(tx, ServiceKind::Emby);
    }
}

/// Tell the event loop that `kind`'s Service rejected its credential, so the
/// packaged owner reports it and drops that runtime (design D5a). A closed loop
/// has nobody to report to, so a failed send changes nothing.
pub(crate) fn send_credential_rejection(
    tx: &std::sync::mpsc::Sender<crate::DaemonEvent>,
    kind: ServiceKind,
) {
    let _ = tx.send(crate::DaemonEvent::ServiceCredentialRejected(kind));
}
