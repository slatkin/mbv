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
