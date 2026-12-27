//! Headless tests of the contents drawer (design D7 of
//! `add-opds-ebook-reader`): a book that lists contents paints its toggle, the
//! drawer opens beside the page with the entries indented by depth, and a press
//! on an entry jumps where the entry points.

use mbv_config::ReaderSettings;
use mbv_ebook::{EpubHref, EpubTocEntry};

use super::super::{TocEntry, TocTarget, epub_toc};
use super::{attribute, built, click, painted, pdf_props, props, text, two_page_pdf};

/// The `[reader]` settings a contents test opens at.
fn settings() -> ReaderSettings {
    ReaderSettings::default()
}

/// Contract (design D7): a book listing no contents paints no toggle, so the
/// toolbar never offers a drawer with nothing in it.
#[test]
fn a_book_without_contents_paints_no_toggle() {
    let doc = built(pdf_props(&two_page_pdf(), settings()));
    assert_eq!(painted(&doc, "[data-reader-toc-toggle]"), 0);
    assert_eq!(painted(&doc, "[data-reader-toc]"), 0);
}

/// Contract (design D7): a book with contents paints its toggle, and a press
/// opens the drawer with one indented entry per bookmark.
#[test]
fn the_toggle_opens_the_drawer_with_the_books_entries() {
    let mut doc = built(pdf_props(&super::outlined_pdf(), settings()));
    assert_eq!(painted(&doc, "[data-reader-toc-toggle]"), 1);
    assert_eq!(
        painted(&doc, "[data-reader-toc]"),
        0,
        "the drawer opened before its toggle was pressed"
    );
    click(&mut doc, "[data-reader-toc-toggle]");
    assert_eq!(painted(&doc, "[data-reader-toc]"), 1);
    assert_eq!(
        painted(&doc, "[data-reader-toc] [data-reader-toc-cover]"),
        1,
        "the Contents sidebar paints the book's cover image in its Hero header"
    );
    assert_eq!(
        painted(&doc, "[data-reader-toc] [data-reader-toc-entry]"),
        3
    );
    let depths = crate::window::test_fixture::marked_values(
        &doc,
        "data-reader-toc-entry",
        "data-reader-toc-depth",
    );
    assert_eq!(depths, vec!["0", "1", "0"], "the entries lost their depth");
    assert_eq!(
        text(&doc, "[data-reader-toc] [data-reader-toc-entry]"),
        "First Chapter"
    );
    click(&mut doc, "[data-reader-toc-toggle]");
    assert_eq!(
        painted(&doc, "[data-reader-toc]"),
        0,
        "the toggle did not close the drawer"
    );
}

/// Contract (design D7, D8): a press on an entry jumps to the page it points
/// at, so the drawer is a way through the book and not a picture of it.
#[test]
fn a_press_on_an_entry_jumps_where_it_points() {
    let mut doc = built(pdf_props(&super::outlined_pdf(), settings()));
    assert_eq!(text(&doc, "[data-reader-place]"), "Page 1/2 · 0%");
    click(&mut doc, "[data-reader-toc-toggle]");
    click(&mut doc, "[data-reader-toc] [data-reader-toc-entry]");
    assert_eq!(
        text(&doc, "[data-reader-place]"),
        "Page 2/2 · 100%",
        "the entry did not jump to the page it names"
    );
    assert_eq!(
        attribute(&doc, "[data-reader-pages] img", "data-reader-page"),
        "1"
    );
}

/// Contract (design D5, D7): an EPUB's contents flatten with one level of
/// indentation per nest, and an entry that leaves the window paints as text.
#[test]
fn an_epubs_contents_flatten_by_depth() {
    let entries = vec![
        EpubTocEntry {
            title: "One".to_owned(),
            href: EpubHref::Internal {
                spine_idx: 0,
                fragment: None,
            },
            children: vec![EpubTocEntry {
                title: "Two".to_owned(),
                href: EpubHref::Internal {
                    spine_idx: 1,
                    fragment: Some("target".to_owned()),
                },
                children: Vec::new(),
            }],
        },
        EpubTocEntry {
            title: "Away".to_owned(),
            href: EpubHref::External("https://example.com/away".to_owned()),
            children: Vec::new(),
        },
    ];
    assert_eq!(
        epub_toc(&entries),
        vec![
            TocEntry {
                title: "One".to_owned(),
                depth: 0,
                target: TocTarget::Chapter {
                    spine_idx: 0,
                    fragment: None,
                },
            },
            TocEntry {
                title: "Two".to_owned(),
                depth: 1,
                target: TocTarget::Chapter {
                    spine_idx: 1,
                    fragment: Some("target".to_owned()),
                },
            },
            TocEntry {
                title: "Away".to_owned(),
                depth: 0,
                target: TocTarget::None,
            },
        ]
    );
}

/// Contract (design D7): an EPUB without a contents document paints no toggle,
/// so the toolbar offers nothing the book does not have.
#[test]
fn an_epub_without_a_navigation_document_paints_no_toggle() {
    let doc = built(props(settings()));
    assert_eq!(painted(&doc, "[data-reader-toc-toggle]"), 0);
}
