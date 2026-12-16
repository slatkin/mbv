//! Host tests of the Settings wire: the request Kotlin sends, the snapshot it
//! gets back, and the error envelope it gets instead of a JNI exception.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;

use mbv_ctrl::{CtrlCmd, CtrlEvent, CtrlHello};
use mbv_queue::ServiceKind;

use super::{EmbyStatus, SettingsRequest, SettingsSnapshot, config_json, reconcile_at_path};

/// The single `error` string of an envelope, checked to be the only key.
fn error_of(envelope: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(envelope).expect("the envelope is JSON");
    let fields = value.as_object().expect("the envelope is an object");
    assert_eq!(fields.len(), 1);
    value["error"]
        .as_str()
        .expect("the envelope carries an error")
        .to_string()
}

#[test]
fn request_parses_an_emby_save() {
    let SettingsRequest::Save(form) = SettingsRequest::parse(
        r#"{"op":"save","serverUrl":"https://emby.example","username":"me","password":"secret"}"#,
    )
    .expect("a save request parses") else {
        panic!("a save op parses as Save");
    };
    assert_eq!(form.server_url, "https://emby.example");
    assert_eq!(form.username, "me");
    assert_eq!(form.password, "secret");
}

#[test]
fn request_parses_a_remove() {
    assert!(matches!(
        SettingsRequest::parse(r#"{"op":"remove"}"#).expect("a remove request parses"),
        SettingsRequest::Remove
    ));
}

#[test]
fn request_parses_a_snapshot() {
    assert!(matches!(
        SettingsRequest::parse(r#"{"op":"snapshot"}"#).expect("a snapshot request parses"),
        SettingsRequest::Snapshot
    ));
}

#[test]
fn snapshot_json_is_the_kotlin_shape() {
    let snapshot = SettingsSnapshot {
        daemon_tcp_listen: "0.0.0.0:9876".to_string(),
        emby: EmbyStatus {
            configured: true,
            server_url: "https://emby.example".to_string(),
            account: "me".to_string(),
        },
    };
    assert_eq!(
        snapshot.to_json(),
        r#"{"daemonTcpListen":"0.0.0.0:9876","emby":{"configured":true,"serverUrl":"https://emby.example","account":"me"}}"#
    );
}

#[test]
fn malformed_request_returns_the_error_envelope() {
    assert!(error_of(&config_json(r#"{"op":"#)).starts_with("invalid request: config request: "));
}

#[test]
fn unknown_op_returns_the_error_envelope() {
    assert!(
        error_of(&config_json(r#"{"op":"reboot"}"#))
            .starts_with("invalid request: config request: ")
    );
}

#[test]
fn reconcile_at_path_exchanges_hello_and_applies_emby_setup() {
    let dir = std::env::temp_dir().join(format!(
        "mbv-android-reconcile-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir created");
    let socket_path = dir.join("ctrl.sock");
    let listener = UnixListener::bind(&socket_path).expect("listener bound");

    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("client connected");
        let mut writer = stream.try_clone().expect("stream cloned");
        let hello = serde_json::to_string(&CtrlEvent::Hello(CtrlHello::current()))
            .expect("hello serialized");
        writeln!(writer, "{hello}").expect("hello written");
        writer.flush().expect("hello flushed");

        let mut lines = BufReader::new(stream).lines();
        let client_hello = lines
            .next()
            .expect("client hello line")
            .expect("client hello read");
        assert!(matches!(
            serde_json::from_str::<CtrlCmd>(&client_hello).expect("client hello parses"),
            CtrlCmd::Hello(_)
        ));

        let cmd_line = lines.next().expect("command line").expect("command read");
        assert!(matches!(
            serde_json::from_str::<CtrlCmd>(&cmd_line).expect("command parses"),
            CtrlCmd::ApplyServiceSetup {
                kind: ServiceKind::Emby,
                revision: 3,
            }
        ));

        let ack = serde_json::to_string(&CtrlEvent::ServiceSetupApplied {
            kind: ServiceKind::Emby,
            revision: 3,
        })
        .expect("ack serialized");
        writeln!(writer, "{ack}").expect("ack written");
        writer.flush().expect("ack flushed");
    });

    reconcile_at_path(&socket_path, ServiceKind::Emby, 3).expect("reconcile succeeds");
    server.join().expect("mock daemon thread joined");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reconcile_at_path_reports_error_when_socket_is_missing() {
    let missing =
        std::env::temp_dir().join(format!("mbv-android-missing-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&missing);
    assert!(reconcile_at_path(&missing, ServiceKind::Emby, 1).is_err());
}
