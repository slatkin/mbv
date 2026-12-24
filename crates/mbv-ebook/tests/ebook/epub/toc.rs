//! Contract tests for the table of contents: the EPUB 3 navigation document,
//! the EPUB 2 NCX file that older books carry instead, and the entries each of
//! them names. Every fixture is a synthetic in-memory ZIP: no test reads a file
//! or reaches a server.

use mbv_ebook::epub::{EpubBook, EpubHref, EpubTocEntry};
use rstest::rstest;

use super::{epub_holding, minimal_epub, open_minimal_epub};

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

/// An EPUB 3 navigation document whose second entry is a heading that names no
/// target, the way a book groups the entries of one part, and whose title
/// carries the entity a book writes.
const GROUPED_NAV: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Contents</title></head>
<body>
<nav epub:type="toc">
  <ol>
    <li><a href="text/ch1.xhtml">Part I</a></li>
    <li><span>Part &amp; II</span>
      <ol>
        <li><a href="text/ch2.xhtml">Chapter Two</a></li>
      </ol>
    </li>
  </ol>
</nav>
</body></html>"#;

/// An EPUB 3 navigation document whose second entry is an `a` that declares no
/// `href`, the way a book groups the entries of one part in an anchor.
const UNLINKED_ANCHOR_NAV: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Contents</title></head>
<body>
<nav epub:type="toc">
  <ol>
    <li><a href="text/ch1.xhtml">Part I</a></li>
    <li><a>Part &amp; II</a>
      <ol>
        <li><a href="text/ch2.xhtml">Chapter Two</a></li>
      </ol>
    </li>
  </ol>
</nav>
</body></html>"#;

/// An EPUB 2 NCX file whose second point carries a label and no target, the way
/// a book groups the points of one part.
const GROUPED_NCX: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <navMap>
    <navPoint id="n1" playOrder="1">
      <navLabel><text>Part I</text></navLabel>
      <content src="text/ch1.xhtml"/>
    </navPoint>
    <navPoint id="n2" playOrder="2">
      <navLabel><text>Part &amp; II</text></navLabel>
      <content src=""/>
      <navPoint id="n2a" playOrder="3">
        <navLabel><text>Chapter Two</text></navLabel>
        <content src="text/ch2.xhtml"/>
      </navPoint>
    </navPoint>
  </navMap>
</ncx>"#;

/// Review findings 1, 2, and 17 of PR #1166: a heading that names no target
/// keeps an entry of its own and the entries nested under it, instead of
/// handing them to the entry before it; the entity in its title resolves even
/// though no anchor is open, and an `a` without an `href` is such a heading.
#[rstest]
#[case(nav_opf(), "OEBPS/nav.xhtml", GROUPED_NAV)]
#[case(nav_opf(), "OEBPS/nav.xhtml", UNLINKED_ANCHOR_NAV)]
#[case(ncx_opf(), "OEBPS/toc.ncx", GROUPED_NCX)]
fn an_unlinked_heading_keeps_the_entries_beneath_it(
    #[case] opf: String,
    #[case] document: &str,
    #[case] markup: &str,
) {
    assert_eq!(
        toc_of(&opf, document, markup),
        [
            EpubTocEntry {
                title: "Part I".to_owned(),
                href: EpubHref::Internal {
                    spine_idx: 0,
                    fragment: None,
                },
                children: Vec::new(),
            },
            EpubTocEntry {
                title: "Part & II".to_owned(),
                href: EpubHref::External(String::new()),
                children: vec![EpubTocEntry {
                    title: "Chapter Two".to_owned(),
                    href: EpubHref::Internal {
                        spine_idx: 1,
                        fragment: None,
                    },
                    children: Vec::new(),
                }],
            },
        ]
    );
}
