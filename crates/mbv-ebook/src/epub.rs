//! EPUB structure: the `META-INF/container.xml` document, the OPF manifest and
//! spine, ZIP resource extraction, and relative path resolution.
//!
//! Everything here reads an archive held in memory, so a caller stays free to
//! cache the bytes however it likes.
//!
//! A chapter is read in [`parse_chapter_xhtml`], which turns one spine document
//! into the sanitized node tree a reader renders, and [`EpubBook::toc`], which
//! reads the contents out of the navigation document an EPUB 3 book carries or
//! the NCX file an EPUB 2 book carries instead.

use std::borrow::Cow;
use std::io::{Cursor, Read};

use html_escape::decode_html_entities;
use percent_encoding::percent_decode_str;
use quick_xml::events::attributes::Attribute;
use quick_xml::events::{BytesEnd, BytesRef, BytesStart, Event};
use quick_xml::reader::Reader;
use zip::ZipArchive;
use zip::result::ZipError;

use crate::EbookError;

mod ast;
mod start;
mod style;
mod toc;
mod xhtml;

pub use ast::{EpubHref, EpubNode, EpubTableRow, EpubTocEntry, InlineKind, TextAlign};
pub use xhtml::parse_chapter_xhtml;

/// The ZIP entry that names the OPF package document of every EPUB.
const CONTAINER_PATH: &str = "META-INF/container.xml";
/// The `container.xml` element that names the OPF document.
const ROOTFILE: &str = "rootfile";
/// The `container.xml` attribute holding the OPF path inside the archive.
const FULL_PATH: &str = "full-path";

/// The metadata an EPUB package document declares.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EpubMetadata {
    /// The book title, empty when the package declares none.
    pub title: String,
    /// Every creator, in document order.
    pub authors: Vec<String>,
    /// The `dc:language` tag, when the package declares one.
    pub language: Option<String>,
    /// The `dc:identifier` of the book, when the package declares one.
    pub identifier: Option<String>,
}

/// One resource the package manifest lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpubManifestItem {
    /// The manifest `id`, which a spine `itemref` names.
    pub id: String,
    /// The resource path inside the archive, resolved against the OPF
    /// directory.
    pub href: String,
    /// The declared media type, empty when the manifest declares none.
    pub media_type: String,
    /// The `properties` the manifest declares, in document order. The `nav`
    /// entry marks the EPUB 3 navigation document.
    pub properties: Vec<String>,
}

/// One document of the reading order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpubSpineItem {
    /// The manifest `id` this spine entry names.
    pub idref: String,
    /// The resource path inside the archive, resolved against the OPF
    /// directory.
    pub href: String,
    /// The declared media type of the manifest item this entry names.
    pub media_type: String,
    /// Whether the document belongs to the linear reading order, which
    /// `linear="no"` turns off.
    pub linear: bool,
}

/// One `<guide><reference>` entry from an EPUB 2 OPF package document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpubGuideReference {
    /// The OPF guide reference type (for example `cover`, `toc`, `text`).
    pub kind: String,
    /// The resolved resource path inside the archive, without any `#fragment`.
    pub href: String,
}

/// An opened EPUB: where its package document lives, what it lists, and the
/// order those resources are read in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EpubBook {
    /// The OPF package document path inside the archive.
    pub opf_path: String,
    /// Every manifest item, in document order.
    pub manifest: Vec<EpubManifestItem>,
    /// The spine, in reading order.
    pub spine: Vec<EpubSpineItem>,
    /// The `<guide>` references declared by an EPUB 2 package document.
    pub guide: Vec<EpubGuideReference>,
    /// The manifest `id` the spine names as its table of contents, which an
    /// EPUB 2 book points at its NCX file with.
    pub toc_idref: Option<String>,
    /// The manifest `id` named by an EPUB 2 `<meta name="cover" content="..."/>`.
    pub cover_id: Option<String>,
    /// The book metadata a reader displays.
    pub metadata: EpubMetadata,
}

