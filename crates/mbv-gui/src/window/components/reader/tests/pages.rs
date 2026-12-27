//! Headless tests of the page-by-page view (design D6, D7 of
//! `add-opds-ebook-reader`): a PDF's and a CBZ's page paint the `mbv-book://`
//! image the book host answers, the page turn and the zoom move what the reader
//! shows, an encrypted PDF paints its reason instead of a page, and the toolbar
//! holds every control the format names.
//!
//! The viewport the reader measures comes from `onresize`, which the box's own
//! layout raises: the fit tests call [`scale_bp`] with the viewport a window
//! would report, and the layout tests frame the reader in a pane and read the
//! boxes it paints.

use blitz_dom::Document as _;
use dioxus_native::DioxusDocument;
use mbv_config::{PageFitMode, ReaderSettings};

use super::super::page_view::{PageSize, scale_bp, stepped_zoom};
use super::super::{OpdsReadingPosition, PageBlock, PageDocument, turned_page, whole_percent};
use super::{
    SESSION, attribute, built, chapter_idx, click, comic_props, framed, harnessed, pages_props,
    painted, pdf_props, text, two_page_pdf,
};
use crate::window::test_fixture::MountedBoxes;

/// US Letter's natural size, in points.
const PAGE: PageSize = PageSize {
    width: 612.0,
    height: 792.0,
};

/// The `[reader]` settings a page reader opens at.
fn settings() -> ReaderSettings {
    ReaderSettings::default()
}

/// Contract (design D6): a PDF's page paints the `mbv-book://` image the book
/// host answers for the open session and the page index, at the zoom the fit
/// measures from the box the page fills.
#[test]
fn a_pdf_paints_the_book_url_of_its_page() {
    let doc = built(pdf_props(&two_page_pdf(), settings()));
    assert_eq!(painted(&doc, "[data-reader-pages] img"), 1);
    assert_eq!(
        attribute(&doc, "[data-reader-pages] img", "data-reader-page"),
        "0"
    );
    let scale: u32 = attribute(&doc, "[data-reader-pages] img", "data-reader-scale-bp")
        .parse()
        .expect("the reader paints its zoom as basis points");
    assert_eq!(
        attribute(&doc, "[data-reader-pages] img", "src"),
        crate::book::page_url(SESSION, 0, scale),
        "the page did not load through the open session at the painted zoom"
    );
    let width = doc
        .inner()
        .get_client_bounding_rect(super::node(&doc, "[data-reader-pages]"))
        .expect("the page box is laid out")
        .width;
    let fitted = f64::from(scale) / 10_000.0 * f64::from(PAGE.width);
    assert!(
        (fitted - width).abs() < 1.0,
        "fit width painted a {fitted}px page into a {width}px box"
    );
}

/// Contract (design D6): a CBZ's page paints the same URL, one page per entry
/// the archive holds.
#[test]
fn a_comic_paints_the_book_url_of_its_page() {
    let doc = built(comic_props(3, settings()));
    assert_eq!(painted(&doc, "[data-reader-pages] img"), 1);
    assert_eq!(
        attribute(&doc, "[data-reader-pages] img", "src"),
        crate::book::page_url(SESSION, 0, 10_000)
    );
    assert_eq!(text(&doc, "[data-reader-page-count]"), "1/3");
}

/// Contract (design D7): the next and previous controls turn one page, and
/// neither leaves the document.
#[test]
fn the_page_controls_turn_one_page_at_a_time() {
    let mut doc = built(comic_props(3, settings()));
    assert_eq!(node_page(&doc), "0");
    click(&mut doc, "[data-reader-page-next]");
    assert_eq!(
        node_page(&doc),
        "1",
        "the next control did not turn the page"
    );
    click(&mut doc, "[data-reader-page-next]");
    assert_eq!(node_page(&doc), "2");
    click(&mut doc, "[data-reader-page-next]");
    assert_eq!(
        node_page(&doc),
        "2",
        "a turn past the last page left the book"
    );
    click(&mut doc, "[data-reader-page-prev]");
    assert_eq!(node_page(&doc), "1");
}

/// The page the painted viewer shows, from its own marker.
fn node_page(doc: &dioxus_native::DioxusDocument) -> String {
    attribute(doc, "[data-reader-pages] img", "data-reader-page")
}

