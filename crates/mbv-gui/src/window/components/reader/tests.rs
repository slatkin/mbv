//! Headless tests of the reader's painted tree (design D5, D6, D7 of
//! `add-opds-ebook-reader`): every `EpubNode` paints the element it names, an
//! internal link jumps to the chapter it names, a PDF's or CBZ's page paints the
//! `mbv-book://` image the book host answers, the toolbar and the contents
//! drawer paint the controls they name, and the settings the `[reader]` table
//! carries reach the container. No test opens a window, sleeps, or reaches the
//! core.

use std::cell::{Cell, RefCell};
use std::io::{Cursor, Write as _};
use std::rc::Rc;
use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::{ReaderSettings, ReaderTheme};
use mbv_ebook::epub::EpubBook;
use mbv_ebook::{CbzBook, PdfBook};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::chapter::ChapterCache;
use super::{
    ChapterTurn, EpubDocument, OpdsReadingPosition, PageDocument, ProgressReport, Reader,
    ReaderBook, ReaderProps, font_size_px, scroll_fraction, theme_class, turned_chapter,
};
use crate::book::resource_url;
use crate::window::app::ROOT_STYLE;
use crate::window::input::f32_from_f64;
use crate::window::test_fixture::{MountedBoxes, PointerKind, pointer};

mod contents;
mod keys;
mod pages;
mod progress;
mod scroll;

/// The `mbv-book://` session every fixture book answers on.
const SESSION: u64 = 7;

/// The first chapter: one of every node the reader paints, and the markup the
/// parser drops.
const CHAPTER_ONE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Kindling</title>
<style>.dropped { color: red; }</style></head>
<body>
<h1 id="one">One</h1><h2>Two</h2><h3>Three</h3><h4>Four</h4><h5>Five</h5><h6>Six</h6>
<p id="opening" style="text-align: center">The house on the hill was quiet.</p>
<p><img src="../images/cover.png" alt="A cover"/></p>
<p><a href="chapter2.xhtml#target">On to the second</a> and <a href="https://example.com/away">away</a>.</p>
<blockquote><p>A quoted line.</p></blockquote>
<pre>  preformatted  </pre>
<p><code>inline code</code></p>
<p><em>emphasis</em> <strong>strong</strong> <sup>up</sup> <sub>down</sub> <u>under</u> <s>struck</s></p>
<ol><li>first item</li><li>second item</li></ol>
<ul><li>alpha item</li><li>beta item</li></ul>
<table><tr><td>left cell</td><td>right cell</td></tr></table>
<hr/>
<p>line<br/>break</p>
<script>alert("dropped")</script>
</body></html>"#;

/// The second chapter: the target of the first chapter's internal link.
const CHAPTER_TWO: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Two</title></head>
<body><h2 id="target">Two</h2><p>The second chapter.</p></body></html>"#;

/// The third chapter: the end of the fixture's reading order.
const CHAPTER_THREE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Three</title></head>
<body><p>The third chapter.</p></body></html>"#;

/// The XHTML the first chapter holds no end tag for: the parser reports it as
/// truncated.
const CHAPTER_BROKEN: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><body><p>never closed</body></html>"#;

/// The package document: a three-chapter reading order.
const PACKAGE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="bookid">urn:uuid:1f2a9c3e</dc:identifier>
    <dc:title>Kindling</dc:title>
  </metadata>
  <manifest>
    <item id="c1" href="text/chapter1.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="text/chapter2.xhtml" media-type="application/xhtml+xml"/>
    <item id="c3" href="text/chapter3.xhtml" media-type="application/xhtml+xml"/>
    <item id="cover" href="images/cover.png" media-type="image/png"/>
  </manifest>
  <spine><itemref idref="c1"/><itemref idref="c2"/><itemref idref="c3"/></spine>
</package>"#;

/// One ZIP entry of a synthetic container.
fn entry(path: &str, body: &[u8]) -> (String, Vec<u8>) {
    (path.to_owned(), body.to_vec())
}

/// Builds an in-memory ZIP holding `entries`.
fn zip_bytes(entries: Vec<(String, Vec<u8>)>) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (path, body) in entries {
        writer
            .start_file(path, options)
            .expect("the fixture names each entry once");
        writer
            .write_all(&body)
            .expect("the fixture writes its entry");
    }
    writer.finish().expect("the fixture finishes").into_inner()
}

