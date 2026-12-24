//! XHTML to [`EpubNode`] conversion: the only place chapter markup is read.
//!
//! The walk keeps one frame per open element. An element that the tree models
//! becomes a node when it closes; an element it does not model passes its
//! children straight through, and anything on the drop list takes its contents
//! with it.

use html_escape::decode_html_entities;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::reader::Reader;

use crate::EbookError;
use crate::epub::ast::{EpubHref, EpubNode, EpubTableRow, InlineKind, TextAlign};
use crate::epub::{attribute, percent_decode, resolve_href, resolve_relative_path, truncated};

/// The elements whose contents never reach the tree.
///
/// The first eight are what sanitization forbids: a script, a stylesheet, an
/// embedded document, a form control, or an SVG can each reach the network or
/// the reader's own events. `head` and `title` hold no reading text.
const DROPPED: [&str; 10] = [
    "script", "style", "iframe", "object", "embed", "form", "input", "svg", "head", "title",
];

/// Converts one spine document into the sanitized tree a reader renders.
///
/// `chapter_zip_dir` is the directory `chapter_zip_path` lives in inside the
/// archive, and relative image and link paths resolve against it.
/// `chapter_spine_idx` is the document's own index in [`EpubBook::spine`], so a
/// bare `#fragment` link names the document it appears in, and `spine_hrefs`
/// holds the resolved href of every spine item in reading order, so a link to
/// another document resolves to that document's index.
///
/// [`EpubBook::spine`]: super::EpubBook::spine
///
/// # Errors
///
/// Returns [`EbookError::Xml`] when `xhtml` is not well-formed XML.
pub fn parse_chapter_xhtml(
    xhtml: &str,
    chapter_zip_dir: &str,
    chapter_spine_idx: usize,
    spine_hrefs: &[String],
) -> Result<Vec<EpubNode>, EbookError> {
    let mut parser = XhtmlParser {
        frames: vec![Frame::new(Kind::Root)],
        context: Context {
            chapter_zip_dir,
            chapter_spine_idx,
            spine_hrefs,
        },
        dropping: 0,
    };
    parser.read(xhtml)?;
    if let Some(error) = parser.truncation() {
        return Err(error);
    }
    Ok(parser.frames.remove(0).finish())
}

/// What the walk needs to resolve the paths and links a document carries.
struct Context<'a> {
    /// The directory of the document inside the archive.
    chapter_zip_dir: &'a str,
    /// The document's index in the spine.
    chapter_spine_idx: usize,
    /// The resolved href of every spine item, in reading order.
    spine_hrefs: &'a [String],
}

/// The parse state of one XHTML document.
struct XhtmlParser<'a> {
    /// The open elements, innermost last; the first frame is the root.
    frames: Vec<Frame>,
    context: Context<'a>,
    /// How many elements of the drop list are open, their contents skipped.
    dropping: usize,
}

