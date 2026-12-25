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