/// A synthetic EPUB whose three chapters are `chapters`, in reading order.
fn epub(chapters: [&str; 3]) -> Vec<u8> {
    let container = r#"<?xml version="1.0" encoding="utf-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#;
    let mut entries = vec![
        entry("mimetype", b"application/epub+zip"),
        entry("META-INF/container.xml", container.as_bytes()),
        entry("OEBPS/content.opf", PACKAGE.as_bytes()),
        entry("OEBPS/images/cover.png", b"png bytes"),
    ];
    entries.extend(chapters.iter().enumerate().map(|(index, chapter)| {
        entry(
            &format!("OEBPS/text/chapter{}.xhtml", index + 1),
            chapter.as_bytes(),
        )
    }));
    zip_bytes(entries)
}

/// The fixture book: three chapters with the first carrying every node.
fn book() -> Arc<EpubDocument> {
    Arc::new(document(epub([CHAPTER_ONE, CHAPTER_TWO, CHAPTER_THREE])))
}

/// The document of the EPUB archive `zip`, opened as the book host opens one.
fn document(zip: Vec<u8>) -> EpubDocument {
    let bytes = Arc::new(zip);
    let book = Arc::new(EpubBook::open(&bytes).expect("the fixture is a readable EPUB"));
    EpubDocument::open(bytes, book)
}

/// The props of one EPUB reader over `settings`, opened at its first chapter.
fn props(settings: ReaderSettings) -> ReaderProps {
    props_over(ReaderBook::Epub(book()), settings)
}

/// The props of one reader over `book`, opened at its first step, with no
/// window behind it: the reader reports nothing and closes nothing.
fn props_over(book: ReaderBook, settings: ReaderSettings) -> ReaderProps {
    ReaderProps {
        book,
        session_id: SESSION,
        settings,
        position: OpdsReadingPosition::default(),
        focus_mode: false,
        hero_width: 368.0,
        on_progress: None,
        on_library: None,
        on_close: None,
        on_focus: None,
        on_settings: None,
    }
}

/// A document that paints one reader over `props`, laid out as the renderer
/// lays a frame out before it paints.
fn built(props: ReaderProps) -> DioxusDocument {
    laid_out(VirtualDom::new_with_props(Reader, props))
}

/// A document that paints one harness over `props`, which owns the facts the
/// window owns and records what the reader reports.
fn harnessed(props: ReaderProps, record: &Record) -> DioxusDocument {
    let ReaderProps {
        book,
        settings,
        position,
        ..
    } = props;
    laid_out(VirtualDom::new_with_props(
        Harness,
        HarnessProps {
            book,
            settings,
            position,
            record: record.clone(),
        },
    ))
}

/// `vdom` laid out as the renderer lays a frame out before it paints.
fn laid_out(vdom: VirtualDom) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        vdom,
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 800, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.lay_out();
    doc
}

/// A document that paints one reader in a fixed-size pane over the window's
/// stylesheet, which is the only box a page or a chapter has a scroll range in.
fn framed(props: ReaderProps) -> DioxusDocument {
    let ReaderProps {
        book,
        settings,
        position,
        ..
    } = props;
    laid_out(VirtualDom::new_with_props(
        Framed,
        FramedProps {
            book,
            settings,
            position,
        },
    ))
}

/// A fixed-size window frame around one reader, over the window's stylesheet
/// (design D5, D6): a bare document grows with the chapter or the page it
/// paints, so only a bounded pane gives the reading box a scroll range.
#[component]
fn Framed(book: ReaderBook, settings: ReaderSettings, position: OpdsReadingPosition) -> Element {
    let style = ROOT_STYLE.as_str();
    rsx! {
        style { "{style}" }
        div {
            style: "display: flex; flex-direction: column; width: 900px; height: 600px;",
            Reader { book, session_id: SESSION, settings, position }
        }
    }
}

/// The number of painted nodes `selector` names.
fn painted(doc: &DioxusDocument, selector: &str) -> usize {
    doc.inner()
        .query_selector_all(selector)
        .expect("the selector is valid")
        .len()
}