impl EpubBook {
    /// Opens the EPUB held in `zip_bytes`.
    ///
    /// # Errors
    ///
    /// Returns [`EbookError::Zip`] when `zip_bytes` is not a readable ZIP,
    /// [`EbookError::InvalidEpub`] when the archive carries no container
    /// document or no package document at the path the container names,
    /// [`EbookError::Xml`] when either document is not well-formed XML, and
    /// [`EbookError::Io`] when an entry cannot be decompressed.
    pub fn open(zip_bytes: &[u8]) -> Result<Self, EbookError> {
        let mut archive = ZipArchive::new(Cursor::new(zip_bytes))?;
        let container = read_entry(&mut archive, CONTAINER_PATH)?.ok_or_else(|| {
            EbookError::invalid_epub(format!("the archive has no {CONTAINER_PATH}"))
        })?;
        let opf_path = parse_container(&utf8(container, CONTAINER_PATH)?)?;
        let package = read_entry(&mut archive, &opf_path)?.ok_or_else(|| {
            EbookError::invalid_epub(format!(
                "the container names {opf_path}, which the archive does not hold"
            ))
        })?;
        OpfParser::new(&opf_path).read(&utf8(package, &opf_path)?)
    }

    /// Extracts the resource at `path` from the archive `zip_bytes`.
    ///
    /// `path` is a resolved ZIP path, exactly as [`Self::manifest`] and
    /// [`Self::spine`] carry it: from the archive root, never from the OPF
    /// directory.
    ///
    /// # Errors
    ///
    /// Returns [`EbookError::Zip`] when the archive is unreadable or holds no
    /// entry at `path`, and [`EbookError::Io`] when decompressing it fails.
    pub fn read_resource(&self, zip_bytes: &[u8], path: &str) -> Result<Vec<u8>, EbookError> {
        let mut archive = ZipArchive::new(Cursor::new(zip_bytes))?;
        read_entry(&mut archive, path)?.ok_or(EbookError::Zip(ZipError::FileNotFound))
    }

    /// Parses the spine chapter at `spine_idx`, extracting safe semantic styles
    /// (headings, bold, italic, alignment) from its linked and inline
    /// stylesheets so publisher CSS classes render distinctly without loading
    /// untrusted CSS into Blitz.
    ///
    /// # Errors
    ///
    /// Returns [`EbookError::OutOfRange`] when `spine_idx` is past the end of
    /// the spine, [`EbookError::Zip`] or [`EbookError::Io`] when the chapter
    /// entry cannot be read, [`EbookError::InvalidEpub`] when it is not UTF-8,
    /// and [`EbookError::Xml`] when it is not well-formed XHTML.
    pub fn parse_chapter(
        &self,
        zip_bytes: &[u8],
        spine_idx: usize,
        spine_hrefs: &[String],
    ) -> Result<Vec<EpubNode>, EbookError> {
        let href = self
            .spine
            .get(spine_idx)
            .map(|item| item.href.as_str())
            .ok_or(EbookError::OutOfRange {
                index: spine_idx,
                count: self.spine.len(),
            })?;
        let xhtml = utf8(self.read_resource(zip_bytes, href)?, href)?;
        let chapter_dir = parent_dir(href);
        let (linked, inline) = style::extract_chapter_css_sources(&xhtml, chapter_dir);
        let mut styles = style::ChapterStyles::default();
        for css_path in &linked {
            if let Ok(bytes) = self.read_resource(zip_bytes, css_path)
                && let Ok(css) = String::from_utf8(bytes)
            {
                styles.parse_css(&css);
            }
        }
        for css in &inline {
            styles.parse_css(css);
        }
        xhtml::parse_chapter_xhtml_with_styles(&xhtml, chapter_dir, spine_idx, spine_hrefs, &styles)
    }

