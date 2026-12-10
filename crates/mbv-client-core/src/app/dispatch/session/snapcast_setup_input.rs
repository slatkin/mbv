//! The Snapcast setup form's values as a Snapserver connection and the local
//! Snapclient's options (change `add-snapcast-wss`, design D2, D4; change
//! `unify-service-setup-lifecycle`, design D10 adds the Snapclient fields): the
//! one parse Save runs over the form's fields, Test runs over its connection,
//! and the saved setup's endpoint the worker connects to. A format refusal
//! names its field through the shared rules ([`SNAPCAST_SETUP_RULES`]), so
//! Save, Test, and the required check all address the same field.

use std::path::PathBuf;

use mbv_config::{Mixer, Player, SnapcastClientCert, SnapcastSetup, SnapcastTls};

use crate::forms::{FormRefusal, SNAPCAST_SETUP_RULES};

/// The form field each value lives in, as the form's `fields` index it.
pub(in crate::app) const HOST_FIELD: usize = 0;
pub(in crate::app) const PORT_FIELD: usize = 1;
pub(in crate::app) const CA_FILE_FIELD: usize = 2;
pub(in crate::app) const CERT_FILE_FIELD: usize = 3;
pub(in crate::app) const KEY_FILE_FIELD: usize = 4;
pub(in crate::app) const SNAPCLIENT_HOST_FIELD: usize = 5;
pub(in crate::app) const SNAPCLIENT_PORT_FIELD: usize = 6;
pub(in crate::app) const SNAPCLIENT_SOUNDCARD_FIELD: usize = 7;
pub(in crate::app) const SNAPCLIENT_LATENCY_FIELD: usize = 8;
pub(in crate::app) const SNAPCLIENT_PLAYER_FIELD: usize = 9;
pub(in crate::app) const SNAPCLIENT_MIXER_FIELD: usize = 10;

/// The field count one submit carries: the connection's five, then the local
/// Snapclient's six.
pub(in crate::app) const SETUP_FIELDS: usize = 11;

/// The URL scheme a host field starts with to select TLS.
const TLS_SCHEME: &str = "wss://";

/// The URL scheme a host field may start with for a plaintext setup.
const PLAIN_SCHEME: &str = "ws://";

/// One Snapserver connection the form names: the bare host, the resolved
/// control port, and the TLS options. Save validates it and saves it; Test
/// only validates it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapcastSetupInput {
    pub(in crate::app) host: String,
    pub(in crate::app) port: u16,
    pub(in crate::app) tls: Option<SnapcastTls>,
}

impl SnapcastSetupInput {
    /// The endpoint the validation connects to.
    pub(in crate::app) fn endpoint(&self) -> mbv_snapcast::Endpoint {
        endpoint(&self.host, self.port, self.tls.as_ref())
    }
}

/// The local Snapclient's per-machine values a setup submit carries beside the
/// Snapserver connection (change `unify-service-setup-lifecycle`, design D10):
/// the Snapclient host, port, player, mixer, soundcard, and latency save with
/// the setup in its one write. An absent value is the Snapclient's own default,
/// so an empty field clears that override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct SnapclientValues {
    pub(in crate::app) host: Option<String>,
    pub(in crate::app) port: Option<u16>,
    pub(in crate::app) player: Player,
    pub(in crate::app) mixer: Option<Mixer>,
    pub(in crate::app) soundcard: Option<String>,
    pub(in crate::app) latency_ms: Option<u32>,
}

impl SnapclientValues {
    /// The values the submitted fields name (change
    /// `unify-service-setup-lifecycle`, design D10): an empty field clears its
    /// override, and each pick names the choice it shows — an empty pick is
    /// the Snapclient's own default, which is the Pulse player and no mixer.
    ///
    /// # Errors
    ///
    /// The [`FormRefusal`] a Snapclient port or latency that is not a valid
    /// number raises under its own field.
    pub(in crate::app) fn of_fields(fields: &[String; SETUP_FIELDS]) -> Result<Self, FormRefusal> {
        Ok(Self {
            host: optional(&fields[SNAPCLIENT_HOST_FIELD]),
            port: parse_snapclient_port(&fields[SNAPCLIENT_PORT_FIELD])?,
            player: Player::parse(fields[SNAPCLIENT_PLAYER_FIELD].trim()).unwrap_or_default(),
            mixer: Mixer::parse(fields[SNAPCLIENT_MIXER_FIELD].trim()),
            soundcard: optional(&fields[SNAPCLIENT_SOUNDCARD_FIELD]),
            latency_ms: parse_latency(&fields[SNAPCLIENT_LATENCY_FIELD])?,
        })
    }

