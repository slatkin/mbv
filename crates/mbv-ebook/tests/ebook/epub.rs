//! Contract tests for the EPUB structure reader: the container document, the
//! package manifest and spine, and the resources a book holds. The chapter
//! converter's contract lives in `epub::xhtml`, and the table of contents' in
//! `epub::toc`. Every fixture is a synthetic in-memory ZIP: no test reads a
//! file or reaches a server.

use mbv_ebook::EbookError;
use mbv_ebook::epub::{EpubBook, resolve_relative_path};
use rstest::rstest;
use zip::result::ZipError;

use crate::zip_bytes;

mod toc;
mod xhtml;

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
/// Review finding 4: a leading `/` names the archive root, not `base_dir`.
#[case("OEBPS/text", "/OEBPS/images/x.png", "OEBPS/images/x.png")]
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

/// An EPUB whose package document is `opf`, holding `entries` alongside it.
fn epub_holding(opf: &str, entries: &[(&str, &str)]) -> Vec<u8> {
    let container = container_xml("OEBPS/content.opf");
    let mut all: Vec<(&str, &str)> = vec![
        ("mimetype", "application/epub+zip"),
        ("META-INF/container.xml", &container),
        ("OEBPS/content.opf", opf),
    ];
    all.extend_from_slice(entries);
    zip_bytes(&all)
}

/// Review finding 1: a book that IRI-escapes its hrefs names an entry with a
/// space in it, while the ZIP stores the decoded name.
#[test]
fn a_percent_encoded_manifest_href_names_the_decoded_entry() {
    let opf = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
  <manifest>
    <item id="c1" href="Text/chapter%201.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine><itemref idref="c1"/></spine>
</package>"#;
    let zip = epub_holding(opf, &[("OEBPS/Text/chapter 1.xhtml", CHAPTER_1)]);
    let book = EpubBook::open(&zip).unwrap();
    assert_eq!(book.spine[0].href, "OEBPS/Text/chapter 1.xhtml");
    let chapter = book.read_resource(&zip, &book.spine[0].href).unwrap();
    assert_eq!(String::from_utf8(chapter).unwrap(), CHAPTER_1);
}

/// Review finding 2, package half: a truncated OPF yielded the spine it had
/// read so far instead of failing.
#[test]
fn a_truncated_package_document_is_an_xml_error() {
    let opf = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
  <manifest>
    <item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>"#;
    let zip = epub_holding(opf, &[("OEBPS/text/ch1.xhtml", CHAPTER_1)]);

    assert!(matches!(EpubBook::open(&zip), Err(EbookError::Xml { .. })));
}

/// Regression (PR #1166 manual testing): an unread EPUB opens at its first
/// content chapter, skipping leading Calibre cover and front-matter pages while
/// keeping exact spine indices.
#[test]
fn content_start_skips_calibre_front_matter_to_first_content_chapter() {
    let opf = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Sample</dc:title>
    <dc:creator>Katherine Addison</dc:creator>
  </metadata>
  <manifest>
    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
    <item id="titlepage" href="titlepage.xhtml" media-type="application/xhtml+xml"/>
    <item id="halftitle1" href="halftitle1.xhtml" media-type="application/xhtml+xml"/>
    <item id="adcard" href="adcard.xhtml" media-type="application/xhtml+xml"/>
    <item id="copyright" href="copyright.xhtml" media-type="application/xhtml+xml"/>
    <item id="part1" href="part1.xhtml" media-type="application/xhtml+xml"/>
    <item id="chapter1" href="chapter1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine toc="ncx">
    <itemref idref="titlepage"/>
    <itemref idref="halftitle1"/>
    <itemref idref="adcard"/>
    <itemref idref="copyright"/>
    <itemref idref="part1"/>
    <itemref idref="chapter1"/>
  </spine>
  <guide>
    <reference type="cover" title="Cover" href="titlepage.xhtml"/>
  </guide>
</package>"#;
    let ncx = r#"<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <navMap>
    <navPoint id="n1"><navLabel><text>Cover</text></navLabel><content src="titlepage.xhtml"/></navPoint>
    <navPoint id="n2"><navLabel><text>Half Title</text></navLabel><content src="halftitle1.xhtml"/></navPoint>
    <navPoint id="n3"><navLabel><text>By Katherine Addison</text></navLabel><content src="adcard.xhtml"/></navPoint>
    <navPoint id="n4"><navLabel><text>Copyright</text></navLabel><content src="copyright.xhtml"/></navPoint>
    <navPoint id="n5"><navLabel><text>Part One</text></navLabel><content src="part1.xhtml"/></navPoint>
    <navPoint id="n6"><navLabel><text>Chapter 1</text></navLabel><content src="chapter1.xhtml"/></navPoint>
  </navMap>
</ncx>"#;
    let zip = epub_holding(
        opf,
        &[
            ("OEBPS/toc.ncx", ncx),
            ("OEBPS/titlepage.xhtml", CHAPTER_1),
            ("OEBPS/halftitle1.xhtml", CHAPTER_1),
            ("OEBPS/adcard.xhtml", CHAPTER_1),
            ("OEBPS/copyright.xhtml", CHAPTER_1),
            ("OEBPS/part1.xhtml", CHAPTER_1),
            ("OEBPS/chapter1.xhtml", CHAPTER_1),
        ],
    );
    let book = EpubBook::open(&zip).unwrap();
    let toc = book.toc(&zip).unwrap();

    assert_eq!(book.content_start(&zip, &toc), 4);
}

/// EPUB 2 `<guide type="text">` and EPUB 3 `landmarks` `bodymatter` take
/// precedence over heuristics.
#[test]
fn content_start_honors_opf_guide_text_reference() {
    let opf = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <manifest>
    <item id="s0" href="s0.xhtml" media-type="application/xhtml+xml"/>
    <item id="s1" href="s1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine>
    <itemref idref="s0"/>
    <itemref idref="s1"/>
  </spine>
  <guide>
    <reference type="text" title="Start" href="s1.xhtml#begin"/>
  </guide>
</package>"#;
    let zip = epub_holding(
        opf,
        &[("OEBPS/s0.xhtml", CHAPTER_1), ("OEBPS/s1.xhtml", CHAPTER_1)],
    );
    let book = EpubBook::open(&zip).unwrap();

    assert_eq!(book.content_start(&zip, &[]), 1);
}

#[test]
fn cover_path_reads_epub2_meta_cover_and_epub3_cover_image() {
    let epub2_opf = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <metadata><meta name="cover" content="cover-img"/></metadata>
  <manifest>
    <item id="cover-img" href="images/front.jpg" media-type="image/jpeg"/>
    <item id="c1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine><itemref idref="c1"/></spine>
</package>"#;
    let epub2 =
        EpubBook::open(&epub_holding(epub2_opf, &[("OEBPS/ch1.xhtml", CHAPTER_1)])).unwrap();
    assert_eq!(epub2.cover_path(), Some("OEBPS/images/front.jpg"));

    let epub3_opf = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
  <manifest>
    <item id="ci" href="cover.png" media-type="image/png" properties="cover-image"/>
    <item id="c1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine><itemref idref="c1"/></spine>
</package>"#;
    let epub3 =
        EpubBook::open(&epub_holding(epub3_opf, &[("OEBPS/ch1.xhtml", CHAPTER_1)])).unwrap();
    assert_eq!(epub3.cover_path(), Some("OEBPS/cover.png"));
}
