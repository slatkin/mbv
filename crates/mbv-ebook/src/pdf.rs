//! PDF documents: the pages they hold, their natural size, the outline a
//! reader opens its table of contents from, and page rasterization.
//!
//! `hayro` parses and rasterizes on the CPU in pure Rust, so a PDF needs no C
//! library and no GPU; this module is the small surface mbv reads a document
//! through.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use hayro_syntax::object::{Array, Dict, MaybeRef, Object, ObjectIdentifier, String as PdfString};
use hayro_syntax::page::Page;
use hayro_syntax::{LoadPdfError, Pdf};
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};

use crate::error::EbookError;

/// The smallest scale a render honors: below it a page would rasterize to a
/// few pixels or none.
const MIN_SCALE: f32 = 0.05;

/// The largest scale a render honors: the rasterizer addresses pixels with 16
/// bits, and a viewport that asks for more than this is a bug, not a request.
const MAX_SCALE: f32 = 8.0;

/// How deep an outline may nest before the rest of it is dropped. Bookmarks
/// nest a handful of levels; deeper means a malformed loop.
const MAX_OUTLINE_DEPTH: usize = 32;

/// How many outline entries one document may contribute, so a PDF whose
/// bookmarks link back to themselves cannot fill memory.
const MAX_OUTLINE_ENTRIES: usize = 4096;

/// How many hops a destination may take through named destinations before it
/// is treated as a loop.
const MAX_DESTINATION_DEPTH: usize = 8;

/// How deep a name tree may nest before the rest of it is dropped. A tree of
/// names nests a handful of levels; deeper means a malformed loop.
const MAX_NAME_TREE_DEPTH: usize = 32;

/// How many nodes of a destination name tree one document may contribute, so a
/// tree a hostile file grows without bound cannot stop the reader. A long LaTeX
/// book names tens of thousands of destinations, so the budget is generous.
const MAX_NAME_TREE_NODES: usize = 65_536;

/// The natural size of one PDF page, in points (1/72 inch), as the page is
/// meant to be displayed: a rotated page reads landscape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfPageInfo {
    /// The page width in points.
    pub width_points: f32,
    /// The page height in points.
    pub height_points: f32,
}

/// One bookmark of a PDF outline, and the bookmarks nested under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfOutlineEntry {
    /// The label the document gives the bookmark.
    pub title: String,
    /// The page the bookmark jumps to, or `None` when the document points it
    /// somewhere this reader cannot resolve.
    pub page_index: Option<usize>,
    /// The bookmarks nested under this one.
    pub children: Vec<PdfOutlineEntry>,
}

/// A PDF document: how many pages it holds, how big each of them is, and its
/// outline. Page pixels are rasterized on demand from the document this read
/// once, so a page render parses nothing again.
pub struct PdfBook {
    /// The natural size of each page, in the document's order.
    pub pages: Vec<PdfPageInfo>,
    /// The outline, as read when the document was opened.
    outline: Vec<PdfOutlineEntry>,
    /// The parsed document, holding the caller's bytes without copying them.
    document: Pdf,
}

impl fmt::Debug for PdfBook {
    /// The page sizes and the outline, never the parsed document.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PdfBook")
            .field("pages", &self.pages)
            .field("outline", &self.outline)
            .finish_non_exhaustive()
    }
}

impl PdfBook {
    /// Opens the PDF held in `bytes`.
    ///
    /// The bytes travel as one shared handle into the parsed document, so a
    /// caller that holds them as an [`Arc`] opens a book without copying it.
    ///
    /// # Errors
    ///
    /// Returns [`EbookError::EncryptedPdf`] when the document is password
    /// protected, and [`EbookError::InvalidPdf`] when it is not a readable PDF.
    pub fn open(bytes: Arc<Vec<u8>>) -> Result<Self, EbookError> {
        let document = load(bytes)?;
        let pages = document.pages().iter().map(page_info).collect();
        let outline = read_outline(&document);
        Ok(Self {
            pages,
            outline,
            document,
        })
    }