    /// The archive path of the book's cover image, when the package manifest
    /// declares one: EPUB 3 `properties="cover-image"`, then EPUB 2
    /// `<meta name="cover" content="..."/>`, then a manifest image item whose
    /// `id` is `cover` or `cover-image`.
    #[must_use]
    pub fn cover_path(&self) -> Option<&str> {
        if let Some(item) = self.manifest.iter().find(|item| {
            item.properties
                .iter()
                .any(|property| property == "cover-image")
        }) {
            return Some(item.href.as_str());
        }
        if let Some(cover_id) = self.cover_id.as_deref()
            && let Some(item) = self
                .manifest
                .iter()
                .find(|item| item.id == cover_id && item.media_type.starts_with("image/"))
        {
            return Some(item.href.as_str());
        }
        self.manifest
            .iter()
            .find(|item| {
                item.media_type.starts_with("image/")
                    && (item.id.eq_ignore_ascii_case("cover")
                        || item.id.eq_ignore_ascii_case("cover-image"))
            })
            .map(|item| item.href.as_str())
    }

    /// The resolved href of every spine item, in reading order.
    ///
    /// This is the list [`parse_chapter_xhtml`] resolves a chapter's internal
    /// links against, so a caller reads it once and keeps it.
    #[must_use]
    pub fn spine_hrefs(&self) -> Vec<String> {
        self.spine.iter().map(|item| item.href.clone()).collect()
    }

    /// The uncompressed length of every spine document of the archive
    /// `zip_bytes`, in reading order.
    ///
    /// The lengths come from the central directory, which the archive read
    /// once, so no document is decompressed to learn its size. A document the
    /// archive does not hold, or one the directory gives no size for, weighs
    /// nothing, which is what a read that fails reports.
    #[must_use]
    pub fn spine_lengths(&self, zip_bytes: &[u8]) -> Vec<u64> {
        let Ok(archive) = ZipArchive::new(Cursor::new(zip_bytes)) else {
            return self.spine.iter().map(|_| 0).collect();
        };
        self.spine
            .iter()
            .map(|item| {
                archive
                    .index_for_name(&item.href)
                    .and_then(|index| archive.by_index_data(index).ok())
                    .map_or(0, |entry| entry.size())
            })
            .collect()
    }
}

/// Resolves the `href` of a link the document at `base_dir` carries.
///
/// A scheme-qualified href (`https:`, `mailto:`, and any other RFC 3986 scheme)
/// becomes [`EpubHref::External`] unchanged. A bare `#fragment` names `current`
/// with that fragment, and so does an empty href. Any other href resolves
/// against `base_dir` and matches a spine href; one that matches no spine item
/// keeps its resolved path as [`EpubHref::External`], because the renderer has
/// no document to turn to and must not guess.
#[must_use]
pub fn resolve_href(
    href: &str,
    base_dir: &str,
    current: Option<usize>,
    spine_hrefs: &[String],
) -> EpubHref {
    let href = href.trim();
    if is_absolute(href) {
        return EpubHref::External(href.to_owned());
    }
    let (path, fragment) = split_fragment(href);
    let fragment = fragment
        .filter(|fragment| !fragment.is_empty())
        .map(ToOwned::to_owned);
    if path.is_empty() {
        return current.map_or_else(
            || EpubHref::External(href.to_owned()),
            |spine_idx| EpubHref::Internal {
                spine_idx,
                fragment,
            },
        );
    }
    let resolved = resolve_relative_path(base_dir, &percent_decode(path));
    spine_hrefs
        .iter()
        .position(|spine| *spine == resolved)
        .map_or_else(
            || EpubHref::External(resolved),
            |spine_idx| EpubHref::Internal {
                spine_idx,
                fragment,
            },
        )
}

/// Whether `href` names an absolute target instead of a path in the archive.
pub(super) fn is_absolute(href: &str) -> bool {
    let Some((scheme, _)) = href.split_once(':') else {
        return false;
    };
    let mut characters = scheme.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
}

/// Splits an href into the path it names and the fragment after it.
fn split_fragment(href: &str) -> (&str, Option<&str>) {
    href.split_once('#')
        .map_or((href, None), |(path, fragment)| (path, Some(fragment)))
}

