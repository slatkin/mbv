//! The section type's one contract (change
//! `share-tree-accordion-and-view-modes` design D1): a section's row id names
//! that section back, and a row id the other tree minted names no section.

use super::{GuiTreeSection, MoviesTree, ShowsTree};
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
