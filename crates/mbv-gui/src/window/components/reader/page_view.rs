//! A PDF or CBZ page by page (design D6 of `add-opds-ebook-reader`): the pages
//! the book holds, the zoom the reader asks the book host to rasterize at, and
//! the `mbv-book://` image that paints it.
//!
//! A page book the reader cannot show paints its reason instead: a PDF whose
//! `/Encrypt` dictionary asks for a password, or a container the format named
//! could not open.

use std::sync::Arc;

use dioxus_native::prelude::*;
use mbv_config::{MAX_PAGE_ZOOM_PERCENT, MIN_PAGE_ZOOM_PERCENT, PageFitMode};
use mbv_ebook::{CbzBook, EbookError, PdfBook, PdfOutlineEntry};
use num_traits::ToPrimitive as _;

use crate::book::page_url;

use super::clamped_zoom;
use super::toc_drawer::{TocEntry, TocTarget};

/// The basis points that spell 1.0x, as `mbv-book://` pages are addressed
/// (design D6).
const SCALE_BP_ONE: u32 = 10_000;

/// The smallest zoom the rasterizer honors, in basis points: `mbv-ebook`'s own
/// 0.05x floor, so a fit this build cannot honor still renders.
const MIN_SCALE_BP: u32 = 500;

/// The largest zoom the rasterizer honors, in basis points: `mbv-ebook`'s own
/// 8.0x ceiling.
const MAX_SCALE_BP: u32 = 80_000;

/// How much one press of the zoom control moves the `[reader]` zoom (design
/// D7).
const ZOOM_STEP_PERCENT: u16 = 10;

/// The natural size of one page, in points at 1.0x (design D6).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSize {
    /// The page's width in points.
    pub width: f32,
    /// The page's height in points.
    pub height: f32,
}

/// Why a page book shows no pages (design D6): an encrypted PDF is the case the
/// design names, and a container the format named that no reader opens is the
/// other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageBlock {
    /// The PDF is password protected, so no page renders without a password
    /// the reader never asks for.
    Encrypted,
    /// The container did not open as the format the catalog named.
    Unreadable {
        /// The reason the format reader gave.
        detail: String,
    },
}

impl PageBlock {
    /// The sentence the reader paints in place of the pages.
    #[must_use]
    pub fn detail(&self) -> &str {
        match self {
            Self::Encrypted => "This PDF is password protected, so its pages cannot be shown.",
            Self::Unreadable { detail } => detail,
        }
    }
}

/// A PDF or CBZ open for reading: the pages it holds, their natural sizes, and
/// the bookmark tree a reader opens its table of contents from.
#[derive(Debug)]
pub struct PageDocument {
    /// The title the reader paints: the catalog's own name for the book.
    title: String,
    /// The container, or why its pages cannot show.
    kind: PageKind,
}

/// The format reader the page document holds.
#[derive(Debug)]
enum PageKind {
    /// A PDF: the page sizes and the outline read when it opened.
    Pdf(PdfBook),
    /// A comic archive: its pages, in the order the reader turns them.
    Cbz(CbzBook),
    /// A container whose pages cannot show, and why.
    Blocked(PageBlock),
}

impl PageDocument {
    /// `bytes` as a PDF under `title`.
    ///
    /// A password-protected document opens as [`PageBlock::Encrypted`] and a
    /// document that does not parse as [`PageBlock::Unreadable`], so the reader
    /// paints the reason in place of the page viewer.
    #[must_use]
    pub fn open_pdf(bytes: Arc<Vec<u8>>, title: &str) -> Self {
        let kind = match PdfBook::open(bytes) {
            Ok(book) => PageKind::Pdf(book),
            Err(EbookError::EncryptedPdf) => PageKind::Blocked(PageBlock::Encrypted),
            Err(error) => PageKind::Blocked(PageBlock::Unreadable {
                detail: error.to_string(),
            }),
        };
        Self::with_kind(title, kind)
    }

    /// `bytes` as a comic archive under `title`, whose pages are its images in
    /// the order the archive stores them.
    #[must_use]
    pub fn open_cbz(bytes: &[u8], title: &str) -> Self {
        let kind = match CbzBook::open(bytes) {
            Ok(book) => PageKind::Cbz(book),
            Err(error) => PageKind::Blocked(PageBlock::Unreadable {
                detail: error.to_string(),
            }),
        };
        Self::with_kind(title, kind)
    }

    /// A page book whose pages cannot show, with the reason the reader paints.
    #[must_use]
    pub fn blocked(title: &str, block: PageBlock) -> Self {
        Self::with_kind(title, PageKind::Blocked(block))
    }

    /// The document holding `kind` under `title`.
    fn with_kind(title: &str, kind: PageKind) -> Self {
        Self {
            title: title.to_owned(),
            kind,
        }
    }

    /// The title the reader paints.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The number of pages the document holds, `0` when its pages cannot show.
    #[must_use]
    pub fn page_count(&self) -> usize {
        match &self.kind {
            PageKind::Pdf(book) => book.page_count(),
            PageKind::Cbz(book) => book.page_count(),
            PageKind::Blocked(_) => 0,
        }
    }