impl XhtmlParser<'_> {
    /// The error a document cut short deserves, or `None` when the walk closed
    /// everything it opened.
    ///
    /// quick-xml reports `Eof` where a truncated document stops, so a file cut
    /// at an element boundary used to parse to an empty chapter: every node
    /// read before the cut was still on the stack, and the stack was dropped.
    fn truncation(&self) -> Option<EbookError> {
        let open = self.frames.len().saturating_sub(1) + self.dropping;
        (open > 0).then(|| truncated("the chapter document", open))
    }

    fn read(&mut self, xhtml: &str) -> Result<(), EbookError> {
        let mut reader = Reader::from_str(xhtml);
        reader.config_mut().expand_empty_elements = true;
        loop {
            let event = reader
                .read_event()
                .map_err(|error| EbookError::xml(error.to_string()))?;
            match event {
                Event::Start(element) => self.start(&element)?,
                Event::End(_) => self.end(),
                Event::Text(text) => self.text(text.as_ref()),
                Event::CData(data) => self.text(data.as_ref()),
                Event::GeneralRef(reference) => self.reference(&reference),
                Event::Eof => return Ok(()),
                _ => {}
            }
        }
    }

    fn start(&mut self, element: &BytesStart<'_>) -> Result<(), EbookError> {
        if self.dropping > 0 {
            self.dropping += 1;
            return Ok(());
        }
        let name = element.local_name().into_inner();
        if is_dropped(name) {
            self.dropping = 1;
            return Ok(());
        }
        if self.open_verbatim_element() {
            return Ok(());
        }
        let frame = self.frame(kind_of(name), element)?;
        self.frames.push(frame);
        Ok(())
    }

    fn end(&mut self) {
        if self.dropping > 0 {
            self.dropping -= 1;
            return;
        }
        if self.close_verbatim_element() {
            return;
        }
        self.close();
    }

    fn text(&mut self, content: &str) {
        if self.dropping == 0 {
            self.collect_text(content);
        }
    }

    fn reference(&mut self, reference: &BytesRef<'_>) {
        if self.dropping == 0 {
            self.collect_text(&resolve_reference(reference));
        }
    }

    /// The frame a newly opened element starts, carrying the attributes the
    /// node it becomes needs.
    fn frame(&self, kind: Kind, element: &BytesStart<'_>) -> Result<Frame, EbookError> {
        let mut frame = Frame::new(kind);
        frame.id = attribute(element, "id")?.filter(|id| !id.trim().is_empty());
        match kind {
            Kind::Paragraph => frame.payload = Payload::Align(align_of(element)?),
            Kind::Link => {
                let href = attribute(element, "href")?.unwrap_or_default();
                frame.payload = Payload::Href(resolve_href(
                    &href,
                    self.context.chapter_zip_dir,
                    Some(self.context.chapter_spine_idx),
                    self.context.spine_hrefs,
                ));
            }
            Kind::Image => {
                let src = attribute(element, "src")?.unwrap_or_default();
                let src = src.trim();
                if src.is_empty() {
                    // A source that names nothing is no image: resolving it
                    // would name the chapter directory itself, and a reader
                    // would try to draw that as one.
                    frame.kind = Kind::Transparent;
                    return Ok(frame);
                }
                frame.payload = Payload::Image {
                    src_zip_path: resolve_relative_path(
                        self.context.chapter_zip_dir,
                        &percent_decode(src),
                    ),
                    alt: attribute(element, "alt")?.unwrap_or_default(),
                };
            }
            _ => {}
        }
        Ok(frame)
    }

    /// Counts an element opening inside a `pre` or a `code`, whose markup the
    /// tree flattens away, and reports whether it was one.
    fn open_verbatim_element(&mut self) -> bool {
        let Some(frame) = self.frames.last_mut().filter(|frame| frame.is_verbatim()) else {
            return false;
        };
        frame.skip += 1;
        true
    }

    /// Counts an element closing inside a `pre` or a `code`, and reports
    /// whether it was one.
    fn close_verbatim_element(&mut self) -> bool {
        let Some(frame) = self.frames.last_mut().filter(|frame| frame.is_verbatim()) else {
            return false;
        };
        if frame.skip == 0 {
            return false;
        }
        frame.skip -= 1;
        true
    }

    /// Adds text to the `pre` or `code` being read, or to the nodes of the
    /// element around it.
    fn collect_text(&mut self, content: &str) {
        let Some(frame) = self.frames.last_mut() else {
            return;
        };
        if frame.is_verbatim() {
            frame.text.push_str(content);
            return;
        }
        frame.children.push(EpubNode::Text(content.to_owned()));
    }

    /// Closes the innermost element and hands its nodes to the element around
    /// it.
    fn close(&mut self) {
        if self.frames.len() < 2 {
            return;
        }
        let Some(frame) = self.frames.pop() else {
            return;
        };
        let caption = matches!(frame.kind, Kind::Caption);
        let nodes = frame.finish();
        let Some(parent) = self.frames.last_mut() else {
            return;
        };
        if caption && matches!(parent.kind, Kind::Table) {
            parent.caption = Some(nodes);
        } else {
            parent.children.extend(nodes);
        }
    }
}

/// What an open element becomes when it closes.
#[derive(Clone, Copy)]
enum Kind {
    /// The document root: its nodes are the result.
    Root,
    /// An element the tree does not model: its children take its place.
    Transparent,
    Heading(u8),
    Paragraph,
    Block,
    BlockQuote,
    Pre,
    Code,
    List {
        ordered: bool,
    },
    Inline(InlineKind),
    Link,
    Image,
    Table,
    /// A `<caption>`, which stands before the table it captions: the walk hands
    /// its nodes to the table around it, and it becomes a block of its own
    /// anywhere else.
    Caption,
    LineBreak,
    HorizontalRule,
}

