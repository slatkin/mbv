use super::*;

/// The suffix the server reports for a stored file names the content type a
/// Cast receiver is given; an unknown or missing suffix falls back to
/// `audio/mpeg` (design D11).
#[rstest::rstest]
#[case::mp3(Some("mp3"), "audio/mpeg")]
#[case::flac(Some("flac"), "audio/flac")]
#[case::ogg(Some("ogg"), "audio/ogg")]
#[case::opus(Some("opus"), "audio/ogg")]
#[case::m4a(Some("m4a"), "audio/mp4")]
#[case::mp4(Some("mp4"), "audio/mp4")]
#[case::aac(Some("aac"), "audio/aac")]
#[case::wav(Some("wav"), "audio/wav")]
#[case::upper_case(Some("FLAC"), "audio/flac")]
#[case::unknown(Some("ape"), "audio/mpeg")]
#[case::missing(None, "audio/mpeg")]
fn a_stored_file_suffix_names_the_receiver_content_type(
    #[case] suffix: Option<&str>,
    #[case] expected: &str,
) {
    assert_eq!(suffix_content_type(suffix), expected);
}