/// The first painted node `selector` names.
fn node(doc: &DioxusDocument, selector: &str) -> blitz_dom::NodeId {
    doc.inner()
        .query_selector(selector)
        .expect("the selector is valid")
        .unwrap_or_else(|| panic!("the reader paints no {selector}"))
}

/// The value of `attribute` on the first painted node `selector` names.
fn attribute(doc: &DioxusDocument, selector: &str, attribute: &str) -> String {
    doc.inner()
        .get_node(node(doc, selector))
        .and_then(|node| node.attr(attribute.into()))
        .unwrap_or_else(|| panic!("{selector} carries no {attribute}"))
        .to_owned()
}

/// The text of the first painted node `selector` names.
fn text(doc: &DioxusDocument, selector: &str) -> String {
    doc.inner()
        .get_node(node(doc, selector))
        .map(blitz_dom::Node::text_content)
        .unwrap_or_default()
}

/// One press and release on the box `selector` names, and the render it
/// answers.
fn click(doc: &mut DioxusDocument, selector: &str) {
    let rect = doc
        .inner()
        .get_client_bounding_rect(node(doc, selector))
        .expect("the box is laid out");
    let x = f32_from_f64(rect.x + rect.width / 2.0);
    let y = f32_from_f64(rect.y + rect.height / 2.0);
    doc.handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
    doc.handle_ui_event(pointer(PointerKind::Down, x, y, MouseEventButtons::Primary));
    doc.handle_ui_event(pointer(PointerKind::Up, x, y, MouseEventButtons::None));
    doc.lay_out();
}

/// The chapter the reader shows.
fn chapter_idx(doc: &DioxusDocument) -> String {
    attribute(doc, "[data-reader-prose]", "data-reader-chapter")
}

/// Contract (design D5): a paragraph paints as a `<p>` holding its text, and
/// the alignment the document declared reaches its style.
#[test]
fn a_paragraph_paints_its_text_and_alignment() {
    let doc = built(props(ReaderSettings::default()));
    assert_eq!(painted(&doc, "#opening"), 1, "the paragraph painted");
    assert_eq!(text(&doc, "#opening"), "The house on the hill was quiet.");
    assert!(
        attribute(&doc, "#opening", "style").contains("text-align: center"),
        "the paragraph lost the alignment its document declared"
    );
}

/// Contract (design D5): a heading's level names the element it paints.
#[test]
fn a_heading_paints_the_element_its_level_names() {
    let doc = built(props(ReaderSettings::default()));
    for level in 1..=6 {
        assert_eq!(
            painted(&doc, &format!("[data-reader-prose] h{level}")),
            1,
            "a level {level} heading painted the wrong element"
        );
    }
    assert_eq!(text(&doc, "#one"), "One");
}

/// Contract (design D5): an image's source is the open book's own
/// `mbv-book://` resource URL for its path inside the archive.
#[test]
fn an_image_paints_the_book_url_of_its_archive_path() {
    let doc = built(props(ReaderSettings::default()));
    let sources = crate::window::test_fixture::attribute_values(&doc, "src");
    assert_eq!(
        sources,
        vec![resource_url(SESSION, "OEBPS/images/cover.png")],
        "the image did not load through the open book's own session"
    );
    assert_eq!(attribute(&doc, "[data-reader-prose] img", "alt"), "A cover");
}

/// Contract (design D5, D9): an internal link paints as a link that calls the
/// reader's jump, and the jump turns to the chapter the link names.
#[test]
fn an_internal_link_jumps_to_the_chapter_it_names() {
    let mut doc = built(props(ReaderSettings::default()));
    assert_eq!(
        chapter_idx(&doc),
        "0",
        "the reader opens at its first chapter"
    );
    assert_eq!(
        painted(&doc, "[data-reader-prose] a[data-reader-link]"),
        1,
        "the internal link painted no link"
    );
    click(&mut doc, "[data-reader-prose] a[data-reader-link]");
    assert_eq!(
        chapter_idx(&doc),
        "1",
        "the link did not turn to the chapter it names"
    );
    assert!(
        text(&doc, "[data-reader-prose]").contains("The second chapter."),
        "the reader did not paint the chapter the link named"
    );
}

