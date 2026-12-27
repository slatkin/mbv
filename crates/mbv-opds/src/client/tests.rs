//! Unit tests for the client's request policy: what the agent it builds bounds,
//! which a caller cannot see through the client's public surface.

use super::*;

/// PR #1166 review: the agent carried no connect and no total timeout, so a
/// server that accepted a connection and never answered held the request
/// forever.
#[test]
fn the_agent_bounds_connecting_and_each_request() {
    let client = OpdsClient::new("http://127.0.0.1:8080/opds", "user", "secret");
    let timeouts = client.agent.config().timeouts();

    assert_eq!(timeouts.connect, Some(OpdsClient::CONNECT_TIMEOUT));
    assert_eq!(timeouts.global, Some(OpdsClient::REQUEST_TIMEOUT));
}

/// PR #1166 review: following the redirects here made [`OpdsClient::follow`]
/// dispatch every hop with the agent's 30 s global timeout, so a request that
/// redirected five times could take 180 s. The request carries one deadline and
/// hands each hop the time that is left; a budget already spent sends no hop,
/// which is the failure a chain that outlived the request reports.
#[test]
fn a_spent_budget_sends_no_hop() {
    let error = time_left(Some(Instant::now()), Some(OpdsClient::REQUEST_TIMEOUT))
        .expect_err("a spent budget fails the request");

    assert_eq!(
        error.to_string(),
        "the OPDS request failed: the request took longer than 30 s"
    );
}

/// The bound one hop is dispatched with: the time the request has left, and
/// none at all on the one request with no total limit.
#[test]
fn a_hop_is_dispatched_with_the_time_the_request_has_left() {
    let deadline = Instant::now() + OpdsClient::REQUEST_TIMEOUT;

    let left = time_left(Some(deadline), Some(OpdsClient::REQUEST_TIMEOUT));
    let unbounded = time_left(None, None);

    assert!(
        matches!(unbounded, Ok(None)),
        "a download carries no total limit"
    );
    assert!(
        left.is_ok_and(|left| left.is_some_and(|left| left <= OpdsClient::REQUEST_TIMEOUT)),
        "a hop never takes more than the request's whole budget"
    );
}