    /// Write these values into `setup`: the save owns all six, so an absent
    /// value clears its override, and the connection and play-here stay as the
    /// caller set them.
    pub(in crate::app) fn apply_to(&self, setup: &mut SnapcastSetup) {
        setup.snapclient_host.clone_from(&self.host);
        setup.snapclient_port = self.port;
        setup.snapclient_player = self.player;
        setup.snapclient_mixer = self.mixer;
        setup.snapclient_soundcard.clone_from(&self.soundcard);
        setup.snapclient_latency_ms = self.latency_ms;
    }
}

/// Parse the form's connection fields. The host may carry `wss://` (TLS) or
/// `ws://`; any other scheme, an empty host, a port
/// outside 1–65535, certificate paths on a plaintext host, a relative path, and
/// half a client pair are refused, as is an empty host or port.
pub(in crate::app) fn parse_setup_form(
    fields: &[String; SETUP_FIELDS],
) -> Result<SnapcastSetupInput, FormRefusal> {
    let (host, tls_on) = split_scheme(&fields[HOST_FIELD])?;
    if host.is_empty() {
        return Err(refuse(HOST_FIELD, "Host is required"));
    }
    let port = parse_port(&fields[PORT_FIELD])?;
    let ca_file = parse_path(&fields[CA_FILE_FIELD], CA_FILE_FIELD)?;
    let cert_file = parse_path(&fields[CERT_FILE_FIELD], CERT_FILE_FIELD)?;
    let key_file = parse_path(&fields[KEY_FILE_FIELD], KEY_FILE_FIELD)?;
    if !tls_on {
        if let Some(field) = [
            (CA_FILE_FIELD, &ca_file),
            (CERT_FILE_FIELD, &cert_file),
            (KEY_FILE_FIELD, &key_file),
        ]
        .into_iter()
        .find_map(|(field, path)| path.is_some().then_some(field))
        {
            return Err(refuse(field, "Certificate files need a wss:// host"));
        }
        return Ok(SnapcastSetupInput {
            host,
            port,
            tls: None,
        });
    }
    let client_cert = match (cert_file, key_file) {
        (Some(cert_file), Some(key_file)) => Some(SnapcastClientCert {
            cert_file,
            key_file,
        }),
        (None, None) => None,
        (Some(_), None) => {
            return Err(refuse(
                KEY_FILE_FIELD,
                "The client certificate needs its key",
            ));
        }
        (None, Some(_)) => {
            return Err(refuse(
                CERT_FILE_FIELD,
                "The client key needs its certificate",
            ));
        }
    };
    Ok(SnapcastSetupInput {
        host,
        port,
        tls: Some(SnapcastTls {
            ca_file,
            client_cert,
        }),
    })
}

/// The bare host and whether its scheme selects TLS. A trailing `/` is
/// dropped, as a pasted URL carries one.
fn split_scheme(field: &str) -> Result<(String, bool), FormRefusal> {
    let text = field.trim().trim_end_matches('/');
    if let Some(host) = text.strip_prefix(TLS_SCHEME) {
        return Ok((host.trim().to_owned(), true));
    }
    if let Some(host) = text.strip_prefix(PLAIN_SCHEME) {
        return Ok((host.trim().to_owned(), false));
    }
    if text.contains("://") {
        return Err(refuse(
            HOST_FIELD,
            "Host takes only a ws:// or wss:// prefix",
        ));
    }
    Ok((text.to_owned(), false))
}

/// A TCP port from 1 to 65535, or `None` for text that names none.
fn port_number(text: &str) -> Option<u16> {
    text.parse::<u16>().ok().filter(|port| *port >= 1)
}

fn parse_port(field: &str) -> Result<u16, FormRefusal> {
    let text = field.trim();
    if text.is_empty() {
        return Err(refuse(PORT_FIELD, "Port is required"));
    }
    port_number(text).ok_or_else(|| refuse(PORT_FIELD, "Port must be a number between 1 and 65535"))
}

