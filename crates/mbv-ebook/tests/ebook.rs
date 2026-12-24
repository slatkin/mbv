//! Contract tests for the ebook crate as a whole: what every failure says. The
//! EPUB and CBZ contract tests sit in the submodules beside this file. Every
//! fixture is a synthetic in-memory ZIP: no test reads a file or reaches a
//! server.

use std::io::{self, Cursor, Write};

use image::ImageError;
use mbv_ebook::EbookError;
use rstest::rstest;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

mod ebook {
    mod cbz;
    mod epub;
    mod pdf;
}

/// Builds an in-memory ZIP holding `entries` as UTF-8 files.
fn zip_bytes(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (path, contents) in entries {
        writer.start_file(*path, options).unwrap();
        writer.write_all(contents.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[rstest]
#[case(
    EbookError::Io(io::Error::other("disk gone")),
    "ebook storage failed: disk gone"
)]
#[case(
    EbookError::Zip(ZipError::FileNotFound),
    "the ebook archive is unreadable: specified file not found in archive"
)]
#[case(
    EbookError::Xml { detail: "unclosed element".to_owned() },
    "invalid ebook XML: unclosed element"
)]
#[case(
    EbookError::InvalidEpub { detail: "no container".to_owned() },
    "invalid EPUB: no container"
)]
#[case(EbookError::EncryptedPdf, "the PDF is password protected")]
#[case(
    EbookError::InvalidPdf { detail: "no trailer".to_owned() },
    "invalid PDF: no trailer"
)]
#[case(
    EbookError::InvalidCbz { detail: "no pages".to_owned() },
    "invalid CBZ: no pages"
)]
#[case(
    EbookError::ImageEncode(ImageError::IoError(io::Error::other("png"))),
    "image encoding failed: png"
)]
#[case(
    EbookError::OutOfRange { index: 7, count: 3 },
    "page 7 is past the last page (3 pages)"
)]
fn every_error_explains_the_failure(#[case] error: EbookError, #[case] expected: &str) {
    assert_eq!(error.to_string(), expected);
}