/// Contract (design D5): an external link paints the text it wraps and the
/// target it cannot reach, and never as a link the reader could follow.
#[test]
fn an_external_link_paints_the_target_it_cannot_reach() {
    let doc = built(props(ReaderSettings::default()));
    let external = "[data-reader-prose] [data-reader-external]";
    assert_eq!(painted(&doc, external), 1, "the external link painted");
    assert_eq!(text(&doc, external), "away");
    assert_eq!(
        attribute(&doc, external, "data-reader-external"),
        "https://example.com/away",
        "the external link lost the target it names"
    );
    assert_eq!(
        painted(&doc, &format!("{external}[data-reader-link]")),
        0,
        "an external target painted as a link the reader could follow"
    );
}

/// Contract (design D5): a list paints the element its order names, with one
/// item per node list.
#[test]
fn a_list_paints_the_element_its_order_names() {
    let doc = built(props(ReaderSettings::default()));
    let items = "[data-reader-prose] li";
    assert_eq!(painted(&doc, items), 4, "the lists lost an item");
    assert_eq!(
        text(&doc, "[data-reader-prose] ol"),
        "first itemsecond item",
        "the ordered list painted unordered or lost its items"
    );
    assert_eq!(
        text(&doc, "[data-reader-prose] ul"),
        "alpha itembeta item",
        "the unordered list painted ordered or lost its items"
    );
}

/// Contract (design D5): the theme the `[reader]` table names is the
/// container's class.
#[test]
fn the_container_paints_the_theme_class() {
    let sepia = ReaderSettings {
        epub_theme: ReaderTheme::Sepia,
        ..ReaderSettings::default()
    };
    let doc = built(props(sepia));
    let class = attribute(&doc, "[data-reader]", "class");
    assert!(
        class
            .split(' ')
            .any(|name| name == theme_class(ReaderTheme::Sepia)),
        "the container painted {class} for the Sepia theme"
    );
}

/// Contract (design D5): the font size the `[reader]` table names is the
/// container's inline size.
#[test]
fn the_container_paints_the_configured_font_size() {
    let large = ReaderSettings {
        epub_font_size_px: 24,
        ..ReaderSettings::default()
    };
    let doc = built(props(large));
    assert!(
        attribute(&doc, "[data-reader-prose]", "style").contains("font-size: 24px"),
        "the container did not paint the configured reading size"
    );
}

/// Contract (design D5): the parser's drops stay dropped, so no script or
/// style the document carried reaches the painted tree.
#[test]
fn nothing_the_parser_dropped_reaches_the_painted_tree() {
    let doc = built(props(ReaderSettings::default()));
    assert_eq!(painted(&doc, "[data-reader-prose] script"), 0);
    assert_eq!(painted(&doc, "[data-reader-prose] style"), 0);
    let painted_text = text(&doc, "[data-reader-prose]");
    assert!(
        !painted_text.contains("dropped"),
        "the reader painted text the parser dropped: {painted_text}"
    );
}

/// Contract (design D5): a chapter the archive cannot give paints the reason,
/// so the reader never shows an empty page for a broken document.
#[test]
fn a_chapter_that_cannot_be_read_paints_its_reason() {
    let broken = Arc::new(document(epub([CHAPTER_BROKEN, CHAPTER_TWO, CHAPTER_THREE])));
    let doc = built(props_over(
        ReaderBook::Epub(broken),
        ReaderSettings::default(),
    ));
    assert_eq!(painted(&doc, "[data-reader-error]"), 1);
    assert!(
        !text(&doc, "[data-reader-error]").is_empty(),
        "the reader painted an error with no reason in it"
    );
}

/// Contract (design D5, D9): the reader opens at the chapter its mount names,
/// so a restored position paints the chapter the reader left off in.
#[test]
fn the_reader_opens_at_the_chapter_it_is_given() {
    let doc = built(ReaderProps {
        position: OpdsReadingPosition::chapter(2),
        ..props(ReaderSettings::default())
    });
    assert_eq!(chapter_idx(&doc), "2");
    assert!(
        text(&doc, "[data-reader-prose]").contains("The third chapter."),
        "the reader painted a chapter other than the one it was given"
    );
}

