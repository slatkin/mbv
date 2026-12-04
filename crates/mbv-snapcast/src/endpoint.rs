//! One Snapserver's address and transport (change `add-snapcast-wss`): the
//! host and control port the worker connects to, and the TLS options that
//! make both the control connection and the local Snapclient's stream
//! secure websockets.

use std::path::PathBuf;

/// The Snapserver a worker connects to: its host, its control port (the HTTP
/// port, or the HTTPS port with TLS), and the TLS options, `None` for a
/// plaintext connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub host: String,
    pub port: u16,
    pub tls: Option<TlsOptions>,
}

impl Endpoint {
    /// The WebSocket URL of the Snapserver's JSON-RPC endpoint: `ws://` for a
    /// plaintext endpoint, `wss://` with TLS. An IPv6 literal host goes in
    /// brackets, as [`mbv_net::host_endpoint`] brackets it, so the URL's
    /// authority stays parseable.
    #[must_use]
    pub fn url(&self) -> String {
        let scheme = if self.tls.is_some() { "wss" } else { "ws" };
        format!(
            "{scheme}://{}/jsonrpc",
            mbv_net::host_endpoint(&self.host, self.port)
        )
    }
}

/// The certificate options of a TLS connection to a Snapserver. The server
/// certificate is always verified: against the system roots, plus `ca_file`
/// when it is set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TlsOptions {
    /// A PEM CA certificate that verifies the Snapserver.
    pub ca_file: Option<PathBuf>,
    /// The client certificate presented when the Snapserver requires one.
    pub client_cert: Option<ClientCert>,
}

/// A PEM client certificate and its unencrypted PKCS#8 key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientCert {
    pub cert_file: PathBuf,
    pub key_file: PathBuf,
}
