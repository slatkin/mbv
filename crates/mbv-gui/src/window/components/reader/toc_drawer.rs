//! The table of contents drawer (design D7 of `add-opds-ebook-reader`): the
//! entries a book lists, indented by depth, in an anchored side pane inside the
//! reader so the drawer never overlaps the Queue column.
//!
//! An entry a reader can follow is a button that calls the reader's jump; one
//! whose target the document does not resolve paints as text, because a
//! control that goes nowhere is a lie about the book.

use dioxus_native::prelude::*;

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

/// How far one nesting level indents an entry, in CSS pixels.
const INDENT_PX: u32 = 12;

/// The drawer: every entry indented by its depth, and the row of entries a
/// reader can press.
pub(super) fn drawer(entries: &[TocEntry], on_jump: EventHandler<TocTarget>) -> Element {
    rsx! {
        aside {
            class: "reader-toc",
            "data-reader-toc": "",
            for entry in entries {
                {entry_row(entry, on_jump)}
            }
        }
    }
}

/// One entry: a button that calls the reader's jump, or the text of a target
/// this build cannot follow.
fn entry_row(entry: &TocEntry, on_jump: EventHandler<TocTarget>) -> Element {
    let depth = entry.depth;
    let title = entry.title.clone();
    let indent = INDENT_PX * u32::from(depth);
    match &entry.target {
        TocTarget::None => rsx! {
            p {
                class: "reader-toc-entry",
                "data-reader-toc-entry": "",
                "data-reader-toc-depth": "{depth}",
                style: "padding-left: {indent}px;",
                "{title}"
            }
        },
        target => {
            let jump = target.clone();
            rsx! {
                button {
                    class: "reader-toc-entry",
                    "data-reader-toc-entry": "",
                    "data-reader-toc-depth": "{depth}",
                    style: "padding-left: {indent}px;",
                    onclick: move |_| on_jump.call(jump.clone()),
                    "{title}"
                }
            }
        }
    }
}
