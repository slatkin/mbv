//! Unit tests of the reader's window wiring (design D4, D8 of
//! `add-opds-ebook-reader`): the mappings the mount and the progress sink make,
//! with no window, clock, or core behind them.

use std::sync::Arc;

use mbv_client_core::OpdsReadingPosition;
use mbv_ebook::EbookError;
use mbv_opds::BookFormat;

use super::{blocked, progress_command};
use crate::bridge::frame::reader::GuiReaderBook;
use crate::gui_core::GuiReaderCommand;
use crate::window::components::reader::{PageBlock, ReadingProgress};

/// Contract (design D8): a chapter position reports the spine document and the
/// fraction of its scroll range, and the book's percentage with them, so the
/// core records what the reader showed.
#[test]
fn a_chapter_position_reports_its_document_and_fraction() {
    let progress = ReadingProgress {
        position: OpdsReadingPosition::Chapter {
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
        position: OpdsReadingPosition::Page { page_idx: 42 },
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

/// Contract (design D6): a book the host could not open paints the reason the
/// host gave — the reader's own sentence for a PDF that asks for a password,
/// and the format reader's words for a container that does not parse.
#[test]
fn an_open_failure_paints_the_reason_the_host_gave() {
    let book = pdf_book();

    assert_eq!(
        block_of(&blocked(&book, &EbookError::EncryptedPdf)),
        Some(&PageBlock::Encrypted),
        "an encrypted PDF says it wants a password"
    );
    assert_eq!(
        block_of(&blocked(
            &book,
            &EbookError::InvalidPdf {
                detail: "the document is not a readable PDF".to_owned(),
            }
        )),
        Some(&PageBlock::Unreadable {
            detail: "invalid PDF: the document is not a readable PDF".to_owned(),
        }),
        "another failure says what went wrong"
    );
}

/// A book row for a PDF, as the core hands the reader one.
fn pdf_book() -> GuiReaderBook {
    GuiReaderBook {
        book_id: "book-1".to_owned(),
        title: "Fixture".to_owned(),
        format: BookFormat::Pdf,
        bytes: Arc::new(Vec::new()),
    }
}

/// The reason the page document in `book` paints.
fn block_of(book: &crate::window::components::reader::ReaderBook) -> Option<&PageBlock> {
    match book {
        crate::window::components::reader::ReaderBook::Pages(document) => document.block(),
        crate::window::components::reader::ReaderBook::Epub(_) => None,
    }
}
