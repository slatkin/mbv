//! Contract tests for the EPUB structure reader, the format mapping, and the
//! error messages. Every fixture is a synthetic in-memory ZIP: no test reads a
//! file or reaches a server.

use std::io::{self, Cursor, Write};

use image::ImageError;
use mbv_ebook::epub::{EpubBook, resolve_relative_path};
use mbv_ebook::{BookFormat, EbookError};
use rstest::rstest;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// The first chapter every fixture carries.
const CHAPTER_1: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Kindling</title></head>
<body><h1>One</h1><p>The house on the hill was quiet.</p></body></html>"#;

/// The second chapter every fixture carries.
const CHAPTER_2: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Kindling</title></head>
<body><h1>Two</h1><p>Nobody came up the hill.</p></body></html>"#;

/// The cover resource every fixture carries. Its contents never matter: no
/// test decodes an image.
const COVER: &str = "png bytes";

/// A `META-INF/container.xml` naming `opf_path` as the package document.
fn container_xml(opf_path: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="{opf_path}" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#
    )
}

/// The package document every fixture carries: three manifest items with one
/// nested href, two spine entries with the second marked non-linear, and the
/// metadata a reader displays. The title carries a predefined entity and the
/// second creator a character reference, both of which the parser unescapes.
fn opf() -> String {
    r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="bookid">urn:uuid:1f2a9c3e</dc:identifier>
    <dc:title>Kindling &amp; Ash</dc:title>
    <dc:creator>Ada Ferrer</dc:creator>
    <dc:creator>Bo&#32;Lindqvist</dc:creator>
    <dc:language>en</dc:language>
  </metadata>
  <manifest>
    <item id="cover" href="images/cover.png" media-type="image/png"/>
    <item id="c1" href="text/chapter1.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="chapter2.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine>
    <itemref idref="c1"/>
    <itemref idref="c2" linear="no"/>
  </spine>
</package>"#
        .to_owned()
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

/// A complete minimal EPUB with its package document at `OEBPS/content.opf`.
fn minimal_epub() -> Vec<u8> {
    let container = container_xml("OEBPS/content.opf");
    let package = opf();
    zip_bytes(&[
        ("mimetype", "application/epub+zip"),
        ("META-INF/container.xml", container.as_str()),
        ("OEBPS/content.opf", package.as_str()),
        ("OEBPS/text/chapter1.xhtml", CHAPTER_1),
        ("OEBPS/chapter2.xhtml", CHAPTER_2),
        ("OEBPS/images/cover.png", COVER),
    ])
}

/// `minimal_epub`, opened.
fn open_minimal_epub() -> EpubBook {
    EpubBook::open(&minimal_epub()).unwrap()
}

#[test]
fn opening_a_minimal_epub_names_the_package_document() {
    assert_eq!(open_minimal_epub().opf_path, "OEBPS/content.opf");
}

#[test]
fn the_manifest_lists_every_resource_with_its_href_resolved() {
    let book = open_minimal_epub();

    assert_eq!(book.manifest.len(), 3);
    assert_eq!(book.manifest[0].id, "cover");
    assert_eq!(book.manifest[0].href, "OEBPS/images/cover.png");
    assert_eq!(book.manifest[0].media_type, "image/png");
    assert_eq!(book.manifest[1].href, "OEBPS/text/chapter1.xhtml");
    assert_eq!(book.manifest[1].media_type, "application/xhtml+xml");
    assert_eq!(book.manifest[2].href, "OEBPS/chapter2.xhtml");
}

#[test]
fn the_spine_keeps_the_reading_order_and_the_linear_flags() {
    let book = open_minimal_epub();

    assert_eq!(book.spine.len(), 2);
    assert_eq!(book.spine[0].idref, "c1");
    assert_eq!(book.spine[0].href, "OEBPS/text/chapter1.xhtml");
    assert_eq!(book.spine[0].media_type, "application/xhtml+xml");
    assert!(book.spine[0].linear);
    assert_eq!(book.spine[1].idref, "c2");
    assert!(!book.spine[1].linear);
}

#[test]
fn the_metadata_carries_what_a_reader_displays() {
    let book = open_minimal_epub();

    assert_eq!(book.metadata.title, "Kindling & Ash");
    assert_eq!(book.metadata.authors, ["Ada Ferrer", "Bo Lindqvist"]);
    assert_eq!(book.metadata.language.as_deref(), Some("en"));
    assert_eq!(
        book.metadata.identifier.as_deref(),
        Some("urn:uuid:1f2a9c3e")
    );
}

#[rstest]
#[case("OEBPS", "chapter1.xhtml", "OEBPS/chapter1.xhtml")]
#[case("OEBPS", "./chapter1.xhtml", "OEBPS/chapter1.xhtml")]
#[case("OEBPS", "images/cover.png", "OEBPS/images/cover.png")]
#[case("OEBPS/text", "chapter1.xhtml", "OEBPS/text/chapter1.xhtml")]
#[case("OEBPS/text", "../images/cover.png", "OEBPS/images/cover.png")]
#[case("OEBPS/text/deep", "../../content.opf", "OEBPS/content.opf")]
#[case("", "content.opf", "content.opf")]
fn relative_paths_resolve_against_the_base_directory(
    #[case] base_dir: &str,
    #[case] relative: &str,
    #[case] expected: &str,
) {
    assert_eq!(resolve_relative_path(base_dir, relative), expected);
}

#[test]
fn a_spine_resource_is_extracted_from_the_archive() {
    let zip = minimal_epub();
    let book = EpubBook::open(&zip).unwrap();

    let chapter = book.read_resource(&zip, &book.spine[0].href).unwrap();

    assert_eq!(String::from_utf8(chapter).unwrap(), CHAPTER_1);
}

#[test]
fn a_resource_the_archive_does_not_hold_reports_a_zip_miss() {
    let zip = minimal_epub();
    let book = EpubBook::open(&zip).unwrap();

    let resource = book.read_resource(&zip, "OEBPS/missing.xhtml");

    assert!(matches!(
        resource,
        Err(EbookError::Zip(ZipError::FileNotFound))
    ));
}

#[test]
fn an_archive_without_a_container_document_is_not_an_epub() {
    let zip = zip_bytes(&[("OEBPS/content.opf", "")]);

    assert!(matches!(
        EpubBook::open(&zip),
        Err(EbookError::InvalidEpub { .. })
    ));
}

#[test]
fn a_container_naming_an_absent_package_document_is_invalid() {
    let container = container_xml("OEBPS/absent.opf");
    let zip = zip_bytes(&[("META-INF/container.xml", container.as_str())]);

    assert!(matches!(
        EpubBook::open(&zip),
        Err(EbookError::InvalidEpub { .. })
    ));
}

#[rstest]
#[case("application/epub+zip", Some(BookFormat::Epub))]
#[case("application/epub+zip; charset=utf-8", Some(BookFormat::Epub))]
#[case("Application/EPUB+Zip", Some(BookFormat::Epub))]
#[case("application/vnd.comicbook+zip", Some(BookFormat::Cbz))]
#[case("application/x-cbz", Some(BookFormat::Cbz))]
#[case("application/pdf", Some(BookFormat::Pdf))]
#[case("application/x-mobipocket-ebook", None)]
#[case("", None)]
fn book_format_from_mime(#[case] mime: &str, #[case] expected: Option<BookFormat>) {
    assert_eq!(BookFormat::from_mime(mime), expected);
}

#[test]
fn epub_outranks_cbz_which_outranks_pdf() {
    assert!(BookFormat::Epub.priority() < BookFormat::Cbz.priority());
    assert!(BookFormat::Cbz.priority() < BookFormat::Pdf.priority());
}

#[rstest]
#[case(BookFormat::Epub, "epub")]
#[case(BookFormat::Cbz, "cbz")]
#[case(BookFormat::Pdf, "pdf")]
fn the_slug_and_the_extension_name_the_format(#[case] format: BookFormat, #[case] expected: &str) {
    assert_eq!(format.slug(), expected);
    assert_eq!(format.extension(), expected);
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
