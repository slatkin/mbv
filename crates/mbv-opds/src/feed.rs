//! OPDS 1.2 Atom catalog parsing: navigation entries, acquisition entries,
//! the `rel="next"` page link, the `rel="search"` search link, cover links,
//! relative href resolution, and the `OpenSearch` description that resolves a
//! search template.

use quick_xml::XmlVersion;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesEnd, BytesRef, BytesStart, Event};
use quick_xml::reader::Reader;

use crate::OpdsError;

/// The `rel` an OPDS acquisition link carries. A link may append a suffix
/// such as `open-access`.
const ACQUISITION_REL: &str = "http://opds-spec.org/acquisition";
/// The `rel` of a full-size cover image.
const COVER_REL: &str = "http://opds-spec.org/image";
/// The `rel` of a cover thumbnail.
const THUMBNAIL_REL: &str = "http://opds-spec.org/image/thumbnail";
/// The `rel` of the pagination link to the next page of a feed.
const NEXT_REL: &str = "next";
/// The `rel` of the search link, either a URI template or an `OpenSearch`
/// description.
const SEARCH_REL: &str = "search";
/// The `rel` of the navigation link to a child catalog.
const SUBSECTION_REL: &str = "subsection";
/// The media type every OPDS catalog link declares, with or without a
/// `profile=opds-catalog` parameter.
const ATOM_TYPE: &str = "application/atom+xml";

/// One navigation entry of an OPDS feed: a browse section that leads to
/// another catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpdsNavEntry {
    /// The Atom `<id>` of the entry.
    pub id: String,
    /// The Atom `<title>` of the entry.
    pub title: String,
    /// The absolute URL of the child catalog, resolved against the feed URL.
    pub href: String,
    /// The Atom `<subtitle>`, when the entry carries one.
    pub subtitle: Option<String>,
}

/// One download link of an acquisition entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpdsAcquisitionLink {
    /// The absolute download URL, resolved against the feed URL.
    pub href: String,
    /// The media type the link declares, as the server wrote it.
    pub mime_type: String,
    /// The `length` attribute, when the server declares the byte size.
    pub length_bytes: Option<u64>,
}

/// One acquisition entry of an OPDS feed: a book the catalog offers for
/// download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpdsBook {
    /// The Atom `<id>` of the entry.
    pub id: String,
    /// The Atom `<title>` of the entry.
    pub title: String,
    /// Every Atom `<author><name>`, in document order.
    pub authors: Vec<String>,
    /// The Atom `<summary>`, or the `<content>` when the entry has no summary.
    pub summary: Option<String>,
    /// The Atom `<published>` date, or the `<updated>` date when published is
    /// absent.
    pub published: Option<String>,
    /// Every Atom `<category>` label, falling back to its term.
    pub categories: Vec<String>,
    /// The absolute cover URL, full-size before thumbnail.
    pub cover_href: Option<String>,
    /// Every supported download link, ordered EPUB before CBZ before PDF.
    pub acquisitions: Vec<OpdsAcquisitionLink>,
}

/// One parsed OPDS 1.2 Atom document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpdsFeed {
    /// The navigation entries, in document order.
    pub nav_entries: Vec<OpdsNavEntry>,
    /// The acquisition entries, in document order.
    pub books: Vec<OpdsBook>,
    /// The absolute URL of the next page, from the `rel="next"` link.
    pub next_href: Option<String>,
    /// The absolute URL of the search document, from the `rel="search"` link.
    pub search_href: Option<String>,
}

/// The ebook formats a reader can open, ordered by preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookFormat {
    /// An EPUB book: `application/epub+zip`.
    Epub,
    /// A comic archive: `application/vnd.comicbook+zip` or `application/x-cbz`.
    Cbz,
    /// A PDF document: `application/pdf`.
    Pdf,
}

impl BookFormat {
    /// The format a media type names, ignoring any parameters, or `None` when
    /// this build cannot open it.
    #[must_use]
    pub fn from_mime(mime: &str) -> Option<Self> {
        let base = mime
            .split(';')
            .next()
            .unwrap_or(mime)
            .trim()
            .to_ascii_lowercase();
        match base.as_str() {
            "application/epub+zip" => Some(Self::Epub),
            "application/vnd.comicbook+zip" | "application/x-cbz" => Some(Self::Cbz),
            "application/pdf" => Some(Self::Pdf),
            _ => None,
        }
    }

