//! Contract tests for the PDF reader: the page count and page sizes a document
//! reports, the outline it carries, what a rasterized page is, and what a
//! document this build cannot read says. Every fixture is a PDF built in
//! memory: no test reads a file or reaches a server.

use std::sync::Arc;

use mbv_ebook::{EbookError, PdfBook, PdfOutlineEntry, PdfPageInfo};
use rstest::rstest;

/// The eight bytes every PNG starts with.
const PNG_MAGIC: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// US Letter in points: the page size the fixtures' `/MediaBox` names.
const LETTER: &str = "[0 0 612 792]";

/// Assembles a PDF from object bodies, numbered from 1 in the order given, with
/// a cross-reference table pointing at where each body landed.
fn build_pdf(objects: &[&str], trailer: &str) -> Vec<u8> {
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< {trailer} >>\nstartxref\n{xref_offset}\n%%EOF\n").as_bytes(),
    );
    pdf
}

/// A content stream showing `text`, in the stream body a `/Length` fits.
fn content_stream(text: &str) -> String {
    let content = format!("BT /F1 24 Tf 72 700 Td ({text}) Tj ET");
    format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

/// The trailer entries a one-page document needs.
fn one_page_trailer(object_count: usize) -> String {
    format!("/Size {} /Root 1 0 R", object_count + 1)
}

/// A one-page PDF whose single page is `media_box` points, showing `Hello` in
/// Helvetica.
fn one_page_pdf(media_box: &str) -> Vec<u8> {
    let content = content_stream("Hello");
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox {media_box} /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
    );
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &page,
        &content,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ];
    build_pdf(&objects, &one_page_trailer(objects.len()))
}

/// A two-page PDF whose outline names one page outright and another through a
/// named destination, with one bookmark nested under the first.
fn outlined_pdf() -> Vec<u8> {
    let content = content_stream("Hello");
    // "Second Chapter", UTF-16BE as a writer encodes a non-ASCII title.
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R /Names << /Dests 9 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
        &content,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 6 0 R >>",
        &content,
        "<< /Type /Outlines /First 8 0 R /Last 10 0 R /Count 3 >>",
        "<< /Title (First Chapter) /Parent 7 0 R /First 11 0 R /Next 10 0 R /Dest [5 0 R /Fit] >>",
        "<< /Names [(Chapter Two) [3 0 R /Fit]] >>",
        "<< /Title <FEFF005300650063006F006E006400200043006800610070007400650072> /Parent 7 0 R /Prev 8 0 R /Dest /Chapter#20Two >>",
        "<< /Title (Section) /Parent 8 0 R /Dest [3 0 R /XYZ 0 792 0] >>",
    ];
    build_pdf(&objects, &one_page_trailer(objects.len()))
}

/// A two-page PDF whose named destinations sit in the two leaves of a `/Kids`
/// name tree, the way a writer splits a tree that outgrew one node, with its
/// only bookmark naming a destination the second leaf holds.
fn split_name_tree_pdf() -> Vec<u8> {
    let content = content_stream("Hello");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R /Names << /Dests 9 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
        &content,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 6 0 R >>",
        &content,
        "<< /Type /Outlines /First 8 0 R /Last 8 0 R /Count 1 >>",
        "<< /Title (Second Chapter) /Parent 7 0 R /Dest /Chapter#20Two >>",
        "<< /Kids [10 0 R 11 0 R] >>",
        "<< /Limits [(Chapter One) (Chapter One)] /Names [(Chapter One) [3 0 R /Fit]] >>",
        "<< /Limits [(Chapter Two) (Chapter Two)] /Names [(Chapter Two) [5 0 R /Fit]] >>",
    ];
    build_pdf(&objects, &one_page_trailer(objects.len()))
}

/// A two-page PDF whose `/Kids` name tree holds a kid that is not a node at
/// all, the way a corrupt file leaves one among the leaves, with its only
/// bookmark naming a destination the leaf after it holds.
fn name_tree_with_a_bad_kid_pdf() -> Vec<u8> {
    let content = content_stream("Hello");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R /Names << /Dests 9 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
        &content,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 6 0 R >>",
        &content,
        "<< /Type /Outlines /First 8 0 R /Last 8 0 R /Count 1 >>",
        "<< /Title (Second Chapter) /Parent 7 0 R /Dest /Chapter#20Two >>",
        "<< /Kids [10 0 R 11 0 R] >>",
        "(not a node)",
        "<< /Limits [(Chapter Two) (Chapter Two)] /Names [(Chapter Two) [5 0 R /Fit]] >>",
    ];
    build_pdf(&objects, &one_page_trailer(objects.len()))
}

/// A two-page PDF whose `/Names` array holds a malformed pair between two good
/// ones, the way a corrupt file loses a name, with its only bookmark naming the
/// destination the last pair holds.
fn name_tree_with_a_bad_pair_pdf() -> Vec<u8> {
    let content = content_stream("Hello");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R /Names << /Dests 9 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
        &content,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 6 0 R >>",
        &content,
        "<< /Type /Outlines /First 8 0 R /Last 8 0 R /Count 1 >>",
        "<< /Title (Third Chapter) /Parent 7 0 R /Dest /Chapter#20Three >>",
        "<< /Names [(Chapter One) [3 0 R /Fit] /Broken (bogus) (Chapter Three) [5 0 R /Fit]] >>",
    ];
    build_pdf(&objects, &one_page_trailer(objects.len()))
}

