//! Contract tests for the chapter converter: the nodes a chapter's markup
//! becomes, the whitespace it keeps, the entities it resolves, and the contents
//! a chapter this build cannot read reports. Every fixture is an in-memory
//! document: no test reads a file or reaches a server.

use mbv_ebook::EbookError;
use mbv_ebook::epub::{
    EpubHref, EpubNode, EpubTableRow, InlineKind, TextAlign, parse_chapter_xhtml,
};
use rstest::rstest;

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

/// Review finding 3: a blank `src` resolved to the chapter directory itself.
#[rstest]
#[case(r#"<img alt="x"/>"#)]
#[case(r#"<img src=""/>"#)]
#[case(r#"<img src="  "/>"#)]
fn an_image_without_a_source_is_no_image(#[case] markup: &str) {
    let body = format!("{markup}<p>text</p>");

    assert_eq!(parse_body(&body), [paragraph("text")]);
}

/// Review finding 7 of PR #1166: the space an inline run keeps at its edge is
/// what holds its words apart from the ones around it, so trimming it joins
/// them into one word.
#[test]
fn a_space_inside_an_inline_run_keeps_the_words_apart() {
    assert_eq!(
        parse_body("<p><strong>Note: </strong>Read this</p><p>Run<code> it</code> now</p>"),
        [
            EpubNode::Paragraph {
                id: None,
                align: TextAlign::Left,
                children: vec![
                    EpubNode::Inline {
                        kind: InlineKind::Strong,
                        id: None,
                        children: vec![EpubNode::Text("Note: ".to_owned())],
                    },
                    EpubNode::Text("Read this".to_owned()),
                ],
            },
            EpubNode::Paragraph {
                id: None,
                align: TextAlign::Left,
                children: vec![
                    EpubNode::Text("Run".to_owned()),
                    EpubNode::Code {
                        text: " it".to_owned(),
                    },
                    EpubNode::Text(" now".to_owned()),
                ],
            },
        ]
    );
}

/// Review finding 7 of PR #1166, preformatted half: a `pre` keeps the
/// whitespace it is written with, indentation included.
#[test]
fn an_indented_preformatted_block_keeps_its_indentation() {
    assert_eq!(
        parse_body("<pre>  let x = 1;\n    let y = 2;</pre>"),
        [EpubNode::Pre {
            id: None,
            text: "  let x = 1;\n    let y = 2;".to_owned(),
        }]
    );
}

/// Review finding 4 of PR #1166: the newline a document writes directly after
/// `<pre>` and the one directly before `</pre>` are not lines of their own,
/// while every other newline and the indentation stay.
#[rstest]
#[case("<pre>\nlet x = 1;\n</pre>", "let x = 1;")]
#[case("<pre>\r\nlet x = 1;\r\n</pre>", "let x = 1;")]
#[case("<pre>\nlet x = 1;</pre>", "let x = 1;")]
#[case("<pre>let x = 1;\n</pre>", "let x = 1;")]
#[case("<pre>\n<code>let x = 1;\n</code></pre>", "let x = 1;")]
#[case(
    "<pre>\n  let x = 1;\n\n  let y = 2;\n</pre>",
    "  let x = 1;\n\n  let y = 2;"
)]
fn a_preformatted_block_drops_the_newline_at_its_edges(#[case] markup: &str, #[case] text: &str) {
    assert_eq!(
        parse_body(markup),
        [EpubNode::Pre {
            id: None,
            text: text.to_owned(),
        }]
    );
}

/// Review finding 8 of PR #1166: an entity outside the five XML ones names the
/// character it stands for, and one nothing defines keeps its source text.
#[test]
fn an_html_entity_names_the_character_it_stands_for() {
    assert_eq!(
        parse_body("<p>Wait&mdash;what, caf&eacute; &bogus;</p>"),
        [paragraph("Wait—what, café &bogus;")]
    );
}

