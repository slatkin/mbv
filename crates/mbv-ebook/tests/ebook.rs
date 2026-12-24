//! Contract tests for the EPUB structure reader, the chapter converter, the
//! table of contents, the format mapping, and the error messages. Every fixture
//! is a synthetic in-memory ZIP or an in-memory document: no test reads a file
//! or reaches a server.

use std::io::{self, Cursor, Write};

use image::ImageError;
use mbv_ebook::epub::{
    EpubBook, EpubHref, EpubNode, EpubTableRow, EpubTocEntry, InlineKind, TextAlign,
    parse_chapter_xhtml, resolve_relative_path,
};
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

/// The spine hrefs the chapter tests resolve links against: `ch1.xhtml` first,
/// `ch2.xhtml` second, both in `OEBPS/text`.
fn spine_hrefs() -> Vec<String> {
    vec![
        "OEBPS/text/ch1.xhtml".to_owned(),
        "OEBPS/text/ch2.xhtml".to_owned(),
    ]
}

/// `markup` as the body of the first spine document, converted.
fn parse_body(markup: &str) -> Vec<EpubNode> {
    let xhtml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Kindling</title></head><body>{markup}</body></html>"#
    );
    parse_chapter_xhtml(&xhtml, "OEBPS/text", 0, &spine_hrefs()).unwrap()
}

/// A left-aligned paragraph holding one run of text.
fn paragraph(text: &str) -> EpubNode {
    EpubNode::Paragraph {
        id: None,
        align: TextAlign::Left,
        children: vec![EpubNode::Text(text.to_owned())],
    }
}

#[test]
fn a_paragraph_becomes_one_paragraph_node() {
    assert_eq!(parse_body("<p>Hello world</p>"), [paragraph("Hello world")]);
}

#[test]
fn a_heading_keeps_its_level() {
    let levels: Vec<u8> = parse_body("<h1>Title</h1><h2>Subtitle</h2>")
        .into_iter()
        .filter_map(|node| match node {
            EpubNode::Heading { level, .. } => Some(level),
            _ => None,
        })
        .collect();

    assert_eq!(levels, [1, 2]);
}

#[test]
fn inline_emphasis_becomes_an_inline_node() {
    let kinds: Vec<InlineKind> = parse_body("<p><strong>bold</strong> and <em>italic</em></p>")
        .into_iter()
        .flat_map(|node| match node {
            EpubNode::Paragraph { children, .. } => children,
            _ => Vec::new(),
        })
        .filter_map(|node| match node {
            EpubNode::Inline { kind, .. } => Some(kind),
            _ => None,
        })
        .collect();

    assert_eq!(kinds, [InlineKind::Strong, InlineKind::Emphasis]);
}

#[test]
fn a_script_and_its_contents_are_dropped() {
    assert_eq!(
        parse_body("<p>before</p><script>alert(1)</script><p>after</p>"),
        [paragraph("before"), paragraph("after")]
    );
}

#[rstest]
#[case("script", "<script>alert(1)</script>")]
#[case("style", "<style>p { color: red }</style>")]
#[case("iframe", r#"<iframe src="https://example.com/e">fallback</iframe>"#)]
#[case("object", r#"<object data="movie.swf">fallback</object>"#)]
#[case("embed", r#"<embed src="movie.swf"/>"#)]
#[case("form", r#"<form><input type="text"/><button>Send</button></form>"#)]
#[case("input", r#"<input type="text"/>"#)]
#[case("svg", r#"<svg><circle r="4"/></svg>"#)]
fn a_dropped_element_takes_its_contents_with_it(#[case] tag: &str, #[case] markup: &str) {
    let body = format!("<p>before</p>{markup}<p>after</p>");

    assert_eq!(
        parse_body(&body),
        [paragraph("before"), paragraph("after")],
        "{tag}"
    );
}

