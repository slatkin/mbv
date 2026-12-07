//! The transport's own contracts (design D10): the cover width an
//! Audiobookshelf row request asks for, per size class and artwork arm. No
//! request leaves the process.

use super::transport::abs_row_cover_width;
use mbv_images::{RowRendition, RowSize};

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