/// Contract (design D9): a chapter turn moves one document and never past
/// either end of the reading order.
#[test]
fn a_chapter_turn_stays_inside_the_reading_order() {
    assert_eq!(turned_chapter(1, 3, ChapterTurn::Next), 2);
    assert_eq!(turned_chapter(1, 3, ChapterTurn::Previous), 0);
    assert_eq!(
        turned_chapter(2, 3, ChapterTurn::Next),
        2,
        "a turn past the last chapter left the reading order"
    );
    assert_eq!(
        turned_chapter(0, 3, ChapterTurn::Previous),
        0,
        "a turn before the first chapter left the reading order"
    );
    assert_eq!(
        turned_chapter(9, 3, ChapterTurn::Jump),
        2,
        "a link past the last chapter left the reading order"
    );
}

/// Contract (design D5): the scroll fraction runs from the top of the chapter
/// to its end, and a chapter that fits its box reports no progress through it.
#[test]
fn the_scroll_fraction_maps_the_chapters_range() {
    assert_eq!(scroll_fraction(0.0, 400, 400), 0.0, "a chapter that fits");
    assert_eq!(scroll_fraction(0.0, 1000, 400), 0.0, "the top of a chapter");
    assert_eq!(scroll_fraction(300.0, 1000, 400), 0.5, "the middle");
    assert_eq!(scroll_fraction(600.0, 1000, 400), 1.0, "the end");
    assert_eq!(
        scroll_fraction(900.0, 1000, 400),
        1.0,
        "a scroll past the end left the range"
    );
}

/// Contract (design D5): the painted reading size stays inside the range the
/// renderer accepts, whatever the settings hold.
#[test]
fn the_reading_size_is_held_inside_its_range() {
    assert_eq!(font_size_px(24), 24);
    assert_eq!(font_size_px(2), mbv_config::MIN_EPUB_FONT_SIZE_PX);
    assert_eq!(font_size_px(400), mbv_config::MAX_EPUB_FONT_SIZE_PX);
}

/// Contract (design D5): the chapter cache parses a chapter once per book and
/// spine index, so the frames the reader re-paints for other facts cost no
/// archive read.
#[test]
fn the_chapter_cache_parses_once_per_chapter() {
    let cache = ChapterCache::default();
    let book = book();
    let first = cache.chapter(&book, 1);
    let again = cache.chapter(&book, 1);
    let other = cache.chapter(&book, 2);
    assert!(
        std::rc::Rc::ptr_eq(&first, &again),
        "the cache parsed the chapter it already held again"
    );
    assert!(
        !std::rc::Rc::ptr_eq(&first, &other),
        "the cache answered another chapter with the one it held"
    );
}

/// US Letter in points: the page size the PDF fixtures' `/MediaBox` names.
const LETTER: &str = "[0 0 612 792]";

/// Assembles a PDF from object bodies, numbered from 1 in the order given, with
/// a cross-reference table pointing at where each body landed and the entries
/// `trailer` names.
fn build_pdf(objects: &[String], trailer: &str) -> Vec<u8> {
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} {trailer} >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

/// The trailer entries a plain document needs: its root catalog and nothing it
/// does not have.
fn plain_trailer(objects: usize) -> String {
    format!("/Size {} /Root 1 0 R", objects + 1)
}

/// The content stream that shows `text` in Helvetica.
fn content_stream(text: &str) -> String {
    let content = format!("BT /F1 24 Tf 72 700 Td ({text}) Tj ET");
    format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

/// A two-page PDF, each page US Letter and showing `Hello`.
fn two_page_pdf() -> Vec<u8> {
    let page = format!("<< /Type /Page /Parent 2 0 R /MediaBox {LETTER} /Contents 4 0 R >>");
    let content = content_stream("Hello");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".to_owned(),
        page.clone(),
        content.clone(),
        page,
        content,
    ];
    build_pdf(&objects, &plain_trailer(objects.len()))
}

/// A two-page PDF whose outline names the second page outright and the first
/// through a named destination, with one bookmark nested under the first.
fn outlined_pdf() -> Vec<u8> {
    let page = format!("<< /Type /Page /Parent 2 0 R /MediaBox {LETTER} /Contents 4 0 R >>");
    let content = content_stream("Hello");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R /Names << /Dests 9 0 R >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".to_owned(),
        page.clone(),
        content.clone(),
        page,
        content,
        "<< /Type /Outlines /First 8 0 R /Last 10 0 R /Count 3 >>".to_owned(),
        "<< /Title (First Chapter) /Parent 7 0 R /First 11 0 R /Next 10 0 R /Dest [5 0 R /Fit] >>"
            .to_owned(),
        "<< /Names [(Chapter Two) [3 0 R /Fit]] >>".to_owned(),
        "<< /Title (Second Chapter) /Parent 7 0 R /Prev 8 0 R /Dest /Chapter#20Two >>".to_owned(),
        "<< /Title (Section) /Parent 8 0 R /Dest [3 0 R /XYZ 0 792 0] >>".to_owned(),
    ];
    build_pdf(&objects, &plain_trailer(objects.len()))
}