    /// The number of pages the document holds.
    #[must_use]
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// The outline the document carries, in reading order. A document without
    /// bookmarks has none: an empty table of contents, not a broken one.
    #[must_use]
    pub fn outline(&self) -> &[PdfOutlineEntry] {
        &self.outline
    }

    /// Rasterizes the page at `page_idx` into PNG bytes.
    ///
    /// `scale` is a multiple of the page's natural size: `1.0` renders it at
    /// the size its own points describe. It is clamped to the range a reader
    /// can usefully display.
    ///
    /// # Errors
    ///
    /// Returns [`EbookError::OutOfRange`] when `page_idx` is past the last
    /// page, and [`EbookError::ImageEncode`] when the rasterized pixels cannot
    /// be written as a PNG.
    pub fn render_page_png(&self, page_idx: usize, scale: f32) -> Result<Vec<u8>, EbookError> {
        let count = self.page_count();
        let out_of_range = EbookError::OutOfRange {
            index: page_idx,
            count,
        };
        let page = self.document.pages().get(page_idx).ok_or(out_of_range)?;
        let scale = scale.clamp(MIN_SCALE, MAX_SCALE);
        let pixmap = render(
            page,
            &RenderCache::new(),
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let pixels = to_straight_alpha(pixmap.data_as_u8_slice());
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(
                &pixels,
                u32::from(pixmap.width()),
                u32::from(pixmap.height()),
                ExtendedColorType::Rgba8,
            )
            .map_err(EbookError::ImageEncode)?;
        Ok(png)
    }
}

/// Reads the document held in `bytes`.
fn load(bytes: Arc<Vec<u8>>) -> Result<Pdf, EbookError> {
    Pdf::new(bytes).map_err(|error| match error {
        LoadPdfError::Decryption(_) => EbookError::EncryptedPdf,
        LoadPdfError::Invalid => EbookError::InvalidPdf {
            detail: "the document is not a readable PDF".to_owned(),
        },
    })
}

/// The natural size of `page`.
fn page_info(page: &Page<'_>) -> PdfPageInfo {
    let (width_points, height_points) = page.render_dimensions();
    PdfPageInfo {
        width_points,
        height_points,
    }
}

/// Turns the rasterizer's premultiplied RGBA8 pixels into the straight-alpha
/// pixels a PNG stores, borrowing them while every pixel is already opaque: an
/// opaque page is written as it was rasterized, with no copy.
fn to_straight_alpha(premultiplied: &[u8]) -> Cow<'_, [u8]> {
    if premultiplied
        .as_chunks::<4>()
        .0
        .iter()
        .all(|pixel| pixel[3] == u8::MAX)
    {
        return Cow::Borrowed(premultiplied);
    }
    let mut pixels = premultiplied.to_vec();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        if alpha == u16::from(u8::MAX) {
            continue;
        }
        if alpha == 0 {
            pixel.fill(0);
            continue;
        }
        for channel in &mut pixel[..3] {
            let straight = (u16::from(*channel) * u16::from(u8::MAX) + alpha / 2) / alpha;
            *channel = u8::try_from(straight).unwrap_or(u8::MAX);
        }
    }
    Cow::Owned(pixels)
}

/// The named destinations an outline can point at, keyed by the name the
/// document stores them under.
struct NamedDestinations<'a> {
    entries: HashMap<Vec<u8>, Object<'a>>,
}

impl<'a> NamedDestinations<'a> {
    /// Reads both the name tree (`/Names /Dests`) and the older `/Dests`
    /// dictionary at the document root.
    fn read(root: &Dict<'a>) -> Self {
        let mut tree = NameTree::new();
        if let Some(names) = root.get::<Dict<'a>>("Names")
            && let Some(dests) = names.get::<Dict<'a>>("Dests")
        {
            tree.read(&dests, 0);
        }
        let mut entries = tree.entries;
        if let Some(dests) = root.get::<Dict<'a>>("Dests") {
            for name in dests.keys() {
                if let Some(destination) = dests.get::<Object<'a>>(name.as_ref()) {
                    entries.insert(name.as_ref().to_vec(), destination);
                }
            }
        }
        Self { entries }
    }

    /// The destination stored under `name`.
    fn get(&self, name: &[u8]) -> Option<Object<'a>> {
        self.entries.get(name).cloned()
    }
}

