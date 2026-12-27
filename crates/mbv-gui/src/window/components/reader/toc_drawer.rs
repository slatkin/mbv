//! The table of contents sidebar (design D7 of `add-opds-ebook-reader`):
//! mirrors the Library Hero Workspace in width and styling — the same
//! `hero_width` column over `--canvas-dim` with a left border rule, a pinned
//! header showing the book's cover image and Hero-styled title, and a scrolling
//! body with a `CONTENTS` section rule over Workspace-styled chapter cards.
//!
//! An entry a reader can follow is a button that calls the reader's jump; one
//! whose target the document does not resolve paints as muted heading text,
//! because a control that goes nowhere is a lie about the book.

use dioxus_native::prelude::*;
use mbv_client_core::OpdsReadingPosition;
use mbv_ebook::EpubTocEntry;

use crate::window::theme::HEADING_STYLE;

/// Where a table of contents entry points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TocTarget {
    /// A chapter of an EPUB: the document in the reading order, and the `id`
    /// inside it when the entry names one.
    Chapter {
        /// The index of the target document in the spine.
        spine_idx: usize,
        /// The `id` inside the document the entry jumps to.
        fragment: Option<String>,
    },
    /// A page of a PDF.
    Page(usize),
    /// A target this build cannot follow — an external one, or a bookmark the
    /// document points somewhere it never resolves.
    None,
}

/// One entry of a book's contents, flattened from the tree the format reader
/// answered, and how deeply it nests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    /// The text the reader shows for the entry.
    pub title: String,
    /// How many levels the entry nests under the first one.
    pub depth: u8,
    /// Where pressing the entry goes.
    pub target: TocTarget,
}

/// The flattened contents of an EPUB's declared tree, indented by depth.
#[must_use]
pub(super) fn epub_toc(entries: &[EpubTocEntry]) -> Vec<TocEntry> {
    let mut flat = Vec::new();
    push_toc(entries, 0, &mut flat);
    flat
}

/// Appends `entries` to `flat`, `depth` levels deep, and their children one
/// level deeper.
fn push_toc(entries: &[EpubTocEntry], depth: u8, flat: &mut Vec<TocEntry>) {
    for entry in entries {
        flat.push(TocEntry {
            title: entry.title.clone(),
            depth,
            target: toc_target(&entry.href),
        });
        push_toc(&entry.children, depth.saturating_add(1), flat);
    }
}

/// The target an EPUB contents entry names: a chapter, and never a link out of
/// the window (design D9).
fn toc_target(href: &mbv_ebook::EpubHref) -> TocTarget {
    match href {
        mbv_ebook::EpubHref::Internal {
            spine_idx,
            fragment,
        } => TocTarget::Chapter {
            spine_idx: *spine_idx,
            fragment: fragment.clone(),
        },
        mbv_ebook::EpubHref::External(_) => TocTarget::None,
    }
}

/// The Hero-like metadata header painted above the contents list.
pub(super) struct TocHeader<'a> {
    /// The book's title.
    pub(super) title: &'a str,
    /// The book's author credit, when known.
    pub(super) authors: &'a [String],
    /// The `mbv-book://` URL of the book's cover image, when available.
    pub(super) cover_url: Option<String>,
    /// The width of the Library Hero pane this sidebar mirrors, in CSS pixels.
    pub(super) width: f32,
    /// The reader's current position, used to highlight the active entry.
    pub(super) reading: OpdsReadingPosition,
}

/// How far one nesting level indents an entry, in CSS pixels.
const INDENT_PX: u32 = 12;

/// Base left padding of a Workspace TOC row, in CSS pixels.
const ROW_BASE_PAD_PX: u32 = 10;

/// Hero title font size, matching `hero/frame.rs::HERO_TITLE_PX`.
const HERO_TITLE_PX: f32 = 18.0;

/// Hero artwork max height, matching `hero/art.rs::ART_MAX_HEIGHT_PX`.
const ART_MAX_HEIGHT_PX: f32 = 320.0;

/// Portrait book cover max width (2:3 at 320 px), matching
/// `hero/art.rs::PORTRAIT_MAX_WIDTH_PX`.
const PORTRAIT_MAX_WIDTH_PX: f32 = 214.0;

/// Section heading style, matching `hero/section.rs::TITLE_STYLE`.
const SECTION_TITLE_STYLE: &str = "font-size: 12px; letter-spacing: 0.08em; text-transform: uppercase; color: var(--canvas-muted);";