/// A one-page PDF carrying the `/Encrypt` dictionary a writer emits for a
/// password-protected file: `/U` is arbitrary bytes, so no password opens it.
fn encrypted_pdf() -> Vec<u8> {
    let content = content_stream("Hello");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
        &content,
        "<< /Filter /Standard /V 1 /R 2 /P -4 /O <4141414141414141414141414141414141414141414141414141414141414141> /U <4242424242424242424242424242424242424242424242424242424242424242> >>",
    ];
    let trailer = format!(
        "/Size {} /Root 1 0 R /Encrypt 5 0 R /ID [<00112233> <00112233>]",
        objects.len() + 1
    );
    build_pdf(&objects, &trailer)
}

/// The pixel size of the PNG in `png`, once `image` decodes it.
fn png_size(png: &[u8]) -> (u32, u32) {
    let image = image::load_from_memory(png).unwrap();
    (image.width(), image.height())
}

#[test]
fn a_pdf_opens_with_one_page_per_page_object() {
    let book = PdfBook::open(Arc::new(one_page_pdf(LETTER))).unwrap();

    assert_eq!(book.page_count(), 1);
}

#[test]
fn a_page_keeps_the_natural_size_its_media_box_names() {
    let book = PdfBook::open(Arc::new(one_page_pdf(LETTER))).unwrap();

    assert_eq!(
        book.pages[0],
        PdfPageInfo {
            width_points: 612.0,
            height_points: 792.0,
        }
    );
}

#[test]
fn a_rendered_page_is_a_png() {
    let book = PdfBook::open(Arc::new(one_page_pdf(LETTER))).unwrap();

    let png = book.render_page_png(0, 1.0).unwrap();

    assert!(
        png.starts_with(PNG_MAGIC),
        "a rendered page should be a PNG, got {png:?}"
    );
}

#[test]
fn a_rendered_page_carries_the_content_it_draws() {
    let book = PdfBook::open(Arc::new(one_page_pdf(LETTER))).unwrap();

    let png = book.render_page_png(0, 1.0).unwrap();

    let page = image::load_from_memory(&png).unwrap().to_rgba8();
    assert!(
        page.pixels().any(|pixel| pixel.0 != [255, 255, 255, 255]),
        "a rasterized page should draw its text on the white page"
    );
}

#[rstest]
#[case(1.0, (612, 792))]
#[case(2.0, (1224, 1584))]
#[case(0.5, (306, 396))]
fn a_page_rasterizes_at_the_scale_it_is_asked_for(
    #[case] scale: f32,
    #[case] expected: (u32, u32),
) {
    let book = PdfBook::open(Arc::new(one_page_pdf(LETTER))).unwrap();

    let png = book.render_page_png(0, scale).unwrap();

    assert_eq!(png_size(&png), expected);
}

#[test]
fn a_page_past_the_last_page_is_out_of_range() {
    let book = PdfBook::open(Arc::new(one_page_pdf(LETTER))).unwrap();

    assert!(matches!(
        book.render_page_png(1, 1.0),
        Err(EbookError::OutOfRange { index: 1, count: 1 })
    ));
}

#[test]
fn a_password_protected_pdf_is_encrypted() {
    assert!(matches!(
        PdfBook::open(Arc::new(encrypted_pdf())),
        Err(EbookError::EncryptedPdf)
    ));
}

#[rstest]
#[case(b"this is not a PDF, it is a haiku")]
#[case(b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n")]
#[case(b"")]
fn bytes_that_are_not_a_readable_pdf_are_invalid(#[case] bytes: &[u8]) {
    assert!(matches!(
        PdfBook::open(Arc::new(bytes.to_vec())),
        Err(EbookError::InvalidPdf { .. })
    ));
}

#[test]
fn a_pdf_without_an_outline_has_none() {
    let book = PdfBook::open(Arc::new(one_page_pdf(LETTER))).unwrap();

    assert_eq!(book.outline(), []);
}

#[test]
fn an_outline_names_its_pages_and_nests_its_sections() {
    let book = PdfBook::open(Arc::new(outlined_pdf())).unwrap();

    assert_eq!(
        book.outline(),
        [
            PdfOutlineEntry {
                title: "First Chapter".to_owned(),
                page_index: Some(1),
                children: vec![PdfOutlineEntry {
                    title: "Section".to_owned(),
                    page_index: Some(0),
                    children: Vec::new(),
                }],
            },
            PdfOutlineEntry {
                title: "Second Chapter".to_owned(),
                page_index: Some(0),
                children: Vec::new(),
            },
        ]
    );
}

/// Review finding 18 of PR #1166: a named destination the `/Kids` of a name
/// tree holds names the page the bookmark jumps to.
#[test]
fn a_destination_in_a_name_tree_kid_names_its_page() {
    let book = PdfBook::open(Arc::new(split_name_tree_pdf())).unwrap();

    assert_eq!(
        book.outline(),
        [PdfOutlineEntry {
            title: "Second Chapter".to_owned(),
            page_index: Some(1),
            children: Vec::new(),
        }]
    );
}

/// Review finding 3 of PR #1166, kids half: a kid that is not a node at all is
/// skipped so the kids after it still read.
#[test]
fn a_name_tree_skips_a_kid_that_is_not_a_node() {
    let book = PdfBook::open(Arc::new(name_tree_with_a_bad_kid_pdf())).unwrap();

    assert_eq!(
        book.outline(),
        [PdfOutlineEntry {
            title: "Second Chapter".to_owned(),
            page_index: Some(1),
            children: Vec::new(),
        }]
    );
}

/// Review finding 3 of PR #1166, pairs half: a malformed pair is skipped
/// without ending the list, and without handing a name the destination of the
/// pair after it.
#[test]
fn a_name_tree_skips_a_malformed_name_pair() {
    let book = PdfBook::open(Arc::new(name_tree_with_a_bad_pair_pdf())).unwrap();

    assert_eq!(
        book.outline(),
        [PdfOutlineEntry {
            title: "Third Chapter".to_owned(),
            page_index: Some(1),
            children: Vec::new(),
        }]
    );
}
