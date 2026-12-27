//! First-content-chapter detection for unread EPUBs: skips leading cover and
//! front-matter pages so opening a new book lands on readable content while
//! keeping every spine item reachable through `Prev` and the table of contents
//! and preserving exact OPF spine indices for `KOSync`.

use crate::epub::ast::{EpubHref, EpubTocEntry};
use crate::epub::{EpubBook, EpubSpineItem};

/// OPF `<guide>` reference types that mark front-matter pages rather than
/// primary reading content.
const GUIDE_FRONT_MATTER_TYPES: &[&str] = &[
    "cover",
    "title-page",
    "toc",
    "copyright-page",
    "dedication",
    "colophon",
    "loi",
    "lot",
];

/// File-name stems and manifest ids (lowercased, trailing digits stripped) that
/// identify publisher front-matter spine documents.
const FRONT_MATTER_STEMS: &[&str] = &[
    "cover",
    "titlepage",
    "title-page",
    "title_page",
    "title",
    "halftitle",
    "half-title",
    "half_title",
    "copyright",
    "copy",
    "colophon",
    "dedication",
    "ded",
    "toc",
    "contents",
    "nav",
    "adcard",
    "alsoby",
    "also-by",
    "also_by",
    "praise",
    "endorsements",
    "frontmatter",
    "front-matter",
    "front_matter",
    "frontispiece",
    "imprint",
    "blurb",
];

/// Lowercased TOC titles that name front matter rather than the start of the
/// book's content.
const FRONT_MATTER_TITLES: &[&str] = &[
    "cover",
    "cover page",
    "front cover",
    "title",
    "title page",
    "half title",
    "half-title",
    "copyright",
    "copyright page",
    "colophon",
    "dedication",
    "contents",
    "table of contents",
    "also by",
    "praise",
    "about the publisher",
    "front matter",
    "imprint",
];

/// Lowercased TOC title prefixes that name publisher "also by" ad cards.
const FRONT_MATTER_TITLE_PREFIXES: &[&str] = &["also by ", "books by ", "other books by "];

impl EpubBook {
    /// The spine index where an unread EPUB starts reading: the first content
    /// chapter, skipping leading cover and front-matter pages.
    ///
    /// Rules apply in order:
    /// 1. EPUB 3 `landmarks` `bodymatter`, when declared and on the spine.
    /// 2. EPUB 2 OPF `<guide>` `type="text"`, when declared and on the spine.
    /// 3. The first table-of-contents entry whose title and target spine item
    ///    are not front matter.
    /// 4. The first linear spine item not identified as front matter by
    ///    `<guide>`, manifest id, or file name.
    /// 5. Otherwise `0`.
    #[must_use]
    pub fn content_start(&self, zip_bytes: &[u8], toc: &[EpubTocEntry]) -> usize {
        if self.spine.is_empty() {
            return 0;
        }
        if let Some(idx) = self.bodymatter_spine_idx(zip_bytes) {
            return idx;
        }
        if let Some(idx) = self.guide_text_spine_idx() {
            return idx;
        }
        if let Some(idx) = self.first_content_toc_idx(toc) {
            return idx;
        }
        self.spine
            .iter()
            .enumerate()
            .find(|(_, item)| item.linear && !self.is_front_matter_spine(item))
            .map_or(0, |(idx, _)| idx)
    }

    /// The spine index named by an EPUB 2 OPF `<guide><reference type="text">`.
    fn guide_text_spine_idx(&self) -> Option<usize> {
        let reference = self
            .guide
            .iter()
            .find(|reference| reference.kind.eq_ignore_ascii_case("text"))?;
        self.spine
            .iter()
            .position(|item| item.href == reference.href)
    }

    /// The spine index of the first TOC entry that does not name front matter.
    fn first_content_toc_idx(&self, toc: &[EpubTocEntry]) -> Option<usize> {
        for entry in toc {
            if let EpubHref::Internal { spine_idx, .. } = entry.href
                && let Some(item) = self.spine.get(spine_idx)
                && !self.is_front_matter_title(&entry.title)
                && !self.is_front_matter_spine(item)
            {
                return Some(spine_idx);
            }
            if let Some(child_idx) = self.first_content_toc_idx(&entry.children) {
                return Some(child_idx);
            }
        }
        None
    }

    /// Whether `item` is identified as front matter by OPF `<guide>`, its
    /// manifest id, or its file stem.
    fn is_front_matter_spine(&self, item: &EpubSpineItem) -> bool {
        let guide_front = self.guide.iter().any(|reference| {
            reference.href == item.href
                && GUIDE_FRONT_MATTER_TYPES
                    .iter()
                    .any(|kind| reference.kind.eq_ignore_ascii_case(kind))
        });
        guide_front
            || is_front_matter_stem(&item.idref)
            || file_stem(&item.href).is_some_and(is_front_matter_stem)
    }

    /// Whether `title` names front matter, including publisher `"By <author>"`
    /// ad-card entries that match one of this book's declared authors.
    fn is_front_matter_title(&self, title: &str) -> bool {
        let normalized = title.trim().to_lowercase();
        if FRONT_MATTER_TITLES.contains(&normalized.as_str())
            || FRONT_MATTER_TITLE_PREFIXES
                .iter()
                .any(|prefix| normalized.starts_with(prefix))
        {
            return true;
        }
        normalized.strip_prefix("by ").is_some_and(|rest| {
            let rest = rest.trim();
            self.metadata
                .authors
                .iter()
                .any(|author| author.trim().eq_ignore_ascii_case(rest))
        })
    }
}

/// The filename without directory or extension.
fn file_stem(path: &str) -> Option<&str> {
    let name = path.rsplit('/').next()?;
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    (!stem.is_empty()).then_some(stem)
}

/// Whether `raw` (an idref or filename stem) matches a known front-matter stem
/// after lowercasing and trimming trailing digits and separators.
fn is_front_matter_stem(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    let base = lower.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-' || c == '_');
    FRONT_MATTER_STEMS.contains(&base)
}