impl Kind {
    /// Whether the element lays its content out as a block of its own, where the
    /// space its own indentation leaves at the edges renders nothing.
    ///
    /// An inline run's edge space is what keeps its words apart from the ones
    /// around it, and an element the tree passes through keeps the space its
    /// document wrote between its children.
    fn trims_edges(self) -> bool {
        matches!(
            self,
            Self::Heading(_)
                | Self::Paragraph
                | Self::Block
                | Self::BlockQuote
                | Self::Caption
                | Self::List { .. }
                | Self::Table
        )
    }
}

/// One open element of the walk.
struct Frame {
    kind: Kind,
    /// The `id` attribute, carried onto the node the element becomes.
    id: Option<String>,
    /// What the element holds besides its children.
    payload: Payload,
    /// The caption of a `table`, which stands before the table it captions.
    caption: Option<Vec<EpubNode>>,
    /// The text of a `pre` or a `code`, whose markup is flattened away.
    text: String,
    /// How many elements are open inside a `pre` or a `code`.
    skip: usize,
    /// The nodes collected inside the element.
    children: Vec<EpubNode>,
}

impl Frame {
    /// An empty element frame.
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            id: None,
            payload: Payload::Nothing,
            caption: None,
            text: String::new(),
            skip: 0,
            children: Vec::new(),
        }
    }

    /// Whether the element keeps its content as plain text instead of nodes.
    fn is_verbatim(&self) -> bool {
        matches!(self.kind, Kind::Pre | Kind::Code)
    }

    /// The nodes this element contributes to the element around it.
    fn finish(self) -> Vec<EpubNode> {
        let Self {
            kind,
            id,
            payload,
            caption,
            text,
            children,
            ..
        } = self;
        let children = tidy(children, kind.trims_edges());
        match kind {
            Kind::Root | Kind::Transparent => children,
            Kind::Heading(level) => vec![EpubNode::Heading {
                level,
                id,
                children,
            }],
            Kind::Paragraph => vec![EpubNode::Paragraph {
                id,
                align: align_of_payload(&payload),
                children,
            }],
            Kind::Pre => vec![EpubNode::Pre {
                id,
                text: preformatted(text),
            }],
            Kind::Code => vec![EpubNode::Code {
                text: collapse(&text),
            }],
            Kind::Block | Kind::Caption => vec![EpubNode::Block { id, children }],
            Kind::BlockQuote => vec![EpubNode::BlockQuote { id, children }],
            Kind::List { ordered } => vec![EpubNode::List {
                ordered,
                id,
                items: list_items(children),
            }],
            Kind::Inline(kind) => vec![EpubNode::Inline { kind, id, children }],
            Kind::Link => match payload {
                Payload::Href(href) => vec![EpubNode::Link { href, id, children }],
                _ => children,
            },
            Kind::Image => match payload {
                Payload::Image { src_zip_path, alt } if !src_zip_path.is_empty() => {
                    vec![EpubNode::Image {
                        src_zip_path,
                        alt,
                        id,
                    }]
                }
                _ => Vec::new(),
            },
            Kind::Table => {
                let mut nodes = caption.unwrap_or_default();
                nodes.push(EpubNode::Table {
                    id,
                    rows: table_rows(children),
                });
                nodes
            }
            Kind::LineBreak => vec![EpubNode::LineBreak],
            Kind::HorizontalRule => vec![EpubNode::HorizontalRule],
        }
    }
}

/// What an open element carries that its node holds besides its children.
enum Payload {
    /// Nothing: the kind, the id, and the children say it all.
    Nothing,
    /// The text alignment of a paragraph.
    Align(TextAlign),
    /// The target of a link.
    Href(EpubHref),
    /// The archive path and alternative text of an image.
    Image { src_zip_path: String, alt: String },
}

