use super::*;

/// The token is MD5 of the password followed by the salt, as lowercase
/// hexadecimal. The server recomputes exactly this from the salt in the URL.
#[test]
fn token_is_the_md5_of_password_then_salt() {
    assert_eq!(
        token("sesame", "c19b2d"),
        "26719a1196d2a940705a59634eb18eab"
    );
}

/// A salt belongs to one request: two requests must not share it, or the second
/// token is a replay of the first.
#[test]
fn two_salts_differ() {
    assert_ne!(salt(), salt());
}

/// The salt travels in the URL as text the server hashes with the password, so
/// it is 16 lowercase hexadecimal characters and nothing else.
#[test]
fn salt_is_sixteen_lowercase_hexadecimal_characters() {
    let salt = salt();
    assert_eq!(salt.len(), 16);
    assert!(
        salt.chars()
            .all(|character| "0123456789abcdef".contains(character))
    );
}

/// Contract: a password credential renders as the masking text, so no log line
/// and no error text can hold the password (design D6, D9).
#[test]
fn a_password_credential_debug_prints_the_masking_text() {
    let rendered = format!("{:?}", SubsonicAuth::Password("sesame".into()));
    assert_eq!(rendered, "Password(<redacted>)");
}

/// Contract: a token credential renders as the masking text, so neither the
/// token nor its salt reaches a log line (design D6, D9).
#[test]
fn a_token_credential_debug_prints_the_masking_text() {
    let auth = SubsonicAuth::Token {
        token: "f1xed70ken".into(),
        salt: "abcd1234abcd1234".into(),
    };
    assert_eq!(
        format!("{auth:?}"),
        "Token { token: <redacted>, salt: <redacted> }"
    );
}
