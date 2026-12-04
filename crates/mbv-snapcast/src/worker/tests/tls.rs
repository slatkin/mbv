//! The control connection's TLS contracts (change `add-snapcast-wss`, design
//! D10), owned by the connection layer: a Snapserver whose certificate chains
//! to the configured CA completes the upgrade and the version handshake, the
//! same server without that CA is refused, and a certificate file that does
//! not load is reported as itself. The TLS runs over an in-memory socket pair
//! against a `native-tls` acceptor with a certificate generated here: no
//! listener, no port, and no file.

use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread;

use native_tls::{Certificate, Identity, TlsAcceptor, TlsConnector};
use openssl::asn1::Asn1Time;
use openssl::bn::BigNum;
use openssl::ec::{EcGroup, EcKey};
use openssl::hash::MessageDigest;
use openssl::nid::Nid;
use openssl::pkey::{PKey, Private};
use openssl::x509::extension::{BasicConstraints, SubjectAlternativeName};
use openssl::x509::{X509Builder, X509Name, X509NameBuilder, X509NameRef};
use serde_json::{Value, json};
use tungstenite::Message;
use tungstenite::client::IntoClientRequest;

use crate::endpoint::{Endpoint, TlsOptions};
use crate::error::SnapcastError;
use crate::rpc::RpcRequests;
use crate::worker::handshake::{connect, upgrade, version_handshake};
use crate::worker::tls::load_connector;

/// The host name the test server's certificate names.
const SERVER_NAME: &str = "snapserver.test";

/// A test CA and a server certificate it signed for [`SERVER_NAME`], in PEM.
struct TestPki {
    ca: Vec<u8>,
    server_cert: Vec<u8>,
    server_key: Vec<u8>,
}

fn p256_key() -> PKey<Private> {
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap();
    PKey::from_ec_key(EcKey::generate(&group).unwrap()).unwrap()
}

fn name(common_name: &str) -> X509Name {
    let mut name = X509NameBuilder::new().unwrap();
    name.append_entry_by_text("CN", common_name).unwrap();
    name.build()
}

/// A certificate builder for `subject`, issued by `issuer`, over `key`'s
/// public half, valid for one day.
fn cert_builder(
    subject: &X509NameRef,
    issuer: &X509NameRef,
    key: &PKey<Private>,
    serial: u32,
) -> X509Builder {
    let mut builder = X509Builder::new().unwrap();
    builder.set_version(2).unwrap();
    builder
        .set_serial_number(&BigNum::from_u32(serial).unwrap().to_asn1_integer().unwrap())
        .unwrap();
    builder.set_subject_name(subject).unwrap();
    builder.set_issuer_name(issuer).unwrap();
    builder.set_pubkey(key).unwrap();
    builder
        .set_not_before(&Asn1Time::days_from_now(0).unwrap())
        .unwrap();
    builder
        .set_not_after(&Asn1Time::days_from_now(1).unwrap())
        .unwrap();
    builder
}

fn test_pki() -> TestPki {
    let ca_key = p256_key();
    let ca_name = name("mbv test CA");
    let mut ca = cert_builder(&ca_name, &ca_name, &ca_key, 1);
    ca.append_extension(BasicConstraints::new().critical().ca().build().unwrap())
        .unwrap();
    ca.sign(&ca_key, MessageDigest::sha256()).unwrap();
    let ca = ca.build();
    let server_key = p256_key();
    let mut server = cert_builder(&name(SERVER_NAME), ca.subject_name(), &server_key, 2);
    let san = SubjectAlternativeName::new()
        .dns(SERVER_NAME)
        .build(&server.x509v3_context(Some(&ca), None))
        .unwrap();
    server.append_extension(san).unwrap();
    server.sign(&ca_key, MessageDigest::sha256()).unwrap();
    TestPki {
        ca: ca.to_pem().unwrap(),
        server_cert: server.build().to_pem().unwrap(),
        server_key: server_key.private_key_to_pem_pkcs8().unwrap(),
    }
}

/// The Snapserver half on its own thread: accept TLS with the server
/// certificate, accept the WebSocket upgrade, and answer the first request
/// with RPC version 23. A client that refuses the certificate ends the
/// accept, and the thread with it.
fn serve_version(stream: UnixStream, pki: &TestPki) -> thread::JoinHandle<()> {
    let identity = Identity::from_pkcs8(&pki.server_cert, &pki.server_key).unwrap();
    let acceptor = TlsAcceptor::new(identity).unwrap();
    thread::spawn(move || {
        let Ok(tls) = acceptor.accept(stream) else {
            return;
        };
        let Ok(mut socket) = tungstenite::accept(tls) else {
            return;
        };
        let Ok(Message::Text(text)) = socket.read() else {
            return;
        };
        let id = serde_json::from_str::<Value>(&text).unwrap()["id"].clone();
        let reply = json!({"id": id, "jsonrpc": "2.0", "result": {"major": 23, "minor": 0}});
        let _ = socket.send(Message::Text(reply.to_string().into()));
    })
}

/// Run the TLS handshake, the WebSocket upgrade, and the version handshake
/// against a test server holding `pki`'s certificate, through `connector`.
fn version_over_tls(pki: &TestPki, connector: &TlsConnector) -> Result<(), SnapcastError> {
    let (client, server) = UnixStream::pair().unwrap();
    let server = serve_version(server, pki);
    let request = format!("wss://{SERVER_NAME}:1788/jsonrpc")
        .into_client_request()
        .unwrap();
    let result = upgrade(request, SERVER_NAME, client, Some(connector))
        .and_then(|mut socket| version_handshake(&mut socket, &mut RpcRequests::new()));
    server.join().unwrap();
    result
}

#[test]
fn a_server_signed_by_the_configured_ca_completes_the_handshake() {
    let pki = test_pki();
    let connector = TlsConnector::builder()
        .add_root_certificate(Certificate::from_pem(&pki.ca).unwrap())
        .build()
        .unwrap();

    assert_eq!(version_over_tls(&pki, &connector), Ok(()));
}

/// Verification is on with no CA file: a server that chains to no system root
/// is refused before any JSON-RPC request is sent.
#[test]
fn an_untrusted_server_is_a_tls_failure() {
    let connector = load_connector(&TlsOptions::default()).unwrap();

    assert!(matches!(
        version_over_tls(&test_pki(), &connector),
        Err(SnapcastError::TlsFailed { .. })
    ));
}

/// A missing CA file is reported as a certificate file problem before any
/// connect, not as a server failure.
#[test]
fn a_missing_ca_file_is_a_tls_config_error() {
    let endpoint = Endpoint {
        host: SERVER_NAME.to_owned(),
        port: 1788,
        tls: Some(TlsOptions {
            ca_file: Some(PathBuf::from("/nonexistent/mbv-test-ca.pem")),
            client_cert: None,
        }),
    };

    assert!(matches!(
        connect(&endpoint),
        Err(SnapcastError::TlsConfig { .. })
    ));
}