/// Contract (design D7, D9; review fix for PR #1166): an EPUB's toolbar turns
/// one chapter at a time, the way the chapter keys do, and neither control
/// leaves the reading order — a book that lists no contents is still readable
/// by pointer.
#[test]
fn the_chapter_controls_turn_one_chapter_at_a_time() {
    let mut doc = built(super::props(settings()));
    assert_eq!(chapter_idx(&doc), "0");
    click(&mut doc, "[data-reader-chapter-next]");
    assert_eq!(
        chapter_idx(&doc),
        "1",
        "the next control did not turn the chapter"
    );
    click(&mut doc, "[data-reader-chapter-next]");
    assert_eq!(chapter_idx(&doc), "2");
    click(&mut doc, "[data-reader-chapter-next]");
    assert_eq!(
        chapter_idx(&doc),
        "2",
        "a turn past the last chapter left the reading order"
    );
    click(&mut doc, "[data-reader-chapter-prev]");
    assert_eq!(chapter_idx(&doc), "1");
}

/// Contract (design D6): a fit measures the viewport against the page's natural
/// size, and a custom fit paints the `[reader]` zoom whatever the viewport is.
#[test]
fn a_fit_measures_the_viewport_against_the_page() {
    assert_eq!(
        scale_bp(PageFitMode::FitWidth, 100, Some(PAGE), (1224.0, 800.0)),
        20_000,
        "fit width did not double the page"
    );
    assert_eq!(
        scale_bp(PageFitMode::FitHeight, 100, Some(PAGE), (1224.0, 396.0)),
        5_000,
        "fit height did not halve the page"
    );
    assert_eq!(
        scale_bp(PageFitMode::Custom, 150, Some(PAGE), (1224.0, 800.0)),
        15_000,
        "a custom fit did not paint the [reader] zoom"
    );
    assert_eq!(
        scale_bp(PageFitMode::FitWidth, 100, None, (1224.0, 800.0)),
        10_000,
        "a page of unknown size did not fall back to the zoom"
    );
    assert_eq!(
        scale_bp(PageFitMode::FitWidth, 100, Some(PAGE), (0.0, 0.0)),
        10_000,
        "a reader that measured no viewport did not fall back to the zoom"
    );
}

/// Contract (design D7): the zoom controls move the zoom a step at a time and
/// hold it inside the range `[reader]` accepts, and the painted page follows.
#[test]
fn the_zoom_controls_move_the_zoom_inside_its_range() {
    let mut doc = built(comic_props(2, settings()));
    assert_eq!(text(&doc, "[data-reader-zoom]"), "100%");
    click(&mut doc, "[data-reader-zoom-in]");
    assert_eq!(text(&doc, "[data-reader-zoom]"), "110%");
    assert_eq!(
        attribute(&doc, "[data-reader-pages] img", "data-reader-scale-bp"),
        "11000",
        "the painted page did not follow the zoom"
    );
    click(&mut doc, "[data-reader-zoom-out]");
    click(&mut doc, "[data-reader-zoom-out]");
    assert_eq!(text(&doc, "[data-reader-zoom]"), "90%");
    assert_eq!(stepped_zoom(300, 1), 300, "the zoom left its upper bound");
    assert_eq!(stepped_zoom(50, -1), 50, "the zoom left its lower bound");
    assert_eq!(stepped_zoom(100, 0), 100, "a zero step moved the zoom");
}

/// Contract (design D6): a zoombar press marks the custom fit, so the toolbar
/// shows the fit the reader holds.
#[test]
fn a_zoom_press_holds_the_custom_fit() {
    let mut doc = built(comic_props(2, settings()));
    assert_eq!(
        painted(&doc, "[data-reader-fit-width][data-reader-active]"),
        1
    );
    click(&mut doc, "[data-reader-zoom-in]");
    assert_eq!(
        painted(&doc, "[data-reader-fit-width][data-reader-active]"),
        0
    );
    click(&mut doc, "[data-reader-fit-width]");
    assert_eq!(
        painted(&doc, "[data-reader-fit-width][data-reader-active]"),
        1
    );
    click(&mut doc, "[data-reader-fit-height]");
    assert_eq!(
        painted(&doc, "[data-reader-fit-height][data-reader-active]"),
        1
    );
}

/// Contract (design D6): a PDF the book host could not open paints the reason
/// and no page viewer, so the reader never shows an empty page for a book it
/// cannot open.
#[test]
fn an_encrypted_pdf_paints_its_reason_instead_of_a_page() {
    let block = PageBlock::Encrypted;
    let doc = built(pages_props(
        PageDocument::blocked("Fixture", block),
        settings(),
    ));
    assert_eq!(painted(&doc, "[data-reader-error]"), 1);
    assert_eq!(
        painted(&doc, "[data-reader-pages]"),
        0,
        "an encrypted PDF painted a page viewer"
    );
    assert!(
        text(&doc, "[data-reader-error]").contains("password"),
        "the reader painted no reason a reader could act on"
    );
}

