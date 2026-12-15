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

use mbv_queue::{FeedKind, ServiceKind};

use crate::error::BridgeError;
use crate::service::Service;

/// Bounded I/O timeout for talking to the local embedded `mbvd` over `ctrl`.
const RECONCILE_IO_TIMEOUT: Duration = Duration::from_secs(6);

/// The Settings request Kotlin sends.
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
enum SettingsRequest {
    /// `{"op":"snapshot"}`: what Settings shows, changing nothing.
    Snapshot,
    /// `{"op":"save","service":"subsonic","serverUrl":…,"username":…,…}`.
    Save(SaveForm),
    /// `{"op":"remove","service":"emby"}`, or `{"op":"remove","service":"feeds","url":…}`.
    Remove(RemoveForm),
}

/// The fields one `save` request carries. Which of them a Service reads depends
/// on that Service: Emby and Subsonic take a username and password,
/// Audiobookshelf an API key, and Feeds a name and URL.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveForm {
    service: String,
    #[serde(default)]
    server_url: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    api_key: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    kind: String,
}

/// The fields one `remove` request carries: a Service, and the feed to drop
/// when that Service is Feeds.
#[derive(Debug, serde::Deserialize)]
struct RemoveForm {
    service: String,
    #[serde(default)]
    url: String,
}

/// The app's Settings state, as Kotlin receives it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SettingsSnapshot {
    /// The TCP `ctrl` listen address a desktop Client on the LAN attaches to.
    pub daemon_tcp_listen: String,
    /// The remote Services, in the order Settings lists them.
    pub services: Vec<ServiceStatus>,
    /// The configured Feed subscriptions, in `config.toml` order.
    pub feeds: Vec<FeedSummary>,
}

/// One remote Service's setup, as the Settings screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ServiceStatus {
    /// The Service's DTO spelling.
    pub service: &'static str,
    /// Whether the app holds a setup for it.
    pub configured: bool,
    /// The server URL the setup names; empty while unconfigured.
    pub server_url: String,
    /// The account name the setup names; empty when the Service has none.
    pub account: String,
}

/// One Feed subscription, as the Settings screen lists it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FeedSummary {
    /// The subscription's display name.
    pub name: String,
    /// The feed URL, which is also the id [`remove`](SettingsRequest) names it by.
    pub url: String,
    /// What its entries play as: `audio` or `video`.
    pub kind: &'static str,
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
            Self::Save(form) => save(&form)?,
            Self::Remove(form) => remove(&form)?,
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

/// The Service a request names, or why it names none.
fn parse_service(text: &str) -> Result<Service, BridgeError> {
    Service::parse(text)
        .ok_or_else(|| BridgeError::request(format!("config request: unknown Service {text:?}")))
}

/// Validates and commits one Service's setup.
fn save(form: &SaveForm) -> Result<(), BridgeError> {
    match parse_service(&form.service)? {
        Service::Emby => save_emby(form),
        Service::Audiobookshelf => save_audiobookshelf(form),
        Service::Subsonic => save_subsonic(form),
        Service::Feeds => save_feed(form),
    }
}

