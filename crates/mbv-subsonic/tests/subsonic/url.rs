use super::*;

/// The Service password the URL tests authenticate with; every request hashes
/// it beside a fresh salt, so it must never appear on the wire.
const PASSWORD: &str = "sesame";

/// The credential of an owner that holds the password.
fn password_auth() -> SubsonicAuth {
    SubsonicAuth::Password(PASSWORD.into())
}

/// The stream URL asks for the stored file and carries the token and its salt
/// in place of the password.
#[test]
fn stream_url_carries_a_token_and_never_the_password() {
    let url = stream_url(
        "https://music.example",
        "listener",
        &password_auth(),
        "tr-1",
    );
    assert!(url.starts_with("https://music.example/rest/stream.view?"));
    assert!(url.contains("u=listener"));
    assert!(url.contains("&t="));
    assert!(url.contains("&s="));
    assert!(url.contains("&id=tr-1"));
    assert!(url.contains("&format=raw"));
    assert!(!url.contains(PASSWORD));
}

/// Contract: a `Token` credential sends the one pair it holds, and no salt is
/// made for the request (design D6). A Client derives the pair from its own
/// password, so this owner holds no password at all. The fixed pair pins the
/// whole URL byte for byte — its pair order and encoding included (issue #1120).
#[test]
fn stream_url_sends_the_fixed_token_pair_of_a_token_credential() {
    let auth = SubsonicAuth::Token {
        token: "f1xed70ken".into(),
        salt: "abcd1234abcd1234".into(),
    };
    assert_eq!(
        stream_url("https://music.example", "listener", &auth, "tr-1"),
        "https://music.example/rest/stream.view?u=listener&t=f1xed70ken&s=abcd1234abcd1234&v=1.16.1&c=mbv&id=tr-1&format=raw"
    );
}

/// A covered album asks the same way, with the image size and no password.
#[test]
fn cover_art_url_carries_the_id_and_the_size() {
    let url = cover_art_url(
        "https://music.example/",
        "listener",
        &password_auth(),
        "ar-1",
        300,
    );
    assert!(url.starts_with("https://music.example/rest/getCoverArt.view?"));
    assert!(url.contains("&id=ar-1"));
    assert!(url.contains("&size=300"));
    assert!(!url.contains(PASSWORD));
}

/// A cover id may hold characters a query value must escape.
#[test]
fn cover_art_url_encodes_the_cover_id() {
    let url = cover_art_url(
        "https://music.example",
        "listener",
        &password_auth(),
        "al/bum",
        300,
    );
    assert!(url.contains("&id=al%2Fbum"));
}
