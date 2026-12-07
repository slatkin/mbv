use super::*;

/// The stream URL asks for the stored file and carries the token and its salt
/// in place of the password.
#[test]
fn stream_url_carries_a_token_and_never_the_password() {
    let url = stream_url("https://music.example", "listener", "sesame", "tr-1");
    assert!(url.starts_with("https://music.example/rest/stream.view?"));
    assert!(url.contains("u=listener"));
    assert!(url.contains("&t="));
    assert!(url.contains("&s="));
    assert!(url.contains("&id=tr-1"));
    assert!(url.contains("&format=raw"));
    assert!(!url.contains("sesame"));
}

/// A covered album asks the same way, with the image size and no password.
#[test]
fn cover_art_url_carries_the_id_and_the_size() {
    let url = cover_art_url("https://music.example/", "listener", "sesame", "ar-1", 300);
    assert!(url.starts_with("https://music.example/rest/getCoverArt.view?"));
    assert!(url.contains("&id=ar-1"));
    assert!(url.contains("&size=300"));
    assert!(!url.contains("sesame"));
}

/// A cover id may hold characters a query value must escape.
#[test]
fn cover_art_url_encodes_the_cover_id() {
    let url = cover_art_url("https://music.example", "listener", "sesame", "al/bum", 300);
    assert!(url.contains("&id=al%2Fbum"));
}