/// The kind of node the element `name` becomes.
fn kind_of(name: &str) -> Kind {
    match name {
        "h1" => Kind::Heading(1),
        "h2" => Kind::Heading(2),
        "h3" => Kind::Heading(3),
        "h4" => Kind::Heading(4),
        "h5" => Kind::Heading(5),
        "h6" => Kind::Heading(6),
        "p" => Kind::Paragraph,
        "div" | "section" | "article" | "aside" | "header" | "footer" | "nav" | "figure"
        | "figcaption" | "address" | "li" | "dt" | "dd" | "tr" | "td" | "th" => Kind::Block,
        "blockquote" => Kind::BlockQuote,
        "pre" => Kind::Pre,
        "code" | "kbd" | "samp" | "tt" => Kind::Code,
        "ol" => Kind::List { ordered: true },
        "ul" | "menu" => Kind::List { ordered: false },
        "em" | "i" | "cite" | "dfn" | "var" => Kind::Inline(InlineKind::Emphasis),
        "strong" | "b" => Kind::Inline(InlineKind::Strong),
        "sup" => Kind::Inline(InlineKind::Superscript),
        "sub" => Kind::Inline(InlineKind::Subscript),
        "u" | "ins" => Kind::Inline(InlineKind::Underline),
        "s" | "strike" | "del" => Kind::Inline(InlineKind::Strikethrough),
        "span" | "small" | "big" | "mark" | "abbr" | "q" | "time" | "font" | "label" | "bdi"
        | "bdo" | "wbr" => Kind::Inline(InlineKind::Span),
        "a" => Kind::Link,
        "img" => Kind::Image,
        "table" => Kind::Table,
        "caption" => Kind::Caption,
        "br" => Kind::LineBreak,
        "hr" => Kind::HorizontalRule,
        _ => Kind::Transparent,
    }
}

/// Whether `name` is on the drop list.
fn is_dropped(name: &str) -> bool {
    DROPPED.contains(&name)
}

/// The alignment a paragraph declares, by attribute or by inline style.
fn align_of(element: &BytesStart<'_>) -> Result<TextAlign, EbookError> {
    if let Some(align) = attribute(element, "align")? {
        return Ok(text_align(&align));
    }
    Ok(
        attribute(element, "style")?.map_or(TextAlign::Left, |style| {
            style_align(&style).unwrap_or_default()
        }),
    )
}

/// The alignment a `text-align` declaration names, when a style carries one.
fn style_align(style: &str) -> Option<TextAlign> {
    let style = style.to_ascii_lowercase();
    let (_, declaration) = style.split_once("text-align")?;
    let (_, value) = declaration.split_once(':')?;
    Some(text_align(value.split(';').next()?))
}

/// The alignment a value names, left for everything it does not name.
fn text_align(value: &str) -> TextAlign {
    match value.trim() {
        "center" => TextAlign::Center,
        "right" => TextAlign::Right,
        "justify" => TextAlign::Justify,
        _ => TextAlign::Left,
    }
}

/// The alignment a closed paragraph carries.
fn align_of_payload(payload: &Payload) -> TextAlign {
    if let Payload::Align(align) = payload {
        *align
    } else {
        TextAlign::Left
    }
}

/// The items of a list, each the nodes of one `<li>`.
///
/// An `<li>` becomes a [`EpubNode::Block`] while the walk runs, because the
/// tree has no node of its own for a list item; this is where it is unwrapped.
fn list_items(children: Vec<EpubNode>) -> Vec<Vec<EpubNode>> {
    children
        .into_iter()
        .filter_map(|node| match node {
            EpubNode::Block { children, .. } => Some(children),
            EpubNode::Text(_) => None,
            node => Some(vec![node]),
        })
        .collect()
}

/// The rows of a table.
///
/// `<tr>`, `<td>`, and `<th>` all become [`EpubNode::Block`]s while the walk
/// runs, because the tree stores a row as cells and a cell as nodes; this
/// unwraps both levels. A row that holds no cell is dropped.
fn table_rows(children: Vec<EpubNode>) -> Vec<EpubTableRow> {
    children
        .into_iter()
        .filter_map(|node| match node {
            EpubNode::Block { children, .. } => Some(EpubTableRow {
                cells: table_cells(children),
            }),
            _ => None,
        })
        .collect()
}

/// The nodes of each cell of one table row.
fn table_cells(children: Vec<EpubNode>) -> Vec<Vec<EpubNode>> {
    children
        .into_iter()
        .filter_map(|node| match node {
            EpubNode::Block { children, .. } => Some(children),
            _ => None,
        })
        .collect()
}

