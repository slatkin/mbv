//! The Settings call: Service setup edits and the state Settings shows (design D6).
//!
//! Kotlin sends one [`SettingsRequest`] as JSON and always gets the whole
//! [`SettingsSnapshot`] back, whether it asked for the snapshot or changed it.
//! Editing therefore never needs a second round trip, and the screen cannot
//! show state the file no longer holds.
//!
//! Every write goes through `mbv-config`, which owns `config.toml` and the
//! per-Service secret files: a Service credential is validated against its
//! server first, then committed as one transaction. The committed revision is
//! what `mbvd` reconciles its running setup against, so a save here is what
//! makes the Service available to browsing and playback.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use mbv_queue::ServiceKind;

use crate::error::BridgeError;

/// Bounded I/O timeout for talking to the local embedded `mbvd` over `ctrl`.
const RECONCILE_IO_TIMEOUT: Duration = Duration::from_secs(6);

/// The Settings request Kotlin sends.
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
enum SettingsRequest {
    /// `{"op":"snapshot"}`: what Settings shows, changing nothing.
    Snapshot,
    /// `{"op":"save","serverUrl":…,"username":…,"password":…}`.
    Save(EmbySaveForm),
    /// `{"op":"remove"}`: removes the configured Emby setup and secret.
    Remove,
}

/// The Emby credentials one `save` request carries.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct EmbySaveForm {
    #[serde(default)]
    server_url: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
}

/// The app's Settings state, as Kotlin receives it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SettingsSnapshot {
    /// The TCP `ctrl` listen address a desktop Client on the LAN attaches to.
    pub daemon_tcp_listen: String,
    /// The Emby Service setup, as Settings shows it.
    pub emby: EmbyStatus,
}

/// The Emby Service's setup, as the Settings screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EmbyStatus {
    /// Whether the app holds an Emby setup.
    pub configured: bool,
    /// The server URL the setup names; empty while unconfigured.
    pub server_url: String,
    /// The account name the setup names; empty while unconfigured.
    pub account: String,
}

/// Runs one config call, returning the snapshot JSON or the error envelope.
pub(crate) fn config_json(text: &str) -> String {
    match SettingsRequest::parse(text).and_then(SettingsRequest::apply) {
        Ok(snapshot) => snapshot.to_json(),
        Err(error) => error.to_json(),
    }
}

impl SettingsRequest {
    /// Reads one request, or says why the text is not one.
    pub(crate) fn parse(text: &str) -> Result<Self, BridgeError> {
        serde_json::from_str(text)
            .map_err(|error| BridgeError::request(format!("config request: {error}")))
    }

    /// Applies the request, then reports the state it leaves behind.
    fn apply(self) -> Result<SettingsSnapshot, BridgeError> {
        match self {
            Self::Snapshot => {}
            Self::Save(form) => save_emby(&form)?,
            Self::Remove => mbv_config::remove_emby_setup_and_secret()?,
        }
        snapshot()
    }
}

impl SettingsSnapshot {
    /// The snapshot as the UTF-8 JSON string the JNI method returns.
    pub(crate) fn to_json(&self) -> String {
        serde_json::to_string(self)
            // A record of strings and records of strings cannot fail.
            .unwrap_or_else(|_| String::from("{}"))
    }
}

/// Exchanges the typed credentials for an Emby Service credential, then commits
/// the setup and the token as one transaction.
///
/// A setup naming a different server replaces the committed one, as `mbvd
/// --connect emby` does, so the previous server's owned state does not outlive
/// it. Either way the committed revision moves, which is what `mbvd` reconciles
/// its running Emby setup against.
fn save_emby(form: &EmbySaveForm) -> Result<(), BridgeError> {
    let existing = mbv_config::load_config()?.emby_setup;
    let client = mbv_emby::EmbyClient::new(mbv_config::Config::default());
    let exchange = client.exchange_credentials_bounded(
        &form.server_url,
        &form.username,
        &form.password,
        mbv_emby::EmbyClient::AUTHENTICATE_HARD_BOUND,
    )?;
    let setup = emby_setup(existing.as_ref(), &exchange)?;
    let same_server = existing
        .as_ref()
        .is_some_and(|old| old.server_url == setup.server_url);
    if existing.is_none() || same_server {
        mbv_config::persist_emby_setup_and_secret(&setup, &exchange.token)?;
    } else {
        mbv_config::replace_emby_setup_and_secret(&setup, &exchange.token)?;
    }
    reconcile_running_daemon(ServiceKind::Emby, setup.revision);
    Ok(())
}

/// Best-effort live reconcile of the running embedded `mbvd` after a committed
/// Service setup write.
///
/// The setup is already durable on disk, so a missing or unresponsive daemon
/// socket is logged and ignored rather than failing the save.
fn reconcile_running_daemon(kind: ServiceKind, revision: u64) {
    let path = mbv_config::control_socket_path();
    match reconcile_at_path(&path, kind, revision) {
        Ok(()) => {
            tracing::info!(
                name: "android.settings.reconcile.applied",
                target: "android",
                service = ?kind,
                revision,
                "reconciled running embedded mbvd with committed Service setup"
            );
        }
        Err(reason) => {
            tracing::warn!(
                name: "android.settings.reconcile.skipped",
                target: "android",
                service = ?kind,
                revision,
                reason = %reason,
                "could not reconcile running embedded mbvd; config is persisted"
            );
        }
    }
}