/// Resolves `relative` against `base_dir`, both being paths inside the archive.
///
/// Empty and `.` segments are dropped and `..` removes the segment before it,
/// so `("OEBPS/text", "../images/cover.png")` resolves to
/// `OEBPS/images/cover.png`.
///
/// A `relative` that starts with `/` names a path from the archive root, which
/// EPUB permits, so it resolves against the root instead of `base_dir`:
/// `("OEBPS/text", "/OEBPS/images/cover.png")` is `OEBPS/images/cover.png`.
#[must_use]
pub fn resolve_relative_path(base_dir: &str, relative: &str) -> String {
    let base = if relative.starts_with('/') {
        ""
    } else {
        base_dir
    };
    let mut segments: Vec<&str> = Vec::new();
    for segment in base.split('/').chain(relative.split('/')) {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            segment => segments.push(segment),
        }
    }
    segments.join("/")
}

/// The directory part of a ZIP path, or the empty string for a root entry.
fn parent_dir(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// Percent-decodes the `%XX` escapes of one href path.
///
/// An href is a path, not a form value, so `+` stays a plus. An escape that no
/// two hex digits follow stays as it is, and a path whose escapes spell
/// something other than UTF-8 keeps them all: a guessed name opens no entry
/// either. A book that escapes its hrefs (a pandoc export, a desktop-publishing
/// one, anything derived from a web page) stores the decoded name in the ZIP,
/// so this is what makes the entry it names the one that opens.
fn percent_decode(path: &str) -> String {
    percent_decode_str(path)
        .decode_utf8()
        .map_or_else(|_| path.to_owned(), Cow::into_owned)
}

/// The error a document that ends with `depth` elements still open deserves.
///
/// quick-xml reports `Eof` at the end of a truncated document instead of
/// failing, so without this check the part a cut file never reaches is simply
/// missing: a chapter renders blank and a package document loses the rest of
/// its spine.
fn truncated(document: &str, depth: usize) -> EbookError {
    EbookError::xml(format!("{document} ends with {depth} unclosed elements"))
}

/// Reads one ZIP entry by its exact path, or `None` when the archive holds no
/// entry at that path.
fn read_entry<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    path: &str,
) -> Result<Option<Vec<u8>>, EbookError> {
    let mut file = match archive.by_name(path) {
        Ok(file) => file,
        Err(ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(EbookError::Zip(error)),
    };
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// The text of an entry, or an error naming `path` when it is not UTF-8.
fn utf8(bytes: Vec<u8>, path: &str) -> Result<String, EbookError> {
    String::from_utf8(bytes)
        .map_err(|error| EbookError::invalid_epub(format!("{path} is not UTF-8: {error}")))
}

/// The OPF path the `container.xml` document names.
fn parse_container(xml: &str) -> Result<String, EbookError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().expand_empty_elements = true;
    loop {
        let event = reader
            .read_event()
            .map_err(|error| EbookError::xml(error.to_string()))?;
        match event {
            Event::Start(element) => {
                if element.local_name().as_ref().eq_ignore_ascii_case(ROOTFILE) {
                    let path = attribute(&element, FULL_PATH)?.unwrap_or_default();
                    let path = path.trim();
                    if path.is_empty() {
                        return Err(EbookError::invalid_epub(format!(
                            "{CONTAINER_PATH} names no package document"
                        )));
                    }
                    return Ok(path.to_owned());
                }
            }
            Event::Eof => {
                return Err(EbookError::invalid_epub(format!(
                    "{CONTAINER_PATH} names no package document"
                )));
            }
            _ => {}
        }
    }
}

/// The unescaped value of the attribute named `name`, or `None` when the
/// element does not carry it.
fn attribute(element: &BytesStart<'_>, name: &str) -> Result<Option<String>, EbookError> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| EbookError::xml(format!("{name}: {error}")))?;
        if attribute.key.local_name().as_ref() == name {
            return Ok(Some(attribute_value(&attribute)));
        }
    }
    Ok(None)
}

/// The value of one attribute, its character references resolved and its
/// whitespace as XML normalizes it.
///
/// The HTML named references resolve as well as the five XML ones, because a book
/// writes them, and a name nothing defines keeps the text the document wrote: an
/// `alt="Caf&eacute;"` this build could not resolve used to cost the reader the
/// whole chapter.
fn attribute_value(attribute: &Attribute<'_>) -> String {
    let normalized = attribute
        .value
        .replace("\r\n", " ")
        .replace(['\t', '\n', '\r'], " ");
    decode_html_entities(&normalized).into_owned()
}