/// The text of a `pre`, without the newline a document writes directly after
/// the opening tag and the one it writes directly before the closing tag.
///
/// HTML drops the first of the two, and a newline the closing tag follows would
/// paint an empty last line. Every other newline stays, and so does the
/// indentation of the first line: the block is read as it was written.
fn preformatted(mut text: String) -> String {
    let newlines = ["\r\n", "\n"];
    if let Some(newline) = newlines.iter().find(|newline| text.starts_with(**newline)) {
        text.replace_range(..newline.len(), "");
    }
    if let Some(newline) = newlines.iter().find(|newline| text.ends_with(**newline)) {
        let end = text.len() - newline.len();
        text.truncate(end);
    }
    text
}

/// The children of an element, with the whitespace a document lays itself out
/// with reduced to what a reader shows.
///
/// Adjacent text nodes merge and every run of whitespace inside one collapses
/// to a single space. A block also drops the space its own indentation leaves at
/// its edges; an inline run keeps it, because that space is what holds its words
/// apart from the ones around it.
fn tidy(children: Vec<EpubNode>, trims_edges: bool) -> Vec<EpubNode> {
    let mut nodes = merge_text(children);
    if trims_edges {
        trim_edges(&mut nodes);
    }
    nodes.retain(|node| !matches!(node, EpubNode::Text(text) if text.is_empty()));
    drop_block_gaps(&mut nodes);
    nodes
}

/// Removes the whitespace a document indents itself with around a block.
///
/// The space between two inline runs is all that keeps two words apart, so it
/// stays; the space next to a block renders nothing, and a caller counting the
/// blocks of a chapter must not see it as one.
fn drop_block_gaps(nodes: &mut Vec<EpubNode>) {
    let mut index = 0;
    while index < nodes.len() {
        let blank = matches!(&nodes[index], EpubNode::Text(text) if text.trim().is_empty());
        if blank
            && (index == 0
                || nodes.get(index - 1).is_some_and(is_block)
                || nodes.get(index + 1).is_none_or(is_block))
        {
            nodes.remove(index);
            continue;
        }
        index += 1;
    }
}

/// Whether a node stands as a block of its own.
fn is_block(node: &EpubNode) -> bool {
    matches!(
        node,
        EpubNode::Heading { .. }
            | EpubNode::Paragraph { .. }
            | EpubNode::Block { .. }
            | EpubNode::BlockQuote { .. }
            | EpubNode::Pre { .. }
            | EpubNode::List { .. }
            | EpubNode::Table { .. }
            | EpubNode::HorizontalRule
    )
}

/// The children with their text nodes collapsed and adjacent ones merged.
fn merge_text(children: Vec<EpubNode>) -> Vec<EpubNode> {
    let mut nodes: Vec<EpubNode> = Vec::with_capacity(children.len());
    for child in children {
        let EpubNode::Text(text) = child else {
            nodes.push(child);
            continue;
        };
        let text = collapse(&text);
        match nodes.last_mut() {
            Some(EpubNode::Text(previous)) => previous.push_str(&text),
            _ => nodes.push(EpubNode::Text(text)),
        }
    }
    nodes
}

/// Drops the space the first and the last text node of a block start or end
/// with.
///
/// A block's own indentation would otherwise show up as a space at its edges,
/// while the space between two inline runs has to stay.
fn trim_edges(nodes: &mut [EpubNode]) {
    if let Some(EpubNode::Text(text)) = nodes.first_mut() {
        *text = text.trim_start().to_owned();
    }
    if let Some(EpubNode::Text(text)) = nodes.last_mut() {
        *text = text.trim_end().to_owned();
    }
}

/// Collapses every run of whitespace in `text` to one space, keeping the one
/// space at each end that separates it from the words around it.
pub(super) fn collapse(text: &str) -> String {
    let mut collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return if text.is_empty() {
            collapsed
        } else {
            " ".to_owned()
        };
    }
    if text.starts_with(char::is_whitespace) {
        collapsed.insert(0, ' ');
    }
    if text.ends_with(char::is_whitespace) {
        collapsed.push(' ');
    }
    collapsed
}

/// The text a character or entity reference stands for.
///
/// The HTML named references resolve as well as the five XML ones: an EPUB 2
/// document is XHTML written by HTML tools, so `&mdash;` and `&eacute;` are what
/// a book writes. A name nothing defines keeps the text the document wrote, so
/// `&bogus;` shows as `&bogus;` instead of vanishing from the sentence it sits
/// in.
pub(super) fn resolve_reference(reference: &BytesRef<'_>) -> String {
    decode_html_entities(&format!("&{};", &**reference)).into_owned()
}