    /// The preference order of the format, lowest first: EPUB, then CBZ, then
    /// PDF.
    #[must_use]
    pub fn priority(&self) -> u8 {
        match self {
            Self::Epub => 0,
            Self::Cbz => 1,
            Self::Pdf => 2,
        }
    }

    /// The lowercase name the format is cached under and identified by:
    /// `epub`, `cbz`, or `pdf`.
    #[must_use]
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Epub => "epub",
            Self::Cbz => "cbz",
            Self::Pdf => "pdf",
        }
    }
}

/// An `OpenSearch` 1.1 description's Atom search template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenSearchTemplate {
    /// The `template` attribute of the Atom `Url` element: a URI template
    /// carrying `{searchTerms}`.
    pub url_template: String,
}

/// Parses one OPDS 1.2 Atom document.
///
/// Every href the document carries is resolved against `feed_url`, so the
/// caller never joins a relative href itself.
///
/// # Errors
///
/// Returns [`OpdsError::Xml`] when the document is not one complete Atom feed,
/// and [`OpdsError::InvalidUrl`] when `feed_url` is not an absolute `http(s)`
/// URL.
pub fn parse_feed(xml: &str, feed_url: &str) -> Result<OpdsFeed, OpdsError> {
    let mut parser = FeedParser::new(HrefBase::parse(feed_url)?);
    parser.read(xml)?;
    Ok(parser.feed)
}

