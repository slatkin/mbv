//! Host tests of the Settings wire: the request Kotlin sends, the snapshot it
//! gets back, and the error envelope it gets instead of a JNI exception.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;

use mbv_ctrl::{CtrlCmd, CtrlEvent, CtrlHello};
use mbv_queue::ServiceKind;

use super::{
    FeedSummary, ServiceStatus, SettingsRequest, SettingsSnapshot, config_json, reconcile_at_path,
};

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
fn request_parses_a_remote_service_save() {
    let SettingsRequest::Save(form) = SettingsRequest::parse(
        r#"{"op":"save","service":"subsonic","serverUrl":"https://music.example","username":"me","password":"secret"}"#,
    )
    .expect("a save request parses")
    else {
        panic!("a save op parses as Save");
    };
    assert_eq!(form.service, "subsonic");
    assert_eq!(form.server_url, "https://music.example");
    assert_eq!(form.username, "me");
    assert_eq!(form.password, "secret");
    assert_eq!(form.api_key, "");
}

#[test]
fn request_parses_a_feed_save_with_its_own_fields() {
    let SettingsRequest::Save(form) = SettingsRequest::parse(
        r#"{"op":"save","service":"feeds","name":"Watched","url":"https://example.com/feed","kind":"audio"}"#,
    )
    .expect("a feed save parses")
    else {
        panic!("a save op parses as Save");
    };
    assert_eq!(form.name, "Watched");
    assert_eq!(form.url, "https://example.com/feed");
    assert_eq!(form.kind, "audio");
    assert_eq!(form.server_url, "");
}

#[test]
fn request_parses_a_feed_removal() {
    let SettingsRequest::Remove(form) = SettingsRequest::parse(
        r#"{"op":"remove","service":"feeds","url":"https://example.com/feed"}"#,
    )
    .expect("a remove request parses") else {
        panic!("a remove op parses as Remove");
    };
    assert_eq!(form.service, "feeds");
    assert_eq!(form.url, "https://example.com/feed");
}

#[test]
fn snapshot_json_is_the_kotlin_shape() {
    let snapshot = SettingsSnapshot {
        daemon_tcp_listen: "0.0.0.0:9876".to_string(),
        services: vec![ServiceStatus {
            service: "emby",
            configured: true,
            server_url: "https://emby.example".to_string(),
            account: "me".to_string(),
        }],
        feeds: vec![FeedSummary {
            name: "Watched".to_string(),
            url: "https://example.com/feed".to_string(),
            kind: "video",
        }],
    };
    assert_eq!(
        snapshot.to_json(),
        r#"{"daemonTcpListen":"0.0.0.0:9876","services":[{"service":"emby","configured":true,"serverUrl":"https://emby.example","account":"me"}],"feeds":[{"name":"Watched","url":"https://example.com/feed","kind":"video"}]}"#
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
fn unknown_service_returns_the_error_envelope() {
    assert_eq!(
        error_of(&config_json(r#"{"op":"remove","service":"plex"}"#)),
        "invalid request: config request: unknown Service \"plex\""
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