/// The package metadata element whose text is being collected.
#[derive(Clone, Copy)]
enum MetadataField {
    Title,
    Creator,
    Language,
    Identifier,
}

impl MetadataField {
    /// The metadata field the element `name` fills, or `None` when it carries
    /// none of them.
    fn of(name: &str) -> Option<Self> {
        Some(match name {
            "title" => Self::Title,
            "creator" => Self::Creator,
            "language" => Self::Language,
            "identifier" => Self::Identifier,
            _ => return None,
        })
    }
}

/// The package section the parser is inside.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    /// The package root, outside every section the parser reads.
    Package,
    Metadata,
    Manifest,
    Spine,
    Guide,
}

/// One metadata element whose text is being collected.
struct Capture {
    field: MetadataField,
    /// How many inner elements are open inside the captured element.
    depth: usize,
    text: String,
}

/// The parse state of one OPF package document.
struct OpfParser {
    /// The OPF directory every relative href resolves against.
    opf_dir: String,
    book: EpubBook,
    section: Section,
    capture: Option<Capture>,
}

impl OpfParser {
    /// A parser for the package document at `opf_path`.
    fn new(opf_path: &str) -> Self {
        Self {
            opf_dir: parent_dir(opf_path).to_owned(),
            book: EpubBook {
                opf_path: opf_path.to_owned(),
                ..EpubBook::default()
            },
            section: Section::Package,
            capture: None,
        }
    }

    fn read(mut self, xml: &str) -> Result<EpubBook, EbookError> {
        let mut reader = Reader::from_str(xml);
        reader.config_mut().expand_empty_elements = true;
        let mut depth = 0_usize;
        loop {
            let event = reader
                .read_event()
                .map_err(|error| EbookError::xml(error.to_string()))?;
            match event {
                Event::Start(element) => {
                    depth += 1;
                    self.start(&element)?;
                }
                Event::End(element) => {
                    depth = depth.saturating_sub(1);
                    self.end(&element);
                }
                Event::Text(text) => self.text(text.as_ref()),
                Event::CData(data) => self.text(data.as_ref()),
                Event::GeneralRef(reference) => self.reference(&reference),
                Event::Eof if depth > 0 => {
                    return Err(truncated("the package document", depth));
                }
                Event::Eof => return Ok(self.book),
                _ => {}
            }
        }
    }

    fn start(&mut self, element: &BytesStart<'_>) -> Result<(), EbookError> {
        if let Some(capture) = &mut self.capture {
            capture.depth += 1;
            return Ok(());
        }
        let name = element.local_name().into_inner();
        match name {
            "metadata" => self.section = Section::Metadata,
            "manifest" => self.section = Section::Manifest,
            "spine" => self.spine(element)?,
            "guide" => self.section = Section::Guide,
            "item" if self.section == Section::Manifest => self.manifest_item(element)?,
            "itemref" if self.section == Section::Spine => self.spine_item(element)?,
            "reference" if self.section == Section::Guide => self.guide_reference(element)?,
            "meta" if self.section == Section::Metadata => self.meta_item(element)?,
            _ => {
                if self.section == Section::Metadata
                    && let Some(field) = MetadataField::of(name)
                {
                    self.capture = Some(Capture {
                        field,
                        depth: 0,
                        text: String::new(),
                    });
                }
            }
        }
        Ok(())
    }

    fn end(&mut self, element: &BytesEnd<'_>) {
        let ending_capture = match self.capture.as_mut() {
            Some(capture) if capture.depth == 0 => true,
            Some(capture) => {
                capture.depth -= 1;
                false
            }
            None => false,
        };
        if ending_capture {
            self.finish_capture();
        }
        if matches!(
            element.local_name().into_inner(),
            "metadata" | "manifest" | "spine" | "guide"
        ) {
            self.section = Section::Package;
        }
    }

    fn text(&mut self, content: &str) {
        if let Some(capture) = &mut self.capture {
            capture.text.push_str(content);
        }
    }