/// The Contents sidebar: mirrors the Library Hero Workspace with a pinned
/// cover + title header and a scrolling Workspace-styled contents list.
pub(super) fn drawer(
    header: &TocHeader<'_>,
    entries: &[TocEntry],
    on_jump: EventHandler<TocTarget>,
) -> Element {
    let active = active_entry_index(entries, header.reading);
    let title = header.title.to_owned();
    let author_line = (!header.authors.is_empty()).then(|| header.authors.join(", "));
    let width = header.width;
    let cover = header.cover_url.clone();

    rsx! {
        aside {
            class: "reader-toc",
            style: "width: {width}px;",
            "data-reader-toc": "",
            // Pinned Hero header: cover art + book title (and author), matching
            // `hero/frame.rs`'s non-scrolling top band.
            div {
                class: "flex flex-none flex-col",
                style: "padding: 16px 16px 18px; gap: 14px;",
                "data-reader-toc-header": "",
                if let Some(src) = cover {
                    div {
                        style: "flex: none; align-self: center; max-width: {PORTRAIT_MAX_WIDTH_PX}px; max-height: {ART_MAX_HEIGHT_PX}px; border-radius: 10px; overflow: hidden; pointer-events: none;",
                        img {
                            "data-reader-toc-cover": "",
                            src: "{src}",
                            alt: "{title}",
                            style: "display: block; max-width: 100%; max-height: {ART_MAX_HEIGHT_PX}px; width: auto; height: auto;",
                        }
                    }
                }
                if !title.is_empty() {
                    h1 {
                        style: "margin: 0; {HEADING_STYLE} color: var(--canvas-heading); font-size: {HERO_TITLE_PX}px; letter-spacing: 0.04em; line-height: 24px;",
                        "{title}"
                    }
                }
                if let Some(authors) = author_line {
                    p {
                        style: "margin: 0; font-size: 13px; line-height: 18px; color: var(--canvas-muted);",
                        "{authors}"
                    }
                }
            }
            // Scrolling Workspace body: `CONTENTS` rule + rounded zebra-striped
            // chapter cards matching `hero/section.rs` and `workspace/row.rs`.
            div {
                class: "flex min-h-0 flex-1 flex-col",
                style: "padding: 0 16px 18px; overflow-y: auto;",
                div {
                    class: "flex flex-none flex-col",
                    style: "gap: 14px;",
                    div {
                        class: "flex items-center",
                        style: "gap: 12px;",
                        span {
                            class: "font-mono",
                            style: "{SECTION_TITLE_STYLE}",
                            "Contents"
                        }
                        div {
                            style: "flex: 1; height: 1px; background: var(--canvas-border);",
                        }
                    }
                    div {
                        class: "flex flex-col",
                        style: "gap: 2px;",
                        for (index, entry) in entries.iter().enumerate() {
                            {entry_row(entry, index, active == Some(index), on_jump)}
                        }
                    }
                }
            }
        }
    }
}

/// The first TOC entry whose target matches the reader's current chapter or
/// page, used to highlight the active Workspace row.
fn active_entry_index(entries: &[TocEntry], reading: OpdsReadingPosition) -> Option<usize> {
    entries
        .iter()
        .position(|entry| match (&entry.target, reading) {
            (
                TocTarget::Chapter { spine_idx, .. },
                OpdsReadingPosition::Chapter { spine_idx: at, .. },
            ) => *spine_idx == at,
            (TocTarget::Page(page), OpdsReadingPosition::Page { page_idx }) => *page == page_idx,
            _ => false,
        })
}

/// One Workspace-styled TOC row: a button that calls the reader's jump, or
/// muted heading text for a grouping entry that points nowhere.
fn entry_row(
    entry: &TocEntry,
    index: usize,
    active: bool,
    on_jump: EventHandler<TocTarget>,
) -> Element {
    let depth = entry.depth;
    let title = entry.title.clone();
    let pad_left = ROW_BASE_PAD_PX + INDENT_PX * u32::from(depth);
    let striped = !active && index % 2 == 1;
    let mut attrs = vec![
        Attribute::new("data-reader-toc-entry", "", None, false),
        Attribute::new("data-reader-toc-depth", depth.to_string(), None, false),
    ];
    if active {
        attrs.push(Attribute::new("data-reader-toc-active", "", None, false));
    } else if striped {
        attrs.push(Attribute::new("data-reader-toc-striped", "", None, false));
    }
    match &entry.target {
        TocTarget::None => rsx! {
            p {
                class: "reader-toc-entry reader-toc-heading",
                style: "padding-left: {pad_left}px;",
                ..attrs,
                "{title}"
            }
        },
        target => {
            let jump = target.clone();
            rsx! {
                button {
                    "type": "button",
                    class: "reader-toc-entry",
                    style: "padding-left: {pad_left}px;",
                    onclick: move |_| on_jump.call(jump.clone()),
                    ..attrs,
                    "{title}"
                }
            }
        }
    }
}
