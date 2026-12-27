//! The section type's one contract (change
//! `share-tree-accordion-and-view-modes` design D1): a section's row id names
//! that section back, and a row id the other tree minted names no section.

use super::{BooksTree, GuiTreeSection, MoviesTree, ShowsTree, band_row};
use crate::gui_core::gui_library::letter_group::GuiLetterGroup;

#[test]
fn a_section_row_id_names_its_section_back() {
    let shows = GuiTreeSection::<ShowsTree>::new(GuiLetterGroup::Df);
    let movies = GuiTreeSection::<MoviesTree>::new(GuiLetterGroup::Df);
    assert_eq!(
        GuiTreeSection::<ShowsTree>::from_row_id(&shows.row_id()),
        Some(shows)
    );
    assert_eq!(
        GuiTreeSection::<MoviesTree>::from_row_id(&movies.row_id()),
        Some(movies)
    );
    assert_eq!(
        GuiTreeSection::<ShowsTree>::from_row_id(&movies.row_id()),
        None
    );
    assert_eq!(
        GuiTreeSection::<MoviesTree>::from_row_id(&shows.row_id()),
        None
    );
}

#[test]
fn accordion_band_rows_mark_letter_group() {
    assert!(band_row(GuiTreeSection::<ShowsTree>::new(GuiLetterGroup::Ac), None).letter_group);
    assert!(band_row(GuiTreeSection::<MoviesTree>::new(GuiLetterGroup::Ac), None).letter_group);
    assert!(
        band_row(
            GuiTreeSection::<BooksTree>::new(GuiLetterGroup::Other),
            None
        )
        .letter_group
    );
}