#[test]
fn an_image_resolves_against_the_chapter_directory() {
    assert_eq!(
        parse_body(r#"<img src="../images/cover.png" alt="Cover"/>"#),
        [EpubNode::Image {
            src_zip_path: "OEBPS/images/cover.png".to_owned(),
            alt: "Cover".to_owned(),
            id: None,
        }]
    );
}

#[test]
fn a_link_to_another_spine_document_names_its_index() {
    assert_eq!(
        parse_body(r#"<a href="ch2.xhtml#sec">link</a>"#),
        [EpubNode::Link {
            href: EpubHref::Internal {
                spine_idx: 1,
                fragment: Some("sec".to_owned()),
            },
            id: None,
            children: vec![EpubNode::Text("link".to_owned())],
        }]
    );
}

#[test]
fn a_bare_fragment_link_names_the_chapter_it_sits_in() {
    assert_eq!(
        parse_body(r##"<a href="#note">note</a>"##),
        [EpubNode::Link {
            href: EpubHref::Internal {
                spine_idx: 0,
                fragment: Some("note".to_owned()),
            },
            id: None,
            children: vec![EpubNode::Text("note".to_owned())],
        }]
    );
}

#[test]
fn an_absolute_link_stays_external() {
    assert_eq!(
        parse_body(r#"<a href="https://example.com">link</a>"#),
        [EpubNode::Link {
            href: EpubHref::External("https://example.com".to_owned()),
            id: None,
            children: vec![EpubNode::Text("link".to_owned())],
        }]
    );
}

#[test]
fn a_list_keeps_its_items_and_order() {
    assert_eq!(
        parse_body("<ul><li>one</li><li>two</li></ul>"),
        [EpubNode::List {
            ordered: false,
            id: None,
            items: vec![
                vec![EpubNode::Text("one".to_owned())],
                vec![EpubNode::Text("two".to_owned())],
            ],
        }]
    );
}

#[test]
fn a_table_keeps_its_rows_and_cells() {
    assert_eq!(
        parse_body("<table><tr><td>a</td><td>b</td></tr></table>"),
        [EpubNode::Table {
            id: None,
            rows: vec![EpubTableRow {
                cells: vec![
                    vec![EpubNode::Text("a".to_owned())],
                    vec![EpubNode::Text("b".to_owned())],
                ],
            }],
        }]
    );
}

#[test]
fn a_preformatted_block_keeps_its_text() {
    assert_eq!(
        parse_body("<pre>let x = 1;\nlet y = 2;</pre>"),
        [EpubNode::Pre {
            id: None,
            text: "let x = 1;\nlet y = 2;".to_owned(),
        }]
    );
}

#[rstest]
#[case(r#"<p align="center">centered</p>"#, TextAlign::Center)]
#[case(r#"<p style="text-align: right">flush</p>"#, TextAlign::Right)]
#[case(
    r#"<p style="margin: 0; text-align: justify">even</p>"#,
    TextAlign::Justify
)]
#[case("<p>plain</p>", TextAlign::Left)]
fn a_paragraph_keeps_the_alignment_it_declares(#[case] markup: &str, #[case] align: TextAlign) {
    let nodes = parse_body(markup);

    assert!(matches!(
        nodes.as_slice(),
        [EpubNode::Paragraph { align: declared, .. }] if *declared == align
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

/// A package document naming `OEBPS/nav.xhtml` as the EPUB 3 navigation
/// document and the two chapters as its spine.
fn nav_opf() -> String {
    r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Kindling</dc:title></metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine>
    <itemref idref="c1"/>
    <itemref idref="c2"/>
  </spine>
</package>"#
        .to_owned()
}

/// A package document naming `OEBPS/toc.ncx` as the EPUB 2 table of contents.
fn ncx_opf() -> String {
    r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Kindling</dc:title></metadata>
  <manifest>
    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
    <item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine toc="ncx">
    <itemref idref="c1"/>
    <itemref idref="c2"/>
  </spine>
</package>"#
        .to_owned()
}

/// An EPUB 3 navigation document whose `landmarks` nav comes before its `toc`
/// nav, which is the order every book writes them in.
const NAV: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Contents</title></head>
<body>
<nav epub:type="landmarks"><ol><li><a href="text/ch1.xhtml">Start</a></li></ol></nav>
<nav epub:type="toc" id="toc">
  <h1>Contents</h1>
  <ol>
    <li><a href="text/ch1.xhtml">One</a></li>
    <li><a href="text/ch2.xhtml#sec">Two</a></li>
  </ol>
</nav>
</body></html>"#;

/// An EPUB 3 navigation document nesting two entries under the first one.
const NESTED_NAV: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Contents</title></head>
<body>
<nav epub:type="toc">
  <ol>
    <li><a href="text/ch1.xhtml">One</a>
      <ol>
        <li><a href="text/ch1.xhtml#a">One A</a></li>
        <li><a href="text/ch1.xhtml#b">One B</a></li>
      </ol>
    </li>
    <li><a href="text/ch2.xhtml">Two</a></li>
  </ol>
</nav>
</body></html>"#;

/// An EPUB 2 NCX file, its document title outside the navigation map.
const NCX: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <head><meta name="dtb:uid" content="urn:uuid:1f2a9c3e"/></head>
  <docTitle><text>Kindling</text></docTitle>
  <navMap>
    <navPoint id="n1" playOrder="1">
      <navLabel><text>One</text></navLabel>
      <content src="text/ch1.xhtml"/>
    </navPoint>
    <navPoint id="n2" playOrder="2">
      <navLabel><text>Two</text></navLabel>
      <content src="text/ch2.xhtml#sec"/>
    </navPoint>
  </navMap>
</ncx>"#;

/// An EPUB 2 NCX file nesting two points under the first one.
const NESTED_NCX: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <navMap>
    <navPoint id="n1" playOrder="1">
      <navLabel><text>One</text></navLabel>
      <content src="text/ch1.xhtml"/>
      <navPoint id="n1a" playOrder="2">
        <navLabel><text>One A</text></navLabel>
        <content src="text/ch1.xhtml#a"/>
      </navPoint>
      <navPoint id="n1b" playOrder="3">
        <navLabel><text>One B</text></navLabel>
        <content src="text/ch1.xhtml#b"/>
      </navPoint>
    </navPoint>
    <navPoint id="n2" playOrder="4">
      <navLabel><text>Two</text></navLabel>
      <content src="text/ch2.xhtml"/>
    </navPoint>
  </navMap>
</ncx>"#;

/// The table of contents of a synthetic EPUB holding `markup` as the navigation
/// document `document` names.
fn toc_of(opf: &str, document: &str, markup: &str) -> Vec<EpubTocEntry> {
    let zip = epub_holding(opf, &[(document, markup)]);

    EpubBook::open(&zip).unwrap().toc(&zip).unwrap()
}

#[test]
fn an_epub_3_navigation_document_names_the_contents() {
    let zip = epub_holding(&nav_opf(), &[("OEBPS/nav.xhtml", NAV)]);
    let book = EpubBook::open(&zip).unwrap();

    assert_eq!(book.manifest[0].properties, ["nav"]);
    assert_eq!(
        book.toc(&zip).unwrap(),
        [
            EpubTocEntry {
                title: "One".to_owned(),
                href: EpubHref::Internal {
                    spine_idx: 0,
                    fragment: None,
                },
                children: Vec::new(),
            },
            EpubTocEntry {
                title: "Two".to_owned(),
                href: EpubHref::Internal {
                    spine_idx: 1,
                    fragment: Some("sec".to_owned()),
                },
                children: Vec::new(),
            },
        ]
    );
}

#[test]
fn an_epub_2_ncx_file_names_the_contents() {
    let zip = epub_holding(&ncx_opf(), &[("OEBPS/toc.ncx", NCX)]);
    let book = EpubBook::open(&zip).unwrap();

    assert_eq!(book.toc_idref.as_deref(), Some("ncx"));
    assert_eq!(
        book.toc(&zip).unwrap(),
        [
            EpubTocEntry {
                title: "One".to_owned(),
                href: EpubHref::Internal {
                    spine_idx: 0,
                    fragment: None,
                },
                children: Vec::new(),
            },
            EpubTocEntry {
                title: "Two".to_owned(),
                href: EpubHref::Internal {
                    spine_idx: 1,
                    fragment: Some("sec".to_owned()),
                },
                children: Vec::new(),
            },
        ]
    );
}

#[rstest]
#[case(nav_opf(), "OEBPS/nav.xhtml", NESTED_NAV)]
#[case(ncx_opf(), "OEBPS/toc.ncx", NESTED_NCX)]
fn a_nested_table_of_contents_keeps_its_levels(
    #[case] opf: String,
    #[case] document: &str,
    #[case] markup: &str,
) {
    let toc = toc_of(&opf, document, markup);

    let titles: Vec<(&str, Vec<&str>)> = toc
        .iter()
        .map(|entry| {
            (
                entry.title.as_str(),
                entry
                    .children
                    .iter()
                    .map(|child| child.title.as_str())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        titles,
        [("One", vec!["One A", "One B"]), ("Two", Vec::new()),]
    );
}

#[test]
fn a_book_without_a_navigation_document_lists_no_contents() {
    let zip = minimal_epub();

    assert_eq!(open_minimal_epub().toc(&zip).unwrap(), []);
}

#[test]
fn the_whitespace_a_document_lays_out_between_blocks_is_dropped() {
    assert_eq!(
        parse_body("\n  <p>before</p>\n  <p>after</p>\n"),
        [paragraph("before"), paragraph("after")]
    );
}

#[test]
fn the_space_between_two_inline_runs_stays() {
    assert_eq!(
        parse_body("<p><strong>a</strong> <em>b</em></p>"),
        [EpubNode::Paragraph {
            id: None,
            align: TextAlign::Left,
            children: vec![
                EpubNode::Inline {
                    kind: InlineKind::Strong,
                    id: None,
                    children: vec![EpubNode::Text("a".to_owned())],
                },
                EpubNode::Text(" ".to_owned()),
                EpubNode::Inline {
                    kind: InlineKind::Emphasis,
                    id: None,
                    children: vec![EpubNode::Text("b".to_owned())],
                },
            ],
        }]
    );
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

/// Review finding 1, image half: an image source is IRI-escaped too.
#[test]
fn a_percent_encoded_image_source_names_the_decoded_entry() {
    assert_eq!(
        parse_body(r#"<img src="../images/my%20cover.png" alt="Cover"/>"#),
        [EpubNode::Image {
            src_zip_path: "OEBPS/images/my cover.png".to_owned(),
            alt: "Cover".to_owned(),
            id: None,
        }]
    );
}

/// Review finding 2: at the cut quick-xml reports `Eof`, so the chapter parsed to nothing.
#[test]
fn a_truncated_chapter_document_is_an_xml_error() {
    let xhtml = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><body><p>One</p><p>Two</p>"#;

    assert!(matches!(
        parse_chapter_xhtml(xhtml, "OEBPS/text", 0, &spine_hrefs()),
        Err(EbookError::Xml { .. })
    ));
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

/// Review finding 3: a blank `src` resolved to the chapter directory itself.
#[rstest]
#[case(r#"<img alt="x"/>"#)]
#[case(r#"<img src=""/>"#)]
#[case(r#"<img src="  "/>"#)]
fn an_image_without_a_source_is_no_image(#[case] markup: &str) {
    let body = format!("{markup}<p>text</p>");

    assert_eq!(parse_body(&body), [paragraph("text")]);
}
