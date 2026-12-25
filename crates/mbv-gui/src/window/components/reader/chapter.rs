//! The chapter the reader shows, parsed once per book and spine index (design
//! D5 of `add-opds-ebook-reader`).
//!
//! The window re-renders the reader for facts the chapter does not depend on —
//! a frame's sections changing above it, the settings it paints with — so the
//! parse is kept against the book and the index it read: a render that names
//! the chapter it already holds paints that tree again instead of reading the
//! archive.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use mbv_ebook::EpubNode;

use super::document::EpubDocument;

/// One chapter's parse: the nodes to paint, or why the archive could not give
/// them. The reason is the error's own `Display`, so the reader paints it
/// without holding the archive's error type.
pub(super) type Chapter = Result<Vec<EpubNode>, String>;

/// The key and result of the last parse: the book and the spine index it was
/// read at, and the chapter it answered.
type Held = Option<(Arc<EpubDocument>, usize, Rc<Chapter>)>;

/// The last chapter parsed, keyed by the book it was read from and the spine
/// index it was read at.
#[derive(Clone, Default)]
pub(super) struct ChapterCache {
    /// The key and result of the last parse.
    held: Rc<RefCell<Held>>,
}

impl ChapterCache {
    /// The chapter at `spine_idx` of `book`: the one already parsed when the
    /// cache holds that key, and a fresh parse otherwise.
    pub(super) fn chapter(&self, book: &Arc<EpubDocument>, spine_idx: usize) -> Rc<Chapter> {
        let cached = {
            let held = self.held.borrow();
            held.as_ref()
                .and_then(|(cached_book, cached_idx, chapter)| {
                    (Arc::ptr_eq(cached_book, book) && *cached_idx == spine_idx)
                        .then(|| Rc::clone(chapter))
                })
        };
        if let Some(chapter) = cached {
            return chapter;
        }
        let chapter = Rc::new(book.chapter(spine_idx).map_err(|error| error.to_string()));
        *self.held.borrow_mut() = Some((Arc::clone(book), spine_idx, Rc::clone(&chapter)));
        chapter
    }
}