/// The destinations one walk of a destination name tree has read.
///
/// A document with more names than one node holds puts them in the leaves and
/// gives the root those kids instead of a `/Names` array, so reading the root
/// alone finds nothing.
struct NameTree<'a> {
    /// The destinations read so far, keyed by the name they are stored under.
    entries: HashMap<Vec<u8>, Object<'a>>,
    /// The nodes already walked, so a tree whose kids name their own ancestors
    /// is walked once.
    visited: HashSet<ObjectIdentifier>,
    /// How many nodes the walk may still read.
    budget: usize,
}

impl<'a> NameTree<'a> {
    /// An empty walk with the whole node budget.
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            visited: HashSet::new(),
            budget: MAX_NAME_TREE_NODES,
        }
    }

    /// Reads the pairs of one node of the tree, following the `/Kids` it splits
    /// into.
    ///
    /// `depth` bounds a tree whose nodes are written inline, and the budget
    /// bounds one whose kids share nodes faster than they add them.
    fn read(&mut self, node: &Dict<'a>, depth: usize) {
        if depth > MAX_NAME_TREE_DEPTH || self.budget == 0 {
            return;
        }
        if let Some(id) = node.obj_id()
            && !self.visited.insert(id)
        {
            return;
        }
        self.budget -= 1;
        if let Some(array) = node.get::<Array<'a>>("Names") {
            read_name_pairs(&array, &mut self.entries);
        }
        if let Some(kids) = node.get::<Array<'a>>("Kids") {
            for kid in kids.filter_iter::<Dict<'a>>() {
                self.read(&kid, depth + 1);
            }
        }
    }
}

/// Reads the name/destination pairs of a `/Names` array into `entries`.
///
/// The names and the destinations alternate, so every pair is read by position:
/// a pair this build cannot read is skipped without ending the list, and
/// without handing a name the destination of the pair after it.
fn read_name_pairs<'a>(array: &Array<'a>, entries: &mut HashMap<Vec<u8>, Object<'a>>) {
    let mut items = array.iter::<Object<'a>>();
    while let Some(name) = items.next() {
        let Some(destination) = items.next() else {
            break;
        };
        let Object::String(name) = name else {
            continue;
        };
        entries.insert(name.as_bytes().to_vec(), destination);
    }
}

/// The outline of `pdf`, or nothing when the document carries none.
fn read_outline(pdf: &Pdf) -> Vec<PdfOutlineEntry> {
    let Some(root) = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id()) else {
        return Vec::new();
    };
    let Some(outlines) = root.get::<Dict<'_>>("Outlines") else {
        return Vec::new();
    };
    let destinations = NamedDestinations::read(&root);
    let page_ids: Vec<_> = pdf.pages().iter().map(|page| page.raw().obj_id()).collect();
    let mut budget = MAX_OUTLINE_ENTRIES;
    outline_children(&outlines, &destinations, &page_ids, &mut budget, 0)
}

/// The bookmarks that are children of `parent`, in the document's order.
fn outline_children<'a>(
    parent: &Dict<'a>,
    destinations: &NamedDestinations<'a>,
    page_ids: &[Option<ObjectIdentifier>],
    budget: &mut usize,
    depth: usize,
) -> Vec<PdfOutlineEntry> {
    let mut entries = Vec::new();
    if depth > MAX_OUTLINE_DEPTH {
        return entries;
    }
    let mut visited: Vec<_> = Vec::new();
    let mut next = parent.get::<Dict<'a>>("First");
    while let Some(item) = next {
        if *budget == 0 {
            break;
        }
        if item.obj_id().is_some_and(|id| visited.contains(&id)) {
            break;
        }
        if let Some(id) = item.obj_id() {
            visited.push(id);
        }
        *budget -= 1;
        entries.push(PdfOutlineEntry {
            title: item
                .get::<PdfString<'a>>("Title")
                .map(|title| decode_text(title.as_bytes()))
                .unwrap_or_default(),
            page_index: destination_index(&item, destinations, page_ids),
            children: outline_children(&item, destinations, page_ids, budget, depth + 1),
        });
        next = item.get::<Dict<'a>>("Next");
    }
    entries
}