/// Contract (design D7): the toolbar paints the book's title, where the reader
/// is, how far through it is, and every control the format names.
#[test]
fn the_toolbar_paints_the_title_place_and_controls() {
    let doc = built(pdf_props(&two_page_pdf(), settings()));
    assert_eq!(text(&doc, "[data-reader-title]"), "Fixture");
    assert_eq!(text(&doc, "[data-reader-place]"), "Page 1/2 · 0%");
    for control in [
        "data-reader-close",
        "data-reader-page-prev",
        "data-reader-page-next",
        "data-reader-fit-width",
        "data-reader-fit-height",
        "data-reader-zoom-out",
        "data-reader-zoom-in",
        "data-reader-focus-toggle",
    ] {
        assert_eq!(
            painted(&doc, &format!("[data-reader-toolbar] [{control}]")),
            1,
            "the toolbar painted no {control} control"
        );
    }
    assert_eq!(
        painted(&doc, "[data-reader-toolbar] [data-reader-font-up]"),
        0,
        "a PDF toolbar painted the reading size's controls"
    );
}

/// Contract (design D7): an EPUB's toolbar paints the reading size and the
/// theme, and no page control.
#[test]
fn an_epub_toolbar_paints_the_media_controls() {
    let doc = built(super::props(settings()));
    for control in [
        "data-reader-close",
        "data-reader-font-down",
        "data-reader-font-up",
        "data-reader-theme",
        "data-reader-focus-toggle",
    ] {
        assert_eq!(
            painted(&doc, &format!("[data-reader-toolbar] [{control}]")),
            1,
            "the toolbar painted no {control} control"
        );
    }
    assert_eq!(
        painted(&doc, "[data-reader-toolbar] [data-reader-page-next]"),
        0,
        "an EPUB toolbar painted the page controls"
    );
}

/// Contract (design D7): the reading size and the theme controls move the
/// painted chapter.
#[test]
fn the_media_controls_move_the_painted_chapter() {
    let mut doc = built(super::props(settings()));
    let size = super::font_size_px(settings().epub_font_size_px);
    assert!(
        attribute(&doc, "[data-reader-prose]", "style").contains(&format!("font-size: {size}px")),
        "the chapter did not paint the [reader] size"
    );
    click(&mut doc, "[data-reader-font-up]");
    assert!(
        attribute(&doc, "[data-reader-prose]", "style")
            .contains(&format!("font-size: {}px", size + 2)),
        "the size control did not grow the chapter"
    );
    click(&mut doc, "[data-reader-theme]");
    assert!(
        attribute(&doc, "[data-reader]", "class").contains("reader-theme-sepia"),
        "the theme control did not cycle the palette"
    );
}

/// Contract (design D7, D8): the focus control flips the reader's focus mode and
/// tells the window which state it landed on.
#[test]
fn the_focus_control_flips_the_readers_focus_mode() {
    let record = super::Record::new();
    let mut doc = harnessed(super::props(settings()), &record);
    assert_eq!(
        attribute(&doc, "[data-reader]", "data-reader-focus"),
        "false"
    );
    click(&mut doc, "[data-reader-focus-toggle]");
    assert_eq!(
        attribute(&doc, "[data-reader]", "data-reader-focus"),
        "true",
        "the focus control did not flip the reader's focus mode"
    );
    assert_eq!(record.focusses(), vec![true]);
    click(&mut doc, "[data-reader-focus-toggle]");
    assert_eq!(
        attribute(&doc, "[data-reader]", "data-reader-focus"),
        "false"
    );
    assert_eq!(record.focusses(), vec![true, false]);
}

/// Contract (design D7): a page turn never leaves the document, whatever step
/// the control asks for.
#[test]
fn a_page_turn_stays_inside_the_document() {
    assert_eq!(turned_page(1, 3, 1), 2);
    assert_eq!(turned_page(1, 3, -1), 0);
    assert_eq!(turned_page(2, 3, 1), 2, "a turn left the last page");
    assert_eq!(turned_page(0, 3, -1), 0, "a turn left the first page");
    assert_eq!(turned_page(1, 3, 0), 1, "a zero step moved the page");
    assert_eq!(
        turned_page(9, 3, 1),
        2,
        "a jump past the end left the document"
    );
}

