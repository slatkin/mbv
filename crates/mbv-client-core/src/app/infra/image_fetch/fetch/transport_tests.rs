//! The transport's own contracts (design D10): the cover width an
//! Audiobookshelf row request asks for, per size class and artwork arm. No
//! request leaves the process.

use super::transport::{FetchedBytes, abs_row_cover_width, fetch_image_bytes};
use mbv_images::{ImageFetchReq, ImageRendition, ImageSource, RowRendition, RowSize};

fn file_request(path: &std::path::Path) -> ImageFetchReq {
    ImageFetchReq {
        cache_key: "filesystem-test-cover".to_owned(),
        item_id: String::new(),
        series_id: String::new(),
        types: Vec::new(),
        source: ImageSource::File {
            path: path.to_string_lossy().into_owned(),
        },
        rendition: ImageRendition::Hero,
    }
}

/// PR 1174 review: a Filesystem cover is read from its file on every fetch, so
/// a replaced cover.jpg shows its new bytes. The loader keeps no disk cache.
#[test]
fn a_replaced_filesystem_cover_shows_its_new_bytes() {
    let dir = std::env::temp_dir().join(format!("mbv-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let path = dir.join("cover.jpg");
    std::fs::write(&path, b"first").expect("write first cover");
    let _first = fetch_image_bytes(file_request(&path), "", "", None, None);
    std::fs::write(&path, b"second").expect("replace cover");
    let second = fetch_image_bytes(file_request(&path), "", "", None, None);
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(second, FetchedBytes::Bytes(b"second".to_vec()));
}

/// Design D10: each size class asks twice its painted box's width, and a
/// podcast's Square arm asks a different width than a book's.
#[rstest::rstest]
#[case::compact_book(RowSize::Compact, false, 128)]
#[case::compact_podcast(RowSize::Compact, true, 72)]
#[case::large_podcast(RowSize::Large, true, 192)]
#[case::tile(RowSize::Tile, false, 400)]
fn an_abs_row_cover_asks_the_width_its_size_class_needs(
    #[case] size: RowSize,
    #[case] square: bool,
    #[case] width: u32,
) {
    let row = RowRendition {
        size,
        square,
        emby: None,
    };

    assert_eq!(abs_row_cover_width(&row), width);
}
