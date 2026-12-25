//! Contract tests for the CBZ reader: which entries become pages, the order a
//! reader turns them in, what media type a page carries, and page extraction.
//! Every fixture is a synthetic in-memory ZIP.

use mbv_ebook::{CbzBook, EbookError};
use rstest::rstest;

use crate::zip_bytes;

/// Builds an in-memory CBZ holding `entries`, each entry's bytes being its own
/// path so an extracted page names the page it came from.
fn cbz_bytes(entries: &[&str]) -> Vec<u8> {
    let files: Vec<(&str, &str)> = entries.iter().map(|entry| (*entry, *entry)).collect();
    zip_bytes(&files)
}

/// The page paths of the CBZ holding `entries`.
fn page_paths(entries: &[&str]) -> Vec<String> {
    CbzBook::open(&cbz_bytes(entries))
        .unwrap()
        .pages
        .into_iter()
        .map(|page| page.path)
        .collect()
}

#[rstest]
#[case(&["page10.jpg", "page2.jpg", "page1.jpg"], &["page1.jpg", "page2.jpg", "page10.jpg"])]
#[case(
    &["ch2/p1.jpg", "ch1/p10.jpg", "ch1/p2.jpg", "ch1/p1.jpg"],
    &["ch1/p1.jpg", "ch1/p2.jpg", "ch1/p10.jpg", "ch2/p1.jpg"]
)]
fn pages_sort_by_their_numbers_rather_than_as_strings(
    #[case] entries: &[&str],
    #[case] expected: &[&str],
) {
    assert_eq!(page_paths(entries), expected.to_vec());
}

/// What a comic download leaves beside the scans: a metadata file, a directory
/// entry, dotfiles, and the `AppleDouble` copies macOS stores under `__MACOSX`.
#[test]
fn only_displayable_image_entries_become_pages() {
    let paths = page_paths(&[
        "page1.jpg",
        "notes.txt",
        "ComicInfo.xml",
        "pages/",
        "__MACOSX/._page1.jpg",
        "art/__MACOSX/._page1.jpg",
        ".hidden.jpg",
    ]);

    assert_eq!(paths, ["page1.jpg"]);
}

#[test]
fn a_cbz_opens_with_one_page_per_image() {
    let book = CbzBook::open(&cbz_bytes(&["001.png", "002.png", "003.png"])).unwrap();

    assert_eq!(book.page_count(), 3);
}

#[test]
fn a_page_reads_back_the_bytes_the_archive_holds() {
    let zip = cbz_bytes(&["page1.jpg", "page2.jpg"]);
    let book = CbzBook::open(&zip).unwrap();

    let bytes = book.read_page(&zip, 1).unwrap();

    assert_eq!(String::from_utf8(bytes).unwrap(), "page2.jpg");
}

#[test]
fn a_page_past_the_last_page_is_out_of_range() {
    let zip = cbz_bytes(&["page1.jpg"]);
    let book = CbzBook::open(&zip).unwrap();

    assert!(matches!(
        book.read_page(&zip, 1),
        Err(EbookError::OutOfRange { index: 1, count: 1 })
    ));
}

#[test]
fn an_archive_holding_no_image_opens_with_no_pages() {
    let book = CbzBook::open(&cbz_bytes(&["notes.txt", "ComicInfo.xml"])).unwrap();

    assert_eq!(book.page_count(), 0);
}

#[rstest]
#[case("PAGE.JPG", "image/jpeg")]
#[case("Page.Jpeg", "image/jpeg")]
#[case("Page.Png", "image/png")]
#[case("Art.WebP", "image/webp")]
#[case("Anim.GIF", "image/gif")]
fn an_extension_of_any_case_names_the_media_type(#[case] entry: &str, #[case] media_type: &str) {
    let book = CbzBook::open(&cbz_bytes(&[entry])).unwrap();

    assert_eq!(book.pages[0].media_type, media_type);
}