/// A comic archive of `pages` PNG entries, in the order a reader turns them.
fn comic(pages: usize) -> Vec<u8> {
    let entries: Vec<(String, Vec<u8>)> = (1..=pages)
        .map(|index| (format!("pages/page{index}.png"), b"png bytes".to_vec()))
        .collect();
    zip_bytes(entries)
}

/// The props of one page reader over `book`, titled `Fixture`.
fn pages_props(book: PageDocument, settings: ReaderSettings) -> ReaderProps {
    props_over(ReaderBook::Pages(Arc::new(book)), settings)
}

/// The props of one PDF reader over `bytes`.
fn pdf_props(bytes: &[u8], settings: ReaderSettings) -> ReaderProps {
    let book = Arc::new(PdfBook::open(Arc::new(bytes.to_vec())).expect("the fixture is a PDF"));
    pages_props(PageDocument::pdf(book, "Fixture"), settings)
}

/// The props of one comic reader over `pages` pages.
fn comic_props(pages: usize, settings: ReaderSettings) -> ReaderProps {
    let bytes = Arc::new(comic(pages));
    let book = Arc::new(CbzBook::open(&bytes).expect("the fixture is a comic"));
    pages_props(PageDocument::cbz(book, "Comic"), settings)
}

/// What a harness's reader reported: the plain data a test reads after the
/// reader has painted its answer.
#[derive(Debug, Default)]
struct Seen {
    /// Every report the reader handed the harness, in order.
    reports: RefCell<Vec<ProgressReport>>,
    /// Every focus the toggle asked the harness for.
    focusses: RefCell<Vec<bool>>,
    /// How many times the reader asked to close.
    closes: Cell<u32>,
}

/// A test's handle on what one harness's reader reported.
#[derive(Debug, Clone)]
struct Record(Rc<Seen>);

impl Record {
    /// A record nothing has reported to yet.
    fn new() -> Self {
        Self(Rc::new(Seen::default()))
    }

    /// Every report the reader handed the harness, in order.
    fn reports(&self) -> Vec<ProgressReport> {
        self.0.reports.borrow().clone()
    }

    /// The report the reader handed the harness last.
    fn last_report(&self) -> Option<ProgressReport> {
        self.0.reports.borrow().last().copied()
    }

    /// Every focus the toggle asked the harness for, in order.
    fn focusses(&self) -> Vec<bool> {
        self.0.focusses.borrow().clone()
    }

    /// How many times the reader asked to close.
    fn closes(&self) -> u32 {
        self.0.closes.get()
    }
}

impl PartialEq for Record {
    /// Two records are one only when they share the list: a test's handle and
    /// the prop the harness holds are the same record.
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A window-like owner over one reader: it holds the focus mode the window's
/// reader slot owns and records every report, focus, and close the reader hands
/// it (design D7, D8).
#[component]
fn Harness(
    book: ReaderBook,
    settings: ReaderSettings,
    position: OpdsReadingPosition,
    record: Record,
) -> Element {
    let mut focus_mode = use_signal(|| false);
    let progress = record.clone();
    let closed = record.clone();
    let toggled = record;
    let on_progress = EventHandler::new(move |report: ProgressReport| {
        progress.0.reports.borrow_mut().push(report);
    });
    let on_close = EventHandler::new(move |()| {
        closed.0.closes.set(closed.0.closes.get() + 1);
    });
    let on_focus = EventHandler::new(move |next: bool| {
        toggled.0.focusses.borrow_mut().push(next);
        focus_mode.set(next);
    });
    let focus = focus_mode();
    rsx! {
        Reader {
            book,
            session_id: SESSION,
            settings,
            position,
            focus_mode: focus,
            on_progress,
            on_close,
            on_focus,
        }
    }
}
