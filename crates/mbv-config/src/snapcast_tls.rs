//! TLS for the Snapcast setup (change `add-snapcast-wss`, design D1): the
//! `tls`, `tls_ca_file`, `tls_cert_file`, and `tls_key_file` keys of the
//! `[snapcast]` table, and the record they read into. The paths are not
//! secrets; the key file's own permissions guard it.

use std::path::PathBuf;

/// The Snapserver's HTTPS port (`[http] ssl_port` in `snapserver.conf`): the
/// control port a TLS setup form leaves empty resolves to. The same listener
/// serves the TLS audio stream, so it is also the TLS Snapclient's default
/// stream port.
pub const DEFAULT_SNAPCAST_TLS_PORT: u16 = 1788;

/// A TLS Snapcast setup's certificate options. The server certificate is
/// always verified: against the system roots, plus `ca_file` when it is set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SnapcastTls {
    /// A PEM CA certificate that verifies the Snapserver.
    pub ca_file: Option<PathBuf>,
    /// The client certificate the Snapserver can require
    /// (`verify_clients = true`).
    pub client_cert: Option<SnapcastClientCert>,
}

/// A PEM client certificate and its unencrypted PKCS#8 key, which go
/// together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapcastClientCert {
    pub cert_file: PathBuf,
    pub key_file: PathBuf,
}

/// The TLS keys this module owns in the `[snapcast]` table.
const PATH_KEYS: [&str; 3] = ["tls_ca_file", "tls_cert_file", "tls_key_file"];

/// Read the TLS options from a `[snapcast]` table: `None` unless `tls = true`.
/// The paths are lenient, as the rest of the table is: an empty path is
/// absent, and half a client pair reads as no pair.
pub(crate) fn parse_snapcast_tls(snapcast: Option<&toml::Value>) -> Option<SnapcastTls> {
    let section = snapcast?;
    if !section
        .get("tls")
        .and_then(toml::Value::as_bool)
        .unwrap_or(false)
    {
        return None;
    }
    let path = |key: &str| {
        section
            .get(key)
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
    };
    let client_cert = match (path("tls_cert_file"), path("tls_key_file")) {
        (Some(cert_file), Some(key_file)) => Some(SnapcastClientCert {
            cert_file,
            key_file,
        }),
        _ => None,
    };
    Some(SnapcastTls {
        ca_file: path("tls_ca_file"),
        client_cert,
    })
}

/// Write `tls` into a `[snapcast]` table: `tls = true` and the set paths, or
/// every TLS key removed for a plaintext setup.
pub(crate) fn write_snapcast_tls(
    section: &mut toml::map::Map<String, toml::Value>,
    tls: Option<&SnapcastTls>,
) {
    section.remove("tls");
    for key in PATH_KEYS {
        section.remove(key);
    }
    let Some(tls) = tls else {
        return;
    };
    section.insert("tls".to_string(), toml::Value::Boolean(true));
    let mut put = |key: &str, path: &PathBuf| {
        section.insert(
            key.to_string(),
            toml::Value::String(path.to_string_lossy().into_owned()),
        );
    };
    if let Some(ca_file) = &tls.ca_file {
        put("tls_ca_file", ca_file);
    }
    if let Some(client) = &tls.client_cert {
        put("tls_cert_file", &client.cert_file);
        put("tls_key_file", &client.key_file);
    }
}
