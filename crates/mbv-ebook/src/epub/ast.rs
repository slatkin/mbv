//! The sanitized document tree a chapter becomes, and the table-of-contents
//! entries a navigation document declares.
//!
//! The tree names a fixed set of blocks and inlines, so no markup the design
//! does not name ever reaches the renderer: a sanitizer pass at render time has
//! nothing left to remove.

/// How a paragraph aligns its text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TextAlign {
    /// The left edge, the default of every document that declares none.
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// The emphasis an [`EpubNode::Inline`] node carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineKind {
    /// `<em>`, `<i>`, and their synonyms.
    Emphasis,
    /// `<strong>`, `<b>`.
    Strong,
    /// `<sup>`.
    Superscript,
    /// `<sub>`.
    Subscript,
    /// `<u>`, `<ins>`.
    Underline,
    /// `<s>`, `<strike>`, `<del>`.
    Strikethrough,
    /// `<span>` and every inline the tree does not model more closely.
    Span,
}

/// Where a link points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EpubHref {
    /// A document of the reading order, with the fragment inside it when the
    /// link names one.
    Internal {
        /// The index of the target in the spine.
        spine_idx: usize,
        /// The `id` the link jumps to, when it names one.
        fragment: Option<String>,
    },
    /// A target this reader does not navigate: an absolute URL, or a relative
    /// one that names no spine document. It keeps the href as the document
    /// wrote it.
    ///
    /// An empty href names no target at all: a contents heading that only groups
    /// the entries nested under it.
    External(String),
}

/// One row of an [`EpubNode::Table`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EpubTableRow {
    /// The nodes of each cell, in column order.
    pub cells: Vec<Vec<EpubNode>>,
}

/// A node of the sanitized document tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EpubNode {
    /// Running text.
    Text(String),
    /// A heading, `level` running from 1 to 6.
    Heading {
        level: u8,
        id: Option<String>,
        align: TextAlign,
        children: Vec<EpubNode>,
    },
    /// A paragraph.
    Paragraph {
        id: Option<String>,
        align: TextAlign,
        children: Vec<EpubNode>,
    },
    /// A generic block container.
    Block {
        id: Option<String>,
        children: Vec<EpubNode>,
    },
    /// A quotation.
    BlockQuote {
        id: Option<String>,
        children: Vec<EpubNode>,
    },
    /// Preformatted text, its whitespace as the document wrote it.
    Pre { id: Option<String>, text: String },
    /// Inline code.
    Code { text: String },
    /// An ordered or unordered list, one node list per item.
    List {
        ordered: bool,
        id: Option<String>,
        items: Vec<Vec<EpubNode>>,
    },
    /// Inline emphasis.
    Inline {
        kind: InlineKind,
        id: Option<String>,
        children: Vec<EpubNode>,
    },
    /// A link.
    Link {
        href: EpubHref,
        id: Option<String>,
        children: Vec<EpubNode>,
    },
    /// An image, by its path inside the archive.
    Image {
        src_zip_path: String,
        alt: String,
        id: Option<String>,
    },
    /// A table.
    Table {
        id: Option<String>,
        rows: Vec<EpubTableRow>,
    },
    /// A `<br/>`.
    LineBreak,
    /// An `<hr/>`.
    HorizontalRule,
}

impl EpubNode {
    /// The `id` this node paints, when it paints one.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        match self {
            EpubNode::Heading { id, .. }
            | EpubNode::Paragraph { id, .. }
            | EpubNode::Block { id, .. }
            | EpubNode::BlockQuote { id, .. }
            | EpubNode::Pre { id, .. }
            | EpubNode::List { id, .. }
            | EpubNode::Inline { id, .. }
            | EpubNode::Link { id, .. }
            | EpubNode::Image { id, .. }
            | EpubNode::Table { id, .. } => id.as_deref(),
            EpubNode::Text(_)
            | EpubNode::Code { .. }
            | EpubNode::LineBreak
            | EpubNode::HorizontalRule => None,
        }
    }

    /// The nodes nested directly inside this one, in document order: a
    /// container's children, each list item's nodes, and each table cell's.
    pub fn children(&self) -> impl Iterator<Item = &EpubNode> {
        let (children, items, rows): (&[EpubNode], &[Vec<EpubNode>], &[EpubTableRow]) = match self {
            EpubNode::Heading { children, .. }
            | EpubNode::Paragraph { children, .. }
            | EpubNode::Block { children, .. }
            | EpubNode::BlockQuote { children, .. }
            | EpubNode::Inline { children, .. }
            | EpubNode::Link { children, .. } => (children, &[], &[]),
            EpubNode::List { items, .. } => (&[], items, &[]),
            EpubNode::Table { rows, .. } => (&[], &[], rows),
            EpubNode::Text(_)
            | EpubNode::Pre { .. }
            | EpubNode::Code { .. }
            | EpubNode::Image { .. }
            | EpubNode::LineBreak
            | EpubNode::HorizontalRule => (&[], &[], &[]),
        };
        children
            .iter()
            .chain(items.iter().flatten())
            .chain(rows.iter().flat_map(|row| row.cells.iter().flatten()))
    }
}

/// One table-of-contents entry, with the entries nested under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpubTocEntry {
    /// The text a reader shows for this entry.
    pub title: String,
    /// The document and fragment the entry points at.
    pub href: EpubHref,
    /// The entries nested under this one.
    pub children: Vec<EpubTocEntry>,
}
