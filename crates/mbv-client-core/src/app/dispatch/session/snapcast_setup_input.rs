//! The Snapcast setup form's values as a Snapserver connection (change
//! The Snapcast setup form's values as a Snapserver connection (change
//! `add-snapcast-wss`, design D2, D4): the one parse both Save and Test run
//! over the five fields, and the saved setup's endpoint the worker connects
//! to. A format refusal names its field through the shared rules
//! ([`SNAPCAST_SETUP_RULES`]), so Save, Test, and the required check all
//! address the same field.

use std::path::PathBuf;

use mbv_config::{Mixer, Player, SnapcastClientCert, SnapcastSetup, SnapcastTls};

use crate::forms::{FormRefusal, SNAPCAST_SETUP_RULES};

/// The form field each value lives in, as the form's `fields` index it.
pub(in crate::app) const HOST_FIELD: usize = 0;
pub(in crate::app) const PORT_FIELD: usize = 1;
pub(in crate::app) const CA_FILE_FIELD: usize = 2;
pub(in crate::app) const CERT_FILE_FIELD: usize = 3;
pub(in crate::app) const KEY_FILE_FIELD: usize = 4;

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
    /// The values `setup` holds, or the Snapclient's own defaults while no
    /// setup is saved.
    pub(in crate::app) fn of(setup: Option<&SnapcastSetup>) -> Self {
        match setup {
            None => Self {
                host: None,
                port: None,
                player: Player::Pulse,
                mixer: None,
                soundcard: None,
                latency_ms: None,
            },
            Some(setup) => Self {
                host: setup.snapclient_host.clone(),
                port: setup.snapclient_port,
                player: setup.snapclient_player,
                mixer: setup.snapclient_mixer,
                soundcard: setup.snapclient_soundcard.clone(),
                latency_ms: setup.snapclient_latency_ms,
            },
        }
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

/// Parse the form's five fields. The host may carry `wss://` (TLS) or
/// `ws://`; any other scheme, an empty host, a port outside 1–65535,
/// certificate paths on a plaintext host, a relative path, and half a client
/// pair are refused, as is an empty host or port.
pub(in crate::app) fn parse_setup_form(
    fields: &[String; 5],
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

fn parse_port(field: &str) -> Result<u16, FormRefusal> {
    let text = field.trim();
    if text.is_empty() {
        return Err(refuse(PORT_FIELD, "Port is required"));
    }
    match text.parse::<u16>() {
        Ok(port @ 1..) => Ok(port),
        _ => Err(refuse(
            PORT_FIELD,
            "Port must be a number between 1 and 65535",
        )),
    }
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

/// A format refusal of the field at `index`, naming that field through the
/// shared rules ([`SNAPCAST_SETUP_RULES`]): the one place an index becomes the
/// name a refusal carries.
fn refuse(index: usize, message: &'static str) -> FormRefusal {
    FormRefusal::at(SNAPCAST_SETUP_RULES[index].name, message)
}

/// The form's fields for a saved setup: the host carries `wss://` when the
/// setup has TLS, so the form shows how TLS was selected.
pub(in crate::app) fn setup_form_fields(setup: Option<&SnapcastSetup>) -> [String; 5] {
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
