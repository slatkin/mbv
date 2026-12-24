//! Unit tests of the reader's window wiring (design D4, D8 of
//! `add-opds-ebook-reader`): the mappings the mount and the progress sink make,
//! with no window, clock, or core behind them.

use mbv_client_core::OpdsReadingPosition;
use mbv_ebook::BookFormat;
use mbv_opds::BookFormat as OpdsBookFormat;

use super::{ebook_format, progress_command};
use crate::gui_core::GuiReaderCommand;
use crate::window::components::reader::{ReadingPosition, ReadingProgress};

/// Contract (design D8): a chapter position reports the spine document and the
/// fraction of its scroll range, and the book's percentage with them, so the
/// core records what the reader showed.
#[test]
fn a_chapter_position_reports_its_document_and_fraction() {
    let progress = ReadingProgress {
        position: ReadingPosition::Chapter {
            spine_idx: 4,
            scroll_fraction: 0.25,
        },
        percentage: 0.375,
    };
    assert_eq!(
        progress_command(progress),
        GuiReaderCommand::ReportProgress {
            position: OpdsReadingPosition::Chapter {
                spine_idx: 4,
                scroll_fraction: 0.25,
            },
            percentage: 0.375,
        }
    );
}

/// Contract (design D8): a page position reports its page, so a PDF or CBZ
/// opens where its reader left it.
#[test]
fn a_page_position_reports_its_page() {
    let progress = ReadingProgress {
        position: ReadingPosition::Page { page_idx: 42 },
        percentage: 0.5,
    };
    assert_eq!(
        progress_command(progress),
        GuiReaderCommand::ReportProgress {
            position: OpdsReadingPosition::Page { page_idx: 42 },
            percentage: 0.5,
        }
    );
}

/// Contract (design D6): every format the catalog offers opens the host's own
/// reader for it, so an EPUB is never painted as pages or a page book as prose.
#[test]
fn every_catalog_format_maps_to_the_hosts_own() {
    assert_eq!(ebook_format(OpdsBookFormat::Epub), BookFormat::Epub);
    assert_eq!(ebook_format(OpdsBookFormat::Cbz), BookFormat::Cbz);
    assert_eq!(ebook_format(OpdsBookFormat::Pdf), BookFormat::Pdf);
}
