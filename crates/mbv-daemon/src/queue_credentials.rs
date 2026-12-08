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

/// The name a rejection reason gives one Service kind.
#[must_use]
pub(crate) fn kind_name(kind: ServiceKind) -> &'static str {
    match kind {
        ServiceKind::Emby => "Emby",
        ServiceKind::Audiobookshelf => "Audiobookshelf",
        ServiceKind::Subsonic => "Subsonic",
    }
}

/// The Service kind an item needs a credential for, or `None` for a Feed or
/// Twitch item. Emby is named here because `QueueItem::required_service` leaves
/// it to its own admission rule.
#[must_use]
pub(crate) fn credential_kind(item: &QueueItem) -> Option<ServiceKind> {
    match item.required_service() {
        Some(kind) => Some(kind),
        None if item.is_emby() => Some(ServiceKind::Emby),
        None => None,
    }
}

/// Every Service kind, in the order the runtime work applies them.
pub(crate) const SERVICE_KINDS: [ServiceKind; 3] = [
    ServiceKind::Emby,
    ServiceKind::Audiobookshelf,
    ServiceKind::Subsonic,
];

/// The Queue credentials the owner holds, at most one for each Service kind.
/// It is always empty on `DaemonRole::Local`, which reads Service credentials
/// from its own storage.
#[derive(Default)]
pub(crate) struct QueueCredentials {
    held: Vec<(ServiceKind, QueueCredential)>,
}

impl QueueCredentials {
    /// Replace the held credential of its kind with `credential`. A kind holds
    /// at most one credential.
    pub(crate) fn install(&mut self, credential: QueueCredential) {
        self.remove(credential.kind());
        self.held.push((credential.kind(), credential));
    }

    /// Whether `candidate` belongs to the same account as the credential the
    /// queue holds for its kind (design D2): the server URL, and the user id,
    /// the user name, or the API key, as that kind's identity defines them.
    pub(crate) fn identity_matches(&self, candidate: &QueueCredential) -> bool {
        match (self.get(candidate.kind()), candidate) {
            (None, _) => true,
            (Some(held), candidate) => same_identity(held, candidate),
        }
    }

    /// The reason a queue edit with `candidate` is rejected, or `None` when the
    /// queue holds no credential of its kind or the identity matches. The
    /// reason names identity fields only, never a secret (design D9).
    pub(crate) fn identity_conflict(&self, candidate: &QueueCredential) -> Option<String> {
        let held = self.get(candidate.kind())?;
        (!self.identity_matches(candidate)).then(|| identity_conflict_reason(held))
    }

    /// The credential the queue holds for `kind`.
    pub(crate) fn get(&self, kind: ServiceKind) -> Option<&QueueCredential> {
        self.held
            .iter()
            .find(|(held_kind, _)| *held_kind == kind)
            .map(|(_, credential)| credential)
    }

    /// Whether the queue holds a credential for `kind`.
    pub(crate) fn holds(&self, kind: ServiceKind) -> bool {
        self.get(kind).is_some()
    }

    /// Install `candidate` as the whole held set, and return the kinds whose
    /// held credential changed: one that arrived, one that left, and one whose
    /// secret was refreshed at the same account.
    pub(crate) fn adopt(&mut self, candidate: Self) -> Vec<ServiceKind> {
        let changed: Vec<ServiceKind> = SERVICE_KINDS
            .into_iter()
            .filter(|kind| self.get(*kind) != candidate.get(*kind))
            .collect();
        let QueueCredentials { held } = candidate;
        self.held = held;
        changed
    }

    /// Drop the credential of `kind`, if the queue holds one.
    pub(crate) fn remove(&mut self, kind: ServiceKind) -> Option<QueueCredential> {
        let index = self
            .held
            .iter()
            .position(|(held_kind, _)| *held_kind == kind)?;
        Some(self.held.remove(index).1)
    }

    /// A copy of the held set, which an append stages its candidates on.
    fn merged(&self) -> Self {
        Self {
            held: self.held.clone(),
        }
    }

    /// The reason a queue edit is rejected because it adds an item of `kind`
    /// and neither the queue nor the edit holds a credential for it.
    fn missing_reason(kind: ServiceKind) -> String {
        format!(
            "no {} credential; an edit that adds a {} item must carry one",
            kind_name(kind),
            kind_name(kind)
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
        let mut taken = std::mem::take(&mut self.changed);
        taken.sort_by_key(|kind| SERVICE_KINDS.iter().position(|other| other == kind));
        taken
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
/// packaged queue mutation.
pub(crate) fn prune_credentials_to_queue(
    queue: &PlaybackQueue,
    credentials: &mut QueueCredentials,
    runtimes: &mut ServiceRuntimes,
) {
    let mut present = [false; 3];
    for slot in queue.slots() {
        if let Some(kind) = credential_kind(&slot.item)
            && let Some(index) = SERVICE_KINDS.iter().position(|held| *held == kind)
        {
            present[index] = true;
        }
    }
    for (index, kind) in SERVICE_KINDS.into_iter().enumerate() {
        if !present[index] && credentials.remove(kind).is_some() {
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
        ) => same_server(held_server, server_url) && held_user.trim() == user_id.trim(),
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
        ) => same_server(held_server, server_url) && held_user.trim() == username.trim(),
        (
            QueueCredential::Audiobookshelf {
                server_url: held_server,
                api_key: held_key,
            },
            QueueCredential::Audiobookshelf {
                server_url,
                api_key,
            },
        ) => same_server(held_server, server_url) && held_key == api_key,
        // One credential for each kind: two different kinds never share an
        // account.
        _ => false,
    }
}

fn same_server(held: &str, candidate: &str) -> bool {
    mbv_config::normalize_server_url(held) == mbv_config::normalize_server_url(candidate)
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
    let kind = kind_name(held.kind());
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
        CredentialEdit::Append => held.merged(),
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
        .filter_map(credential_kind)
        .find(|kind| !candidate.holds(*kind))
        .map(QueueCredentials::missing_reason)
}

/// The report a rejected credential gives: its Service kind, never its value
/// (design D5a, D9).
pub(crate) fn rejected_credential_report(kind: ServiceKind) -> String {
    format!("the {} credential is no longer valid", kind_name(kind))
}

/// Whether a daemon error is Emby's explicit rejection of the credential it
/// presented (design D5a). A transient failure is not a rejection, so it keeps
/// the credential.
pub(crate) fn is_emby_rejection(error: &crate::DaemonLibError) -> bool {
    std::error::Error::source(error)
        .and_then(|source| source.downcast_ref::<mbv_emby::EmbyError>())
        .is_some_and(mbv_emby::EmbyError::is_auth)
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