    fn reference(&mut self, reference: &BytesRef<'_>) {
        let Some(capture) = &mut self.capture else {
            return;
        };
        capture.text.push_str(&xhtml::resolve_reference(reference));
    }

    /// Adds one manifest `<item>` to the book.
    fn manifest_item(&mut self, element: &BytesStart<'_>) -> Result<(), EbookError> {
        let href = attribute(element, "href")?.unwrap_or_default();
        if href.is_empty() {
            return Ok(());
        }
        let properties = attribute(element, "properties")?.unwrap_or_default();
        self.book.manifest.push(EpubManifestItem {
            id: attribute(element, "id")?.unwrap_or_default(),
            href: resolve_relative_path(&self.opf_dir, &percent_decode(&href)),
            media_type: attribute(element, "media-type")?.unwrap_or_default(),
            properties: properties
                .split_whitespace()
                .map(ToOwned::to_owned)
                .collect(),
        });
        Ok(())
    }

    /// Opens the `<spine>` element, noting the table of contents it names.
    fn spine(&mut self, element: &BytesStart<'_>) -> Result<(), EbookError> {
        self.section = Section::Spine;
        if let Some(idref) = attribute(element, "toc")?
            && self.book.toc_idref.is_none()
        {
            self.book.toc_idref = Some(idref);
        }
        Ok(())
    }

    /// Adds one spine `<itemref>` to the book, resolving the manifest item it
    /// names.
    fn spine_item(&mut self, element: &BytesStart<'_>) -> Result<(), EbookError> {
        let Some(idref) = attribute(element, "idref")? else {
            return Ok(());
        };
        let linear = attribute(element, "linear")?
            .is_none_or(|linear| !linear.trim().eq_ignore_ascii_case("no"));
        let Some(item) = self.book.manifest.iter().find(|item| item.id == idref) else {
            return Ok(());
        };
        let href = item.href.clone();
        let media_type = item.media_type.clone();
        self.book.spine.push(EpubSpineItem {
            idref,
            href,
            media_type,
            linear,
        });
        Ok(())
    }

    /// Records an EPUB 2 `<meta name="cover" content="..."/>` cover id.
    fn meta_item(&mut self, element: &BytesStart<'_>) -> Result<(), EbookError> {
        let Some(name) = attribute(element, "name")? else {
            return Ok(());
        };
        if !name.trim().eq_ignore_ascii_case("cover") {
            return Ok(());
        }
        if let Some(content) = attribute(element, "content")? {
            let content = content.trim();
            if !content.is_empty() && self.book.cover_id.is_none() {
                self.book.cover_id = Some(content.to_owned());
            }
        }
        Ok(())
    }

    /// Adds one `<guide><reference>` to the book.
    fn guide_reference(&mut self, element: &BytesStart<'_>) -> Result<(), EbookError> {
        let Some(kind) = attribute(element, "type")? else {
            return Ok(());
        };
        let Some(href) = attribute(element, "href")? else {
            return Ok(());
        };
        let (path, _) = split_fragment(href.trim());
        if path.is_empty() || is_absolute(path) {
            return Ok(());
        }
        let resolved = resolve_relative_path(&self.opf_dir, &percent_decode(path));
        if !resolved.is_empty() {
            self.book.guide.push(EpubGuideReference {
                kind: kind.trim().to_owned(),
                href: resolved,
            });
        }
        Ok(())
    }

    /// Stores the text of the metadata element that just closed.
    fn finish_capture(&mut self) {
        let Some(capture) = self.capture.take() else {
            return;
        };
        let text = capture.text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        match capture.field {
            MetadataField::Title => {
                if self.book.metadata.title.is_empty() {
                    self.book.metadata.title = text;
                }
            }
            MetadataField::Creator => self.book.metadata.authors.push(text),
            MetadataField::Language => {
                if self.book.metadata.language.is_none() {
                    self.book.metadata.language = Some(text);
                }
            }
            MetadataField::Identifier => {
                if self.book.metadata.identifier.is_none() {
                    self.book.metadata.identifier = Some(text);
                }
            }
        }
    }
}