/// Contract (design D8): the toolbar's percentage is the page's share of the
/// pages behind it, in whole percent.
#[test]
fn the_toolbar_paints_the_pages_share_of_the_book() {
    let doc = built(super::ReaderProps {
        position: OpdsReadingPosition::page(4),
        ..comic_props(10, settings())
    });
    assert_eq!(text(&doc, "[data-reader-place]"), "Page 5/10 · 44%");
    assert_eq!(whole_percent(4.0 / 9.0), 44);
    assert_eq!(whole_percent(1.0), 100);
    assert_eq!(whole_percent(-1.0), 0);
}

/// The `[reader]` settings that paint every page at twice its own size,
/// whatever the box is.
fn doubled() -> ReaderSettings {
    ReaderSettings {
        page_fit_mode: PageFitMode::Custom,
        page_zoom_percent: 200,
        ..ReaderSettings::default()
    }
}

/// The `[data-reader-pages]` box the painted page sits in, as `(x, y, width,
/// height)`, and the size its content takes — the range it scrolls.
fn page_box(doc: &DioxusDocument) -> ((f32, f32, f32, f32), (f32, f32)) {
    let box_rect = doc.box_rect("data-reader-pages");
    let dom = doc.inner();
    let content = dom
        .get_node(doc.boxed("data-reader-pages"))
        .map_or((0.0, 0.0), |node| {
            (node.scroll_width(), node.scroll_height())
        });
    (box_rect, content)
}

/// Contract (design D6; review fix for PR #1166): a page the reader zooms past
/// the box holds the size its fit, zoom, and natural size come to, and the box
/// scrolls it in both directions from the page's own top left edge — a page
/// larger than the box stays scrollable instead of being shrunk back into it.
#[test]
fn a_zoomed_page_outgrows_the_box_that_scrolls_it() {
    let mut doc = framed(pdf_props(&two_page_pdf(), doubled()));
    let ((left, top, box_width, box_height), (content_width, content_height)) = page_box(&doc);
    let (page_left, page_top, page_width, page_height) = doc.box_rect("data-reader-page");
    assert!(
        page_width > box_width && page_height > box_height,
        "a doubled {PAGE:?} painted {page_width}x{page_height} in a {box_width}x{box_height} box"
    );
    assert!(
        content_width > box_width && content_height > box_height,
        "the box holds {content_width}x{content_height} of content, no overflow to scroll"
    );
    assert!(
        (page_left - left).abs() < 0.5 && (page_top - top).abs() < 0.5,
        "the page starts at ({page_left}, {page_top}) in a box that starts at ({left}, {top})"
    );
    doc.wheel_over("data-reader-pages", -5.0);
    assert!(
        doc.box_scroll_offset("data-reader-pages") > 0.0,
        "the box did not scroll the page it holds"
    );
}

/// Contract (design D6; review fix for PR #1166): a comic page, whose natural
/// size only its own bytes carry, takes the zoom's share of the box across it —
/// all of the box at the fit, twice of it at twice the zoom. The page carries no
/// image in a headless document, so this reads the size it is painted at and not
/// the box's range, which an image with no height leaves empty.
#[test]
fn a_zoomed_comic_page_takes_the_zooms_share_of_the_box() {
    let fitted = framed(comic_props(3, ReaderSettings::default()));
    let (_, _, fitted_width, _) = fitted.box_rect("data-reader-page");
    let box_width = page_box(&fitted).0.2;
    assert!(
        (fitted_width - box_width).abs() < 0.5,
        "a comic page at its fit painted {fitted_width} in a {box_width} box"
    );
    let zoomed = framed(comic_props(3, doubled()));
    let (_, _, zoomed_width, _) = zoomed.box_rect("data-reader-page");
    let twice = page_box(&zoomed).0.2 * 2.0;
    assert!(
        (zoomed_width - twice).abs() < 0.5,
        "a comic page at twice the zoom painted {zoomed_width}, not {twice}"
    );
}

/// Contract (design D6, D9; review fix for PR #1166): the page a turn lands on
/// starts at the top of the box — the box keeps painting across a turn, so
/// nothing but its own reset moves it there.
#[test]
fn a_turned_to_page_starts_at_the_top() {
    let mut doc = framed(pdf_props(&two_page_pdf(), doubled()));
    doc.wheel_over("data-reader-pages", -5.0);
    assert!(
        doc.box_scroll_offset("data-reader-pages") > 0.0,
        "the fixture page did not scroll"
    );
    click(&mut doc, "[data-reader-page-next]");
    assert_eq!(
        node_page(&doc),
        "1",
        "the next control did not turn the page"
    );
    assert_eq!(
        doc.box_scroll_offset("data-reader-pages"),
        0.0,
        "the page the turn landed on opened at the offset the one before it sat at"
    );
}
