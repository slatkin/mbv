//! Host tests of the Settings wire: the request Kotlin sends, the snapshot it
//! gets back, and the error envelope it gets instead of a JNI exception.

use super::{FeedSummary, ServiceStatus, SettingsRequest, SettingsSnapshot, config_json};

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