/// Connects to the local `ctrl` socket at `path`, exchanges `Hello`, sends
/// `ApplyServiceSetup`, and waits for the daemon's acknowledgement.
fn reconcile_at_path(
    path: impl AsRef<Path>,
    kind: ServiceKind,
    revision: u64,
) -> Result<(), String> {
    let stream = UnixStream::connect(path.as_ref())
        .map_err(|error| format!("ctrl socket unavailable: {error}"))?;
    stream
        .set_read_timeout(Some(RECONCILE_IO_TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(RECONCILE_IO_TIMEOUT)))
        .map_err(|error| format!("cannot bound ctrl socket timeout: {error}"))?;
    let mut writer = stream
        .try_clone()
        .map_err(|error| format!("cannot clone ctrl socket: {error}"))?;
    let mut reader = BufReader::new(stream);
    read_ctrl_hello(&mut reader)?;
    send_reconcile_commands(&mut writer, kind, revision)?;
    wait_for_reconcile_ack(reader)
}

/// Reads and validates the daemon's opening `Hello` event.
fn read_ctrl_hello(reader: &mut impl BufRead) -> Result<(), String> {
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|error| format!("ctrl hello read failed: {error}"))?;
    match serde_json::from_str::<mbv_ctrl::CtrlEvent>(&line) {
        Ok(mbv_ctrl::CtrlEvent::Hello(hello)) => hello
            .validate_peer()
            .map_err(|error| format!("ctrl protocol mismatch: {error}")),
        Ok(_) => Err("unexpected first ctrl event".to_string()),
        Err(error) => Err(format!("invalid ctrl hello: {error}")),
    }
}

/// Writes the client `Hello` and `ApplyServiceSetup` commands and flushes.
fn send_reconcile_commands(
    writer: &mut impl Write,
    kind: ServiceKind,
    revision: u64,
) -> Result<(), String> {
    let hello = serde_json::to_string(&mbv_ctrl::CtrlCmd::Hello(mbv_ctrl::CtrlHello::current()))
        .map_err(|error| format!("cannot serialize ctrl hello: {error}"))?;
    let request = serde_json::to_string(&mbv_ctrl::CtrlCmd::ApplyServiceSetup { kind, revision })
        .map_err(|error| format!("cannot serialize setup request: {error}"))?;
    writeln!(writer, "{hello}")
        .and_then(|()| writeln!(writer, "{request}"))
        .and_then(|()| writer.flush())
        .map_err(|error| format!("cannot send setup request: {error}"))
}

/// Waits for `ServiceSetupApplied` or `ServiceSetupRejected`, skipping unrelated
/// events emitted on the socket in between.
fn wait_for_reconcile_ack(reader: impl BufRead) -> Result<(), String> {
    for next in reader.lines() {
        let line = next.map_err(|error| format!("setup acknowledgement unavailable: {error}"))?;
        let event = serde_json::from_str::<mbv_ctrl::CtrlEvent>(&line)
            .map_err(|error| format!("invalid setup acknowledgement: {error}"))?;
        match event {
            mbv_ctrl::CtrlEvent::ServiceSetupApplied { .. } => return Ok(()),
            mbv_ctrl::CtrlEvent::ServiceSetupRejected { reason, .. } => {
                return Err(format!("live setup rejected: {reason:?}"));
            }
            _ => {}
        }
    }
    Err("ctrl socket closed before setup acknowledgement".to_string())
}

/// The setup a validated exchange commits: the committed revision plus one, and
/// the account name the server itself reported.
fn emby_setup(
    existing: Option<&mbv_config::EmbySetup>,
    exchange: &mbv_emby::EmbyCredentialExchange,
) -> Result<mbv_config::EmbySetup, BridgeError> {
    let mut setup =
        mbv_config::EmbySetup::new(exchange.server_url.clone(), exchange.user_id.clone())
            .with_username(exchange.username.clone());
    setup.revision = match existing {
        None => 1,
        Some(old) => old
            .revision
            .checked_add(1)
            .ok_or_else(|| BridgeError::service("emby", "the Emby setup revision is exhausted"))?,
    };
    Ok(setup)
}

/// The Settings state `config.toml` holds right now.
fn snapshot() -> Result<SettingsSnapshot, BridgeError> {
    let config = mbv_config::load_config()?;
    let emby = config.emby_setup.unwrap_or_default();
    Ok(SettingsSnapshot {
        daemon_tcp_listen: config.daemon_server_tcp_listen.trim().to_string(),
        emby: EmbyStatus {
            configured: !emby.server_url.is_empty(),
            server_url: emby.server_url,
            account: emby.username,
        },
    })
}

#[cfg(test)]
mod tests;
