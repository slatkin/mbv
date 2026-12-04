//! `host_endpoint`'s bracketing contract (PR 1091 review): the endpoint text
//! a `host:port` consumer embeds must disambiguate an IPv6 literal, and must
//! not touch a hostname, an IPv4 address, or an already-bracketed host.

use rstest::rstest;

#[rstest]
#[case::plain_host("snap.example", "snap.example:1704")]
#[case::ipv4("192.168.1.10", "192.168.1.10:1704")]
#[case::ipv6_literal("::1", "[::1]:1704")]
#[case::ipv6_literal_full("fe80::1:2", "[fe80::1:2]:1704")]
#[case::already_bracketed("[::1]", "[::1]:1704")]
fn host_endpoint_brackets_only_an_ipv6_literal(#[case] host: &str, #[case] expected: &str) {
    assert_eq!(mbv_net::host_endpoint(host, 1704), expected);
}