/// The page `item` jumps to, whether it names the page outright or through a
/// named destination.
fn destination_index<'a>(
    item: &Dict<'a>,
    destinations: &NamedDestinations<'a>,
    page_ids: &[Option<ObjectIdentifier>],
) -> Option<usize> {
    let destination = item.get::<Object<'a>>("Dest").or_else(|| {
        item.get::<Dict<'a>>("A")
            .and_then(|action| action.get::<Object<'a>>("D"))
    })?;
    resolve_destination(destination, destinations, page_ids, 0)
}

/// The page an explicit destination array, or the name of a destination, points
/// at.
fn resolve_destination<'a>(
    destination: Object<'a>,
    destinations: &NamedDestinations<'a>,
    page_ids: &[Option<ObjectIdentifier>],
    depth: usize,
) -> Option<usize> {
    if depth > MAX_DESTINATION_DEPTH {
        return None;
    }
    match destination {
        Object::Array(array) => destination_target(&array, page_ids),
        Object::Dict(dict) => dict
            .get::<Object<'a>>("D")
            .and_then(|inner| resolve_destination(inner, destinations, page_ids, depth + 1)),
        Object::Name(name) => destinations
            .get(name.as_ref())
            .and_then(|inner| resolve_destination(inner, destinations, page_ids, depth + 1)),
        Object::String(name) => destinations
            .get(name.as_bytes())
            .and_then(|inner| resolve_destination(inner, destinations, page_ids, depth + 1)),
        Object::Null(_) | Object::Boolean(_) | Object::Number(_) | Object::Stream(_) => None,
    }
}

/// The page the first element of a destination array names.
fn destination_target(
    destination: &Array<'_>,
    page_ids: &[Option<ObjectIdentifier>],
) -> Option<usize> {
    match destination.raw_iter().next()? {
        MaybeRef::Ref(target) => page_ids.iter().position(|id| *id == Some(target.into())),
        MaybeRef::NotRef(Object::Number(number)) => usize::try_from(number.as_i64())
            .ok()
            .filter(|index| *index < page_ids.len()),
        MaybeRef::NotRef(_) => None,
    }
}

/// Decodes a PDF text string: UTF-16BE when it carries the byte-order mark,
/// UTF-8 when it happens to be ASCII, and one byte per character otherwise.
fn decode_text(bytes: &[u8]) -> String {
    if let Some(utf16) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return char::decode_utf16(
            utf16
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_be_bytes(*pair)),
        )
        .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|byte| char::from(*byte)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_text, to_straight_alpha};

    #[test]
    fn straight_alpha_undoes_a_premultiplied_pixel() {
        let pixels = to_straight_alpha(&[64, 32, 16, 128, 255, 255, 255, 255]);
        assert_eq!(*pixels, [128, 64, 32, 128, 255, 255, 255, 255]);
    }

    #[test]
    fn a_fully_transparent_pixel_has_no_colour() {
        let pixels = to_straight_alpha(&[0, 0, 0, 0]);
        assert_eq!(*pixels, [0, 0, 0, 0]);
    }

    #[test]
    fn a_utf16_title_is_decoded_from_its_byte_order_mark() {
        assert_eq!(
            decode_text(&[0xFE, 0xFF, 0x00, 0x48, 0x00, 0x69]),
            "Hi".to_owned()
        );
    }

    #[test]
    fn an_ascii_title_keeps_its_bytes() {
        assert_eq!(decode_text(b"Chapter One"), "Chapter One".to_owned());
    }
}