/// Parses the Atom `Url` template out of an `OpenSearch` 1.1 description.
///
/// # Errors
///
/// Returns [`OpdsError::Xml`] when the document is not well-formed XML or
/// declares no Atom `Url` element with a `template`.
pub fn parse_opensearch_template(xml: &str) -> Result<OpenSearchTemplate, OpdsError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().expand_empty_elements = true;
    loop {
        let event = reader
            .read_event()
            .map_err(|error| OpdsError::xml(error.to_string()))?;
        match event {
            Event::Start(element) => {
                let name = element.local_name();
                if name.as_ref().eq_ignore_ascii_case("url")
                    && let Some(url_template) = atom_template(&element)?
                {
                    return Ok(OpenSearchTemplate { url_template });
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Err(OpdsError::xml(
        "the OpenSearch description has no Atom URL template",
    ))
}

/// The `template` of an `OpenSearch` `Url` element that advertises an Atom feed.
fn atom_template(element: &BytesStart<'_>) -> Result<Option<String>, OpdsError> {
    let Some(mime_type) = attribute(element, "type")? else {
        return Ok(None);
    };
    if !mime_type.trim().to_ascii_lowercase().starts_with(ATOM_TYPE) {
        return Ok(None);
    }
    attribute(element, "template")
}

/// The element text an Atom entry carries, and where it belongs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Id,
    Title,
    Subtitle,
    AuthorName,
    Summary,
    Content,
    Published,
    Updated,
}

impl Field {
    /// The entry field `name` fills, or `None` when the entry does not carry
    /// it.
    fn of(name: &str, in_author: bool) -> Option<Self> {
        Some(match name {
            "id" => Self::Id,
            "title" => Self::Title,
            "subtitle" => Self::Subtitle,
            "summary" => Self::Summary,
            "content" => Self::Content,
            "published" => Self::Published,
            "updated" => Self::Updated,
            "name" if in_author => Self::AuthorName,
            _ => return None,
        })
    }
}

/// One element whose text is being collected.
struct Capture {
    field: Field,
    /// How many inner elements are open inside the captured element.
    depth: usize,
    text: String,
}

/// One link of an Atom entry or of the feed itself.
struct EntryLink {
    rel: String,
    href: String,
    mime_type: Option<String>,
    length_bytes: Option<u64>,
}

/// An Atom entry under construction.
#[derive(Default)]
struct EntryBuilder {
    id: String,
    title: String,
    subtitle: Option<String>,
    authors: Vec<String>,
    summary: Option<String>,
    content: Option<String>,
    published: Option<String>,
    updated: Option<String>,
    categories: Vec<String>,
    links: Vec<EntryLink>,
}

/// The parse state of one feed document.
struct FeedParser {
    base: HrefBase,
    feed: OpdsFeed,
    entry: Option<EntryBuilder>,
    capture: Option<Capture>,
    in_author: bool,
    /// Whether the parser is inside a `<source>`: the feed an entry was copied
    /// from, whose contents are not the entry's own.
    in_source: bool,
    /// How many elements are open, so a truncated document fails.
    depth: usize,
    /// Whether the document opened with its `<feed>` root.
    saw_feed: bool,
}

impl FeedParser {
    fn new(base: HrefBase) -> Self {
        Self {
            base,
            feed: OpdsFeed::default(),
            entry: None,
            capture: None,
            in_author: false,
            in_source: false,
            depth: 0,
            saw_feed: false,
        }
    }

    fn read(&mut self, xml: &str) -> Result<(), OpdsError> {
        let mut reader = Reader::from_str(xml);
        reader.config_mut().expand_empty_elements = true;
        loop {
            let event = reader
                .read_event()
                .map_err(|error| OpdsError::xml(error.to_string()))?;
            match event {
                Event::Start(element) => self.start(&element)?,
                Event::End(element) => self.end(&element),
                Event::Text(text) => self.text(text.as_ref()),
                Event::CData(data) => self.text(data.as_ref()),
                Event::GeneralRef(reference) => self.reference(&reference),
                Event::Eof => return self.finish(),
                _ => {}
            }
        }
    }

    /// Rejects a document that is not one complete Atom feed.
    fn finish(&self) -> Result<(), OpdsError> {
        if !self.saw_feed {
            return Err(OpdsError::xml("the document has no Atom feed element"));
        }
        if self.depth != 0 {
            return Err(OpdsError::xml("the document ends inside an element"));
        }
        Ok(())
    }

    fn start(&mut self, element: &BytesStart<'_>) -> Result<(), OpdsError> {
        let root = self.depth == 0;
        self.depth += 1;
        let name = element.local_name();
        if root {
            if name.as_ref() != "feed" {
                return Err(OpdsError::xml(format!(
                    "the root element is <{name}>, not <feed>"
                )));
            }
            self.saw_feed = true;
        }
        if let Some(capture) = &mut self.capture {
            capture.depth += 1;
            return Ok(());
        }
        match name.as_ref() {
            "entry" => self.entry = Some(EntryBuilder::default()),
            "author" => self.in_author = true,
            "source" => self.in_source = true,
            "link" => self.link(element)?,
            "category" => self.category(element)?,
            other => self.begin_capture(other),
        }
        Ok(())
    }

    fn end(&mut self, element: &BytesEnd<'_>) {
        self.depth = self.depth.saturating_sub(1);
        if self.capture.is_some() {
            let Some(mut capture) = self.capture.take() else {
                return;
            };
            if capture.depth > 0 {
                capture.depth -= 1;
                self.capture = Some(capture);
            } else {
                self.finish_capture(&capture);
            }
            return;
        }
        let name = element.local_name();
        match name.as_ref() {
            "entry" => {
                if let Some(entry) = self.entry.take() {
                    self.finish_entry(entry);
                }
            }
            "author" => self.in_author = false,
            "source" => self.in_source = false,
            _ => {}
        }
    }

    /// Appends element text, or the content of a CDATA section, to the open
    /// capture.
    fn text(&mut self, content: &str) {
        if let Some(capture) = &mut self.capture {
            capture.text.push_str(content);
        }
    }

    fn reference(&mut self, reference: &BytesRef<'_>) {
        let Some(capture) = &mut self.capture else {
            return;
        };
        if let Ok(Some(character)) = reference.resolve_char_ref() {
            capture.text.push(character);
        } else if let Some(text) = resolve_predefined_entity(reference) {
            capture.text.push_str(text);
        }
    }

    /// Starts collecting the text of `name` when it names an entry field.
    fn begin_capture(&mut self, name: &str) {
        if self.entry.is_none() || self.in_source {
            return;
        }
        let Some(field) = Field::of(name, self.in_author) else {
            return;
        };
        self.capture = Some(Capture {
            field,
            depth: 0,
            text: String::new(),
        });
    }

    fn finish_capture(&mut self, capture: &Capture) {
        let Some(entry) = &mut self.entry else {
            return;
        };
        let text = capture.text.trim().to_owned();
        match capture.field {
            Field::Id => entry.id = text,
            Field::Title => entry.title = text,
            Field::Subtitle => entry.subtitle = Some(text),
            Field::AuthorName => entry.authors.push(text),
            Field::Summary => entry.summary = Some(text),
            Field::Content => entry.content = Some(text),
            Field::Published => entry.published = Some(text),
            Field::Updated => entry.updated = Some(text),
        }
    }

    /// Reads one `<link>`: an entry link, or the feed's pagination or search
    /// link.
    fn link(&mut self, element: &BytesStart<'_>) -> Result<(), OpdsError> {
        if self.in_source {
            return Ok(());
        }
        let Some(href) = attribute(element, "href")? else {
            return Ok(());
        };
        if href.trim().is_empty() {
            return Ok(());
        }
        let rel = attribute(element, "rel")?;
        let mime_type = attribute(element, "type")?;
        let length_bytes =
            attribute(element, "length")?.and_then(|length| length.trim().parse::<u64>().ok());
        let href = self.base.resolve(&href);
        if let Some(entry) = &mut self.entry {
            entry.links.push(EntryLink {
                rel: rel.unwrap_or_default(),
                href,
                mime_type,
                length_bytes,
            });
            return Ok(());
        }
        match rel.as_deref() {
            Some(NEXT_REL) => self.feed.next_href = Some(href),
            Some(SEARCH_REL) => self.feed.search_href = Some(href),
            _ => {}
        }
        Ok(())
    }

    /// Reads one `<category>` into the open entry.
    fn category(&mut self, element: &BytesStart<'_>) -> Result<(), OpdsError> {
        if self.in_source {
            return Ok(());
        }
        let Some(entry) = &mut self.entry else {
            return Ok(());
        };
        let label = attribute(element, "label")?.or(attribute(element, "term")?);
        if let Some(label) = label {
            entry.categories.push(label);
        }
        Ok(())
    }

    /// Files a completed Atom entry as a navigation entry or as a book.
    fn finish_entry(&mut self, entry: EntryBuilder) {
        if entry.links.iter().any(|link| is_acquisition_rel(&link.rel)) {
            self.feed.books.push(book_from(entry));
        } else if let Some(nav_entry) = nav_entry_from(entry) {
            self.feed.nav_entries.push(nav_entry);
        }
    }
}

/// Whether `rel` names an OPDS acquisition, with or without a suffix.
fn is_acquisition_rel(rel: &str) -> bool {
    rel == ACQUISITION_REL || rel.starts_with("http://opds-spec.org/acquisition/")
}

/// Whether `mime_type` names an Atom catalog.
fn is_atom_type(mime_type: &str) -> bool {
    mime_type.trim().to_ascii_lowercase().starts_with(ATOM_TYPE)
}

/// Builds a book from a completed acquisition entry, keeping only the download
/// links this build can open, ordered by format preference.
fn book_from(entry: EntryBuilder) -> OpdsBook {
    let mut acquisitions: Vec<OpdsAcquisitionLink> = entry
        .links
        .iter()
        .filter(|link| is_acquisition_rel(&link.rel))
        .filter_map(acquisition_link)
        .collect();
    acquisitions.sort_by_key(|link| {
        BookFormat::from_mime(&link.mime_type).map_or(u8::MAX, |format| format.priority())
    });
    let cover_href = entry
        .links
        .iter()
        .find(|link| link.rel == COVER_REL)
        .or_else(|| entry.links.iter().find(|link| link.rel == THUMBNAIL_REL))
        .map(|link| link.href.clone());
    OpdsBook {
        id: entry.id,
        title: entry.title,
        authors: entry.authors,
        summary: entry.summary.or(entry.content),
        published: entry.published.or(entry.updated),
        categories: entry.categories,
        cover_href,
        acquisitions,
    }
}

/// The supported acquisition of one entry link, or `None` when the link names
/// a format this build cannot open or declares no media type.
fn acquisition_link(link: &EntryLink) -> Option<OpdsAcquisitionLink> {
    let mime_type = link.mime_type.as_deref()?;
    BookFormat::from_mime(mime_type)?;
    Some(OpdsAcquisitionLink {
        href: link.href.clone(),
        mime_type: mime_type.to_owned(),
        length_bytes: link.length_bytes,
    })
}

/// Builds a navigation entry from a completed entry, or `None` when the entry
/// links nowhere.
fn nav_entry_from(entry: EntryBuilder) -> Option<OpdsNavEntry> {
    let href = entry
        .links
        .iter()
        .find(|link| link.rel == SUBSECTION_REL)
        .or_else(|| {
            entry
                .links
                .iter()
                .find(|link| link.mime_type.as_deref().is_some_and(is_atom_type))
        })
        .or_else(|| entry.links.first())?
        .href
        .clone();
    Some(OpdsNavEntry {
        id: entry.id,
        title: entry.title,
        href,
        subtitle: entry.subtitle,
    })
}

/// The unescaped value of the attribute named `name`, or `None` when the
/// element does not carry it.
fn attribute(element: &BytesStart<'_>, name: &str) -> Result<Option<String>, OpdsError> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| OpdsError::xml(format!("{name}: {error}")))?;
        if attribute.key.local_name().as_ref() == name {
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|error| OpdsError::xml(format!("{name}: {error}")))?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

/// An absolute `http(s)` URL that relative hrefs resolve against.
pub(crate) struct HrefBase {
    scheme: String,
    authority: String,
    path: String,
}

impl HrefBase {
    pub(crate) fn parse(url: &str) -> Result<Self, OpdsError> {
        let url = url.trim();
        let Some((scheme, rest)) = url.split_once("://") else {
            return Err(OpdsError::invalid_url(url));
        };
        let scheme = scheme.to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return Err(OpdsError::invalid_url(url));
        }
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..authority_end];
        if authority.is_empty() {
            return Err(OpdsError::invalid_url(url));
        }
        let remainder = &rest[authority_end..];
        let path_end = remainder.find(['?', '#']).unwrap_or(remainder.len());
        let path = &remainder[..path_end];
        Ok(Self {
            scheme,
            authority: authority.to_owned(),
            path: if path.is_empty() { "/" } else { path }.to_owned(),
        })
    }

    /// The absolute URL `href` names, resolved the way RFC 3986 resolves a
    /// reference against a base URL.
    pub(crate) fn resolve(&self, href: &str) -> String {
        let href = href.trim();
        if has_scheme(href) {
            return href.to_owned();
        }
        if let Some(authority) = href.strip_prefix("//") {
            return format!("{}://{authority}", self.scheme);
        }
        let (path, suffix) = split_suffix(href);
        let resolved = if path.is_empty() {
            self.path.clone()
        } else if path.starts_with('/') {
            normalize_path(path)
        } else {
            normalize_path(&format!("{}{path}", self.directory()))
        };
        format!("{}://{}{resolved}{suffix}", self.scheme, self.authority)
    }

    /// The path of the directory holding this URL, including its trailing
    /// slash.
    fn directory(&self) -> &str {
        self.path
            .rfind('/')
            .map_or("/", |slash| &self.path[..=slash])
    }
}

/// Whether `href` starts with a URL scheme (`https:`, `mailto:`).
fn has_scheme(href: &str) -> bool {
    let Some(colon) = href.find(':') else {
        return false;
    };
    let scheme = &href[..colon];
    !scheme.is_empty()
        && scheme.starts_with(|character: char| character.is_ascii_alphabetic())
        && scheme.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
}

/// Splits a href at its first query or fragment marker.
fn split_suffix(href: &str) -> (&str, &str) {
    let end = href.find(['?', '#']).unwrap_or(href.len());
    href.split_at(end)
}

/// Resolves `.` and `..` segments of an absolute path.
fn normalize_path(path: &str) -> String {
    let mut segments: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "." => {}
            ".." => {
                if segments.len() > 1 {
                    segments.pop();
                }
            }
            other => segments.push(other),
        }
    }
    let joined = segments.join("/");
    if joined.starts_with('/') {
        joined
    } else {
        format!("/{joined}")
    }
}