/// An optional certificate path: empty is absent, and a relative path is
/// refused — the control connection and the Snapclient run in processes with
/// different working directories (design D4).
fn parse_path(field: &str, index: usize) -> Result<Option<PathBuf>, FormRefusal> {
    let text = field.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let path = PathBuf::from(text);
    if path.is_relative() {
        return Err(refuse(index, "Certificate paths must be absolute"));
    }
    Ok(Some(path))
}

/// An optional value a field holds: empty is absent, so the field clears its
/// override (change `unify-service-setup-lifecycle`, design D10).
fn optional(field: &str) -> Option<String> {
    let text = field.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// The Snapclient's streaming port: empty keeps the default 1704, and text
/// that names no port is refused under the field (design D10).
fn parse_snapclient_port(field: &str) -> Result<Option<u16>, FormRefusal> {
    let text = field.trim();
    if text.is_empty() {
        return Ok(None);
    }
    port_number(text).map(Some).ok_or_else(|| {
        refuse(
            SNAPCLIENT_PORT_FIELD,
            "Snapclient port must be a number between 1 and 65535",
        )
    })
}

/// The Snapclient's local latency: empty keeps the default, and text that
/// names no acceptable latency — a partial number, a unit suffix, or a value
/// past [`mbv_config::MAX_SNAPCLIENT_LATENCY_MS`] — is refused under the field
/// (design D10).
fn parse_latency(field: &str) -> Result<Option<u32>, FormRefusal> {
    let text = field.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<u32>() {
        Ok(latency_ms) if latency_ms <= mbv_config::MAX_SNAPCLIENT_LATENCY_MS => {
            Ok(Some(latency_ms))
        }
        _ => Err(refuse(
            SNAPCLIENT_LATENCY_FIELD,
            "Latency must be a number of milliseconds, at most 2000",
        )),
    }
}

/// A format refusal of the field at `index`, naming that field through the
/// shared rules ([`SNAPCAST_SETUP_RULES`]): the one place an index becomes the
/// name a refusal carries.
fn refuse(index: usize, message: &'static str) -> FormRefusal {
    FormRefusal::at(SNAPCAST_SETUP_RULES[index].name, message)
}

/// The form's fields for a saved setup: the host carries `wss://` when the
/// setup has TLS, so the form shows how TLS was selected, and the Snapclient's
/// own values follow, each spelled as its field holds it — an absent override
/// as the empty field that clears it, and each pick as the choice it shows.
pub(in crate::app) fn setup_form_fields(setup: Option<&SnapcastSetup>) -> [String; SETUP_FIELDS] {
    let Some(setup) = setup else {
        return Default::default();
    };
    let path = |path: Option<&PathBuf>| path.map_or_else(String::new, |p| p.display().to_string());
    let tls = setup.tls.as_ref();
    let client = tls.and_then(|tls| tls.client_cert.as_ref());
    [
        if tls.is_some() {
            format!("{TLS_SCHEME}{}", setup.host)
        } else {
            setup.host.clone()
        },
        setup.port.to_string(),
        path(tls.and_then(|tls| tls.ca_file.as_ref())),
        path(client.map(|client| &client.cert_file)),
        path(client.map(|client| &client.key_file)),
        setup.snapclient_host.clone().unwrap_or_default(),
        setup
            .snapclient_port
            .map(|port| port.to_string())
            .unwrap_or_default(),
        setup.snapclient_soundcard.clone().unwrap_or_default(),
        setup
            .snapclient_latency_ms
            .map(|latency_ms| latency_ms.to_string())
            .unwrap_or_default(),
        setup.snapclient_player.as_str().to_owned(),
        setup
            .snapclient_mixer
            .map_or_else(String::new, |mixer| mixer.as_str().to_owned()),
    ]
}

/// The endpoint a saved or typed setup connects to, its TLS options mapped
/// explicitly from the config layer's record onto the transport's.
pub(in crate::app) fn endpoint(
    host: &str,
    port: u16,
    tls: Option<&SnapcastTls>,
) -> mbv_snapcast::Endpoint {
    mbv_snapcast::Endpoint {
        host: host.to_owned(),
        port,
        tls: tls.map(|tls| mbv_snapcast::TlsOptions {
            ca_file: tls.ca_file.clone(),
            client_cert: tls
                .client_cert
                .as_ref()
                .map(|client| mbv_snapcast::ClientCert {
                    cert_file: client.cert_file.clone(),
                    key_file: client.key_file.clone(),
                }),
        }),
    }
}
