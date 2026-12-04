//! The control connection's TLS half (change `add-snapcast-wss`, design D6,
//! D7): load the certificate files into a `native-tls` connector — the stack
//! `mbv-ws` and `mbv-net` already use — and wrap a connected stream in it.
//! The server certificate chain and host name are always verified.

use std::io::{Read, Write};
use std::path::Path;

use native_tls::{Certificate, HandshakeError, Identity, TlsConnector, TlsStream};

use crate::endpoint::TlsOptions;
use crate::error::SnapcastError;

/// The connector for one TLS endpoint: the system roots plus the CA file when
/// it is set, and the client identity when a pair is set. A file that does
/// not read or parse is [`SnapcastError::TlsConfig`] naming the file.
pub(crate) fn load_connector(tls: &TlsOptions) -> Result<TlsConnector, SnapcastError> {
    let mut builder = TlsConnector::builder();
    if let Some(ca_file) = &tls.ca_file {
        let pem = read_file(ca_file)?;
        let ca = Certificate::from_pem(&pem).map_err(|error| tls_config(ca_file, &error))?;
        builder.add_root_certificate(ca);
    }
    if let Some(client) = &tls.client_cert {
        let cert = read_file(&client.cert_file)?;
        let key = read_file(&client.key_file)?;
        // `native-tls` takes only an unencrypted PKCS#8 key, which is why mbv
        // has no key password (design D5): the message says so.
        let identity =
            Identity::from_pkcs8(&cert, &key).map_err(|error| SnapcastError::TlsConfig {
                detail: format!(
                    "{} with {}: {error} (the key must be an unencrypted PKCS#8 PEM key)",
                    client.cert_file.display(),
                    client.key_file.display()
                ),
            })?;
        builder.identity(identity);
    }
    builder.build().map_err(|error| SnapcastError::TlsConfig {
        detail: error.to_string(),
    })
}

/// Run the TLS handshake on a connected stream, verifying the certificate for
/// `host`. `host` is the bare host — an IPv6 literal without its URL brackets,
/// which OpenSSL verifies only in that form. The stream's read timeout bounds
/// the handshake: a server that stops answering surfaces as `WouldBlock`, and
/// both that and a failed handshake are [`SnapcastError::TlsFailed`].
pub(crate) fn wrap<S: Read + Write>(
    connector: &TlsConnector,
    host: &str,
    stream: S,
) -> Result<TlsStream<S>, SnapcastError> {
    connector.connect(host, stream).map_err(|error| {
        let detail = match error {
            HandshakeError::Failure(error) => error.to_string(),
            HandshakeError::WouldBlock(_) => "the Snapserver did not answer in time".to_owned(),
        };
        tracing::warn!(
            name: "snapcast.worker.tls_failed",
            target: "snapcast",
            error = %detail,
            "TLS handshake failed"
        );
        SnapcastError::TlsFailed { detail }
    })
}

fn read_file(path: &Path) -> Result<Vec<u8>, SnapcastError> {
    std::fs::read(path).map_err(|error| tls_config(path, &error))
}

fn tls_config(path: &Path, error: &dyn std::fmt::Display) -> SnapcastError {
    SnapcastError::TlsConfig {
        detail: format!("{}: {error}", path.display()),
    }
}
