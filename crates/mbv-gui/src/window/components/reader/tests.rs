//! Headless tests of the reader's painted chapter (design D5 of
//! `add-opds-ebook-reader`): every `EpubNode` paints the element it names, an
//! internal link jumps to the chapter it names, the settings the `[reader]`
//! table carries reach the container, and nothing the parser dropped reaches
//! the painted tree. No test opens a window, sleeps, or reaches the core.

use std::io::{Cursor, Write as _};
use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::{ReaderSettings, ReaderTheme};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::chapter::ChapterCache;
use super::{
    ChapterTurn, EpubDocument, Reader, ReaderProps, font_size_px, scroll_fraction, theme_class,
    turned_chapter,
};
use crate::book::resource_url;
use crate::window::input::f32_from_f64;
use crate::window::test_fixture::{MountedBoxes, PointerKind, pointer};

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
    Arc::new(
        EpubDocument::open(epub([CHAPTER_ONE, CHAPTER_TWO, CHAPTER_THREE]))
            .expect("the fixture is a readable EPUB"),
    )
}

/// The props of one reader over `settings`, opened at its first chapter.
fn props(settings: ReaderSettings) -> ReaderProps {
    ReaderProps {
        book: book(),
        session_id: SESSION,
        settings,
        spine_idx: 0,
    }
}

/// A document that paints one reader over `props`, laid out as the renderer
/// lays a frame out before it paints.
fn built(props: ReaderProps) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(Reader, props),
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 800, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.lay_out();
    doc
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
    let class = attribute(&doc, "[data-reader-prose]", "class");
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
    let broken = Arc::new(
        EpubDocument::open(epub([CHAPTER_BROKEN, CHAPTER_TWO, CHAPTER_THREE]))
            .expect("the fixture is a readable EPUB"),
    );
    let doc = built(ReaderProps {
        book: broken,
        session_id: SESSION,
        settings: ReaderSettings::default(),
        spine_idx: 0,
    });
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
        spine_idx: 2,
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