/// Exchanges the typed credentials for an Emby Service credential, then commits
/// the setup and the token as one transaction.
///
/// A setup naming a different server replaces the committed one, as `mbvd
/// --connect emby` does, so the previous server's owned state does not outlive
/// it. Either way the committed revision moves, which is what `mbvd` reconciles
/// its running Emby setup against.
fn save_emby(form: &SaveForm) -> Result<(), BridgeError> {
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

/// Validates the API key against the server, then commits the setup and the key.
fn save_audiobookshelf(form: &SaveForm) -> Result<(), BridgeError> {
    let candidate = mbv_audiobookshelf::AudiobookshelfClient::validate_setup_bounded(
        &form.server_url,
        &form.api_key,
        mbv_audiobookshelf::AudiobookshelfClient::REQUEST_HARD_BOUND,
    )?;
    mbv_audiobookshelf::commit_audiobookshelf_candidate(candidate)?;
    Ok(())
}

/// Pings the server with the typed credentials, then commits the setup and the
/// password.
fn save_subsonic(form: &SaveForm) -> Result<(), BridgeError> {
    let auth = mbv_subsonic::SubsonicAuth::Password(form.password.clone());
    let client = mbv_subsonic::SubsonicClient::new(&form.server_url, &form.username, &auth)?;
    let setup = client.validate_setup_bounded(mbv_subsonic::SubsonicClient::REQUEST_HARD_BOUND)?;
    mbv_config::persist_subsonic_setup_and_secret(&setup, &form.password)?;
    Ok(())
}

/// Adds or updates one Feed subscription, leaving the other rows as they are.
fn save_feed(form: &SaveForm) -> Result<(), BridgeError> {
    let url = feed_url(&form.url)?;
    let kind = feed_kind(&form.kind)?;
    let name = match form.name.trim() {
        "" => url.clone(),
        name => name.to_string(),
    };
    let mut config = mbv_config::load_config()?;
    match config.feeds.iter_mut().find(|feed| feed.url == url) {
        Some(feed) => {
            feed.name = name;
            feed.kind = kind;
        }
        None => config
            .feeds
            .push(mbv_config::FeedSubscription { name, url, kind }),
    }
    mbv_config::save_config_section(&config, mbv_config::ConfigSection::Feeds)?;
    Ok(())
}

/// Removes one Service's setup and secret, or one Feed subscription.
fn remove(form: &RemoveForm) -> Result<(), BridgeError> {
    match parse_service(&form.service)? {
        Service::Emby => mbv_config::remove_emby_setup_and_secret()?,
        Service::Audiobookshelf => mbv_config::remove_audiobookshelf_setup_and_secret()?,
        Service::Subsonic => mbv_config::remove_subsonic_setup_and_secret()?,
        Service::Feeds => remove_feed(form)?,
    }
    Ok(())
}

/// Drops the Feed subscription whose URL matches, keeping the other rows.
fn remove_feed(form: &RemoveForm) -> Result<(), BridgeError> {
    let url = feed_url(&form.url)?;
    let mut config = mbv_config::load_config()?;
    config.feeds.retain(|feed| feed.url != url);
    mbv_config::save_config_section(&config, mbv_config::ConfigSection::Feeds)?;
    Ok(())
}

/// The canonical form of the feed URL a request names, or why it names none.
fn feed_url(text: &str) -> Result<String, BridgeError> {
    let url = text.trim();
    if url.is_empty() {
        return Err(BridgeError::request(
            "config request: a feeds edit needs the feed URL",
        ));
    }
    // Rewrites a YouTube channel page to its canonical feed URL; every other
    // URL passes through unchanged unless it is unparseable.
    Ok(mbv_feed::normalize_feed_url(url)?)
}

/// The play kind a request names: `audio`, `video`, or none for the default.
fn feed_kind(text: &str) -> Result<FeedKind, BridgeError> {
    match text.trim() {
        "" | "video" => Ok(FeedKind::Video),
        "audio" => Ok(FeedKind::Audio),
        other => Err(BridgeError::request(format!(
            "config request: unknown feed kind {other:?}"
        ))),
    }
}

/// The Settings state `config.toml` holds right now.
fn snapshot() -> Result<SettingsSnapshot, BridgeError> {
    let config = mbv_config::load_config()?;
    let emby = config.emby_setup.unwrap_or_default();
    let audiobookshelf = config.audiobookshelf_setup.unwrap_or_default();
    let subsonic = config.subsonic_setup.unwrap_or_default();
    Ok(SettingsSnapshot {
        daemon_tcp_listen: config.daemon_server_tcp_listen.trim().to_string(),
        services: vec![
            status(Service::Emby, &emby.server_url, &emby.username),
            status(Service::Audiobookshelf, &audiobookshelf.server_url, ""),
            status(Service::Subsonic, &subsonic.server_url, &subsonic.username),
        ],
        feeds: config
            .feeds
            .iter()
            .map(|feed| FeedSummary {
                name: feed.name.clone(),
                url: feed.url.clone(),
                kind: feed.kind.as_str(),
            })
            .collect(),
    })
}

/// One Service's status row: configured exactly when its setup names a server.
fn status(service: Service, server_url: &str, account: &str) -> ServiceStatus {
    ServiceStatus {
        service: service.name(),
        configured: !server_url.is_empty(),
        server_url: server_url.to_string(),
        account: account.to_string(),
    }
}

#[cfg(test)]
mod tests;