    /// The natural size of the page at `page_idx`, `None` for a page the
    /// document does not hold and for a comic page, whose image the reader
    /// never decodes: a comic paints at the size its own bytes carry (design
    /// D6).
    #[must_use]
    pub fn page_size(&self, page_idx: usize) -> Option<PageSize> {
        let PageKind::Pdf(book) = &self.kind else {
            return None;
        };
        let page = book.pages.get(page_idx)?;
        Some(PageSize {
            width: page.width_points,
            height: page.height_points,
        })
    }

    /// Why the pages cannot show, `None` while they can.
    #[must_use]
    pub fn block(&self) -> Option<&PageBlock> {
        match &self.kind {
            PageKind::Blocked(block) => Some(block),
            PageKind::Pdf(_) | PageKind::Cbz(_) => None,
        }
    }

    /// The table of contents the document carries: a PDF's bookmarks, indented
    /// by depth. A comic has no contents to list, so it answers none.
    #[must_use]
    pub fn toc(&self) -> Vec<TocEntry> {
        let PageKind::Pdf(book) = &self.kind else {
            return Vec::new();
        };
        let mut entries = Vec::new();
        push_outline(book.outline(), 0, &mut entries);
        entries
    }
}

impl PartialEq for PageDocument {
    /// Two page documents are one only when they are the same open container:
    /// the reader that keeps the book it holds re-paints its page instead of
    /// reading the archive again.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

/// Appends the outline `entries` to `out`, `depth` levels deep, and their
/// children one level deeper.
fn push_outline(entries: &[PdfOutlineEntry], depth: u8, out: &mut Vec<TocEntry>) {
    for entry in entries {
        out.push(TocEntry {
            title: entry.title.clone(),
            depth,
            target: entry.page_index.map_or(TocTarget::None, TocTarget::Page),
        });
        push_outline(&entry.children, depth.saturating_add(1), out);
    }
}

/// The zoom the reader paints the page at, in basis points (design D6): the fit
/// the toolbar names, measured against the viewport the reader reports, or the
/// `[reader]` zoom a custom fit holds.
///
/// A page whose natural size the reader does not know — a comic page — fits
/// nothing, so it paints at the custom zoom and its own box fits the image.
/// The book host quantizes the answered zoom into its 5% steps.
#[must_use]
pub fn scale_bp(
    fit: PageFitMode,
    zoom_percent: u16,
    page: Option<PageSize>,
    viewport: (f32, f32),
) -> u32 {
    let zoom = f64::from(clamped_zoom(zoom_percent)) / 100.0;
    let fitted = match (fit, page) {
        (PageFitMode::FitWidth, Some(page)) => fit_scale(viewport.0, page.width),
        (PageFitMode::FitHeight, Some(page)) => fit_scale(viewport.1, page.height),
        (PageFitMode::FitWidth | PageFitMode::FitHeight | PageFitMode::Custom, _) => None,
    };
    let scale = fitted.unwrap_or(zoom);
    (scale * f64::from(SCALE_BP_ONE))
        .round()
        .to_u32()
        .unwrap_or(SCALE_BP_ONE)
        .clamp(MIN_SCALE_BP, MAX_SCALE_BP)
}

/// The zoom that fills `viewport` with a page `natural` wide or tall, `None`
/// while either length is unknown.
fn fit_scale(viewport: f32, natural: f32) -> Option<f64> {
    let viewport = f64::from(viewport);
    let natural = f64::from(natural);
    (viewport > 0.0 && natural > 0.0).then(|| viewport / natural)
}

/// The zoom `step` presses of the zoom control give, held inside the range
/// `[reader]` accepts (design D7).
#[must_use]
pub fn stepped_zoom(percent: u16, step: i8) -> u16 {
    let step = i32::from(step) * i32::from(ZOOM_STEP_PERCENT);
    let zoom = i32::from(clamped_zoom(percent)).saturating_add(step);
    u16::try_from(zoom.clamp(
        i32::from(MIN_PAGE_ZOOM_PERCENT),
        i32::from(MAX_PAGE_ZOOM_PERCENT),
    ))
    .unwrap_or(MIN_PAGE_ZOOM_PERCENT)
}

/// The page the reader shows (design D6): the image the book host answers on
/// the open session's own URL, at the zoom the reader computed. `on_mounted`
/// hands the reading pane to the reader, which the scroll keys move (design D9).
pub(super) fn page(
    session_id: u64,
    page_idx: usize,
    scale_bp: u32,
    on_resize: impl FnMut(Event<ResizeData>) + 'static,
    on_mounted: impl FnMut(Event<MountedData>) + 'static,
) -> Element {
    rsx! {
        div {
            class: "reader-pages",
            "data-reader-pages": "",
            onmounted: on_mounted,
            onresize: on_resize,
            img {
                class: "reader-page",
                "data-reader-page": "{page_idx}",
                "data-reader-scale-bp": "{scale_bp}",
                src: page_url(session_id, page_idx, scale_bp),
                alt: "{page_idx + 1}",
            }
        }
    }
}