/// Review finding 13 of PR #1166: an entity in an attribute names its character
/// instead of failing the chapter it appears in, and an unknown one keeps its
/// source text.
#[test]
fn an_html_entity_in_an_attribute_names_its_character() {
    assert_eq!(
        parse_body(r#"<img src="../images/cover.png" alt="Caf&eacute; &bogus;"/>"#),
        [EpubNode::Image {
            src_zip_path: "OEBPS/images/cover.png".to_owned(),
            alt: "Café &bogus;".to_owned(),
            id: None,
        }]
    );
}

/// Review finding 24 of PR #1166: a caption is a node of its own before the
/// table, not text the row builder drops.
#[test]
fn a_table_caption_stays_before_the_table() {
    assert_eq!(
        parse_body("<table><caption>Table 1</caption><tr><td>a</td></tr></table>"),
        [
            EpubNode::Block {
                id: None,
                children: vec![EpubNode::Text("Table 1".to_owned())],
            },
            EpubNode::Table {
                id: None,
                rows: vec![EpubTableRow {
                    cells: vec![vec![EpubNode::Text("a".to_owned())]],
                }],
            },
        ]
    );
}

/// Regression (PR #1166 manual testing): Calibre cover pages wrap the cover in
/// `<svg><image xlink:href="..."/></svg>`. Internal images survive as
/// `EpubNode::Image`, while SVG scripts, shapes, text, and external URLs stay
/// dropped.
#[test]
fn an_svg_cover_image_survives_while_svg_scripts_and_shapes_drop() {
    let body = r#"<div>
      <svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">
        <script>alert(1)</script>
        <text>ignored</text>
        <image width="333" height="500" xlink:href="../images/cover.jpeg"/>
        <image href="https://evil.example/track.png"/>
      </svg>
    </div>"#;

    assert_eq!(
        parse_body(body),
        [EpubNode::Block {
            id: None,
            children: vec![EpubNode::Image {
                src_zip_path: "OEBPS/images/cover.jpeg".to_owned(),
                alt: String::new(),
                id: None,
            }],
        }]
    );
}

/// Regression (PR #1166 manual testing): publishers style chapter titles and
/// inline bold/italic via CSS classes (`<p class="PT">`, `<p class="CT">`,
/// `<span class="calibre3">`, `<span class="ePub-I">`). Safe semantic CSS
/// extraction promotes chapter titles to headings and preserves emphasis.
#[test]
fn css_heading_and_emphasis_classes_promote_titles_and_inlines() {
    let xhtml = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml">
  <head>
    <style type="text/css">
      .PT { font-size: 2em; text-align: center; }
      .CT { font-size: 1.66667em; text-align: center; }
      .calibre3 { font-size: 1.83333em; }
      .ePub-B { font-weight: bold; }
      .ePub-I { font-style: italic; }
    </style>
  </head>
  <body>
    <p class="PT" id="ch1"><span class="ePub-B">1</span></p>
    <p class="CT"><span class="ePub-I">News Comes to Edonomee</span></p>
    <p><span class="calibre3"><span class="ePub-B">PROLOGUE</span></span></p>
    <p>Prose with <span class="ePub-I">emphasis</span>.</p>
  </body>
</html>"#;

    let nodes = parse_chapter_xhtml(xhtml, "OEBPS/text", 0, &spine_hrefs()).unwrap();

    assert_eq!(
        nodes,
        [
            EpubNode::Heading {
                level: 1,
                id: Some("ch1".to_owned()),
                align: TextAlign::Center,
                children: vec![EpubNode::Inline {
                    kind: InlineKind::Strong,
                    id: None,
                    children: vec![EpubNode::Text("1".to_owned())],
                }],
            },
            EpubNode::Heading {
                level: 2,
                id: None,
                align: TextAlign::Center,
                children: vec![EpubNode::Inline {
                    kind: InlineKind::Emphasis,
                    id: None,
                    children: vec![EpubNode::Text("News Comes to Edonomee".to_owned())],
                }],
            },
            EpubNode::Heading {
                level: 1,
                id: None,
                align: TextAlign::Left,
                children: vec![EpubNode::Inline {
                    kind: InlineKind::Span,
                    id: None,
                    children: vec![EpubNode::Inline {
                        kind: InlineKind::Strong,
                        id: None,
                        children: vec![EpubNode::Text("PROLOGUE".to_owned())],
                    }],
                }],
            },
            EpubNode::Paragraph {
                id: None,
                align: TextAlign::Left,
                children: vec![
                    EpubNode::Text("Prose with ".to_owned()),
                    EpubNode::Inline {
                        kind: InlineKind::Emphasis,
                        id: None,
                        children: vec![EpubNode::Text("emphasis".to_owned())],
                    },
                    EpubNode::Text(".".to_owned()),
                ],
            },
        ]
    );
}
