//! HTTP logging contract (design.md "Tests"): an agent built from
//! `agent_config` logs `http.request.done`/`http.request.failed` inside an
//! `http.request` span carrying `service`, the method and the path.

use crate::HttpService;
use crate::mock_http::MockHttp;

#[test]
fn failed_request_logs_service_and_status() {
    let mock = MockHttp::new();
    mock.respond(500, "{}");

    let agent = mock.agent_for(HttpService::Emby);
    let lines = mbv_core::applog::test_support::capture_log_lines(|| {
        let error = agent
            .get("http://127.0.0.1:1/Items?api_key=secret")
            .call()
            .expect_err("500 must surface as a status-code error");
        assert!(matches!(error, ureq::Error::StatusCode(500)), "{error}");
    });

    let failed: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("event=http.request.failed"))
        .collect();
    let failed = failed
        .first()
        .unwrap_or_else(|| panic!("no failed line in {lines:?}"));
    assert!(failed.contains("service=emby"), "{failed}");
    assert!(failed.contains("http.response.status_code=500"), "{failed}");
    assert!(failed.contains("http.request.method=GET"), "{failed}");
    // Path only, never the query string: the api_key must not appear.
    assert!(failed.contains("url.path=/Items"), "{failed}");
    assert!(!failed.contains("api_key"), "{failed}");
    assert!(failed.contains("duration_ms="), "{failed}");
    // Span and events share the `http` target, so one LogSpec directive
    // (`http=…`) gates both; the event's `source` is that target.
    assert!(failed.contains("source=http"), "{failed}");
}

/// Contract: a URI ureq rejects before connecting logs its kind, never its
/// query. A path-only server URL yields a request URI that carries the Subsonic
/// token and salt (`mbv-subsonic` auth), so the query must not reach the log.
#[test]
fn bad_uri_failure_logs_no_query_string() {
    let mock = MockHttp::new();
    let agent = mock.agent_for(HttpService::Subsonic);
    let lines = mbv_core::applog::test_support::capture_log_lines(|| {
        let error = agent
            .get("/music/rest/ping.view?u=listener&t=token-value&s=salt-value")
            .call()
            .expect_err("a path-only URI must fail before a request");
        assert!(matches!(error, ureq::Error::BadUri(_)), "{error}");
    });

    let failed = lines
        .iter()
        .find(|line| line.contains("event=http.request.failed"))
        .unwrap_or_else(|| panic!("no failed line in {lines:?}"));
    assert!(failed.contains("bad uri"), "{failed}");
    assert!(
        lines.iter().all(|line| !line.contains("token-value")),
        "{lines:?}"
    );
}
