//! Host tests of the browse wire: the request Kotlin sends, the page it gets
//! back, and the error envelope it gets instead of a JNI exception.

use super::{BrowsePage, BrowseRequest, ServiceItem, browse_json};
use crate::service::Service;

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
fn request_parses_the_fields_kotlin_sends() {
    let request =
        BrowseRequest::parse(r#"{"service":"subsonic","library":"music","start":40,"limit":20}"#)
            .expect("a full request parses");
    assert_eq!(request.service, Service::Subsonic);
    assert_eq!(request.library.as_deref(), Some("music"));
    assert_eq!(request.start, 40);
    assert_eq!(request.limit, 20);
}

#[test]
fn request_without_a_library_pages_the_first_fifty() {
    let request = BrowseRequest::parse(r#"{"service":"emby"}"#).expect("a bare request parses");
    assert_eq!(request.service, Service::Emby);
    assert_eq!(request.library, None);
    assert_eq!(request.start, 0);
    assert_eq!(request.limit, 50);
}

#[test]
fn request_limit_is_capped() {
    let request =
        BrowseRequest::parse(r#"{"service":"feeds","limit":100000}"#).expect("the request parses");
    assert_eq!(request.limit, 200);
}

#[test]
fn page_json_is_the_kotlin_shape() {
    let page = BrowsePage {
        service: "emby",
        start: 20,
        total: 120,
        items: vec![ServiceItem {
            id: "42".to_string(),
            title: "The Thing".to_string(),
            subtitle: "1982".to_string(),
            kind: "movie",
            is_folder: false,
            image_url: String::new(),
        }],
    };
    assert_eq!(
        page.to_json(),
        r#"{"service":"emby","start":20,"total":120,"items":[{"id":"42","title":"The Thing","subtitle":"1982","kind":"movie","isFolder":false,"imageUrl":""}]}"#
    );
}

#[test]
fn malformed_request_returns_the_error_envelope() {
    assert!(
        error_of(&browse_json(r#"{"service":"#)).starts_with("invalid request: browse request: ")
    );
}

#[test]
fn unknown_service_returns_the_error_envelope() {
    assert_eq!(
        error_of(&browse_json(r#"{"service":"plex"}"#)),
        "invalid request: browse request: unknown Service \"plex\""
    );
}
