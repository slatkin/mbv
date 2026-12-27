//! The table of contents: the EPUB 3 navigation document, and the EPUB 2 NCX
//! that older books carry instead.
//!
//! Both formats declare the same thing in different markup: a tree of entries,
//! each with a title and a target. The walks below build that tree and resolve
//! every target against the spine, so a caller navigates entries exactly as it
//! navigates a link inside a chapter.

use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::reader::Reader;

use crate::EbookError;
use crate::epub::ast::{EpubHref, EpubTocEntry};
use crate::epub::xhtml::{collapse, resolve_reference};
use crate::epub::{EpubBook, attribute, parent_dir, resolve_href, truncated, utf8};

/// The declared media type of an EPUB 2 navigation document.
const NCX_MEDIA_TYPE: &str = "application/x-dtbncx+xml";
/// The manifest property that marks the EPUB 3 navigation document.
const NAV_PROPERTY: &str = "nav";
/// The attribute naming a `nav` element's purpose.
const NAV_TYPE: &str = "type";
/// The purpose of the `nav` element an EPUB 3 book puts its contents in.
const TOC_NAV: &str = "toc";
/// The purpose of the `nav` element an EPUB 3 book puts its landmarks in.
const LANDMARKS_NAV: &str = "landmarks";
/// The landmark type marking the start of primary body content.
const BODYMATTER_TYPE: &str = "bodymatter";

impl EpubBook {
    /// Reads this book's table of contents from the archive `zip_bytes`.
    ///
    /// An EPUB 3 book carries a navigation document, which wins. An EPUB 2 book
    /// carries an NCX file instead, named by the spine's `toc` attribute or, in
    /// its absence, by the manifest item with the NCX media type. A book that
    /// declares neither has no contents to list, so the call returns an empty
    /// list rather than an error.
    ///
    /// # Errors
    ///
    /// Returns [`EbookError::Zip`] when the archive is unreadable or no longer
    /// holds the navigation document its package names, [`EbookError::Xml`]
    /// when that document is not well-formed XML, and [`EbookError::Io`] when
    /// the entry cannot be decompressed.
    pub fn toc(&self, zip_bytes: &[u8]) -> Result<Vec<EpubTocEntry>, EbookError> {
        let Some((href, kind)) = self.navigation() else {
            return Ok(Vec::new());
        };
        let xml = utf8(self.read_resource(zip_bytes, &href)?, &href)?;
        let spine_hrefs = self.spine_hrefs();
        let base_dir = parent_dir(&href);
        match kind {
            Navigation::Document => read_nav(&xml, base_dir, &spine_hrefs),
            Navigation::Ncx => read_ncx(&xml, base_dir, &spine_hrefs),
        }
    }

    /// The navigation document this book names, and the way it is written.
    fn navigation(&self) -> Option<(String, Navigation)> {
        if let Some(item) = self.manifest.iter().find(|item| {
            item.properties
                .iter()
                .any(|property| property == NAV_PROPERTY)
        }) {
            return Some((item.href.clone(), Navigation::Document));
        }
        let ncx = self
            .toc_idref
            .as_ref()
            .and_then(|idref| self.manifest.iter().find(|item| &item.id == idref))
            .or_else(|| {
                self.manifest
                    .iter()
                    .find(|item| item.media_type == NCX_MEDIA_TYPE)
            });
        ncx.map(|item| (item.href.clone(), Navigation::Ncx))
    }

    /// The spine index marked as `bodymatter` in an EPUB 3 `landmarks` nav, if
    /// present and resolving to a spine document.
    pub(super) fn bodymatter_spine_idx(&self, zip_bytes: &[u8]) -> Option<usize> {
        let (href, Navigation::Document) = self.navigation()? else {
            return None;
        };
        let xml = utf8(self.read_resource(zip_bytes, &href).ok()?, &href).ok()?;
        let spine_hrefs = self.spine_hrefs();
        read_bodymatter(&xml, parent_dir(&href), &spine_hrefs)
    }
}

/// Scans an EPUB 3 navigation document for `<nav epub:type="landmarks">` and
/// returns the spine index of its `<a epub:type="bodymatter">` link, if any.
fn read_bodymatter(xml: &str, base_dir: &str, spine_hrefs: &[String]) -> Option<usize> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().expand_empty_elements = true;
    let mut in_landmarks = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let name = element.local_name().into_inner();
                if name == "nav" {
                    let declared = attribute(&element, NAV_TYPE).ok().flatten();
                    in_landmarks = declared.is_some_and(|value| {
                        value.split_whitespace().any(|token| token == LANDMARKS_NAV)
                    });
                } else if in_landmarks && name == "a" {
                    let declared = attribute(&element, NAV_TYPE).ok().flatten();
                    let is_body = declared.is_some_and(|value| {
                        value
                            .split_whitespace()
                            .any(|token| token == BODYMATTER_TYPE)
                    });
                    if is_body
                        && let Some(href) = attribute(&element, "href").ok().flatten()
                        && let EpubHref::Internal { spine_idx, .. } =
                            resolve_href(&href, base_dir, None, spine_hrefs)
                    {
                        return Some(spine_idx);
                    }
                }
            }
            Ok(Event::End(element)) => {
                if in_landmarks && element.local_name().into_inner() == "nav" {
                    in_landmarks = false;
                }
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
    }
}

/// How a navigation document is written.
enum Navigation {
    /// An EPUB 3 XHTML navigation document.
    Document,
    /// An EPUB 2 NCX file.
    Ncx,
}

/// The entry a contents heading contributes when it names no target.
///
/// The heading only groups the entries nested under it, so it keeps an empty
/// [`EpubHref::External`], the href of an entry that points nowhere: a reader
/// paints its title as text instead of offering a jump it cannot make.
fn grouping_entry(title: String, children: Vec<EpubTocEntry>) -> EpubTocEntry {
    EpubTocEntry {
        title,
        href: EpubHref::External(String::new()),
        children,
    }
}

/// Reads an EPUB 3 navigation document.
///
/// The contents live in the `nav` whose `epub:type` is `toc`. A document that
/// labels no `nav` that way keeps the entries of the first one it has.
fn read_nav(
    xml: &str,
    base_dir: &str,
    spine_hrefs: &[String],
) -> Result<Vec<EpubTocEntry>, EbookError> {
    let entries = nav_entries(xml, base_dir, spine_hrefs, Some(TOC_NAV))?;
    if entries.is_empty() {
        return nav_entries(xml, base_dir, spine_hrefs, None);
    }
    Ok(entries)
}

/// The entries of the first `nav` that declares the purpose `nav_type`, or of
/// the first `nav` of any purpose when `nav_type` is `None`.
fn nav_entries(
    xml: &str,
    base_dir: &str,
    spine_hrefs: &[String],
    nav_type: Option<&str>,
) -> Result<Vec<EpubTocEntry>, EbookError> {
    let mut walk = NavWalk {
        base_dir,
        spine_hrefs,
        nav_type,
        lists: Vec::new(),
        items: Vec::new(),
        anchor: None,
        chosen: false,
        collecting: false,
        entries: Vec::new(),
    };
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
                walk.start(&element)?;
            }
            Event::End(element) => {
                depth = depth.saturating_sub(1);
                walk.end(element.local_name().into_inner());
            }
            Event::Text(text) => walk.text(text.as_ref()),
            Event::CData(data) => walk.text(data.as_ref()),
            Event::GeneralRef(reference) => walk.reference(&reference),
            Event::Eof if depth > 0 => {
                return Err(truncated("the navigation document", depth));
            }
            Event::Eof => return Ok(walk.entries),
            _ => {}
        }
    }
}

/// The parse state of one EPUB 3 navigation document.
struct NavWalk<'a> {
    /// The directory the document lives in.
    base_dir: &'a str,
    /// The resolved href of every spine item.
    spine_hrefs: &'a [String],
    /// The purpose the chosen `nav` must declare, or `None` for any purpose.
    nav_type: Option<&'a str>,
    /// The entry lists being built, outermost first.
    lists: Vec<Vec<EpubTocEntry>>,
    /// The `<li>`s being read, outermost first.
    items: Vec<Item>,
    /// The `a` being read.
    anchor: Option<Anchor>,
    /// Whether a `nav` has been chosen, so the ones after it are skipped.
    chosen: bool,
    /// Whether the chosen `nav` is open, so its entries are collected.
    collecting: bool,
    /// The entries of the outermost list the chosen `nav` opened.
    entries: Vec<EpubTocEntry>,
}

/// The `a` being read: the entry it becomes, and how deep its markup runs.
struct Anchor {
    /// The `href` the element declares.
    href: String,
    /// The text collected from inside the element.
    title: String,
    /// How many elements are open inside the element.
    depth: usize,
}

/// An `<li>` being read: the heading it may carry besides its links.
#[derive(Default)]
struct Item {
    /// The text of the item's own heading, before any nested list.
    title: String,
    /// Whether an entry already stands for this item: one its `<a>` added, or
    /// the heading's own.
    entered: bool,
}

impl NavWalk<'_> {
    fn start(&mut self, element: &BytesStart<'_>) -> Result<(), EbookError> {
        if let Some(anchor) = &mut self.anchor {
            anchor.depth += 1;
            return Ok(());
        }
        let name = element.local_name().into_inner();
        if name == "nav" {
            return self.open_nav(element);
        }
        if self.collecting {
            self.open_entry_element(name, element)?;
        }
        Ok(())
    }

    /// Chooses the `nav` whose lists become the table of contents.
    fn open_nav(&mut self, element: &BytesStart<'_>) -> Result<(), EbookError> {
        if self.chosen || !self.nav_declares_contents(element)? {
            return Ok(());
        }
        self.chosen = true;
        self.collecting = true;
        Ok(())
    }

    /// Whether the `nav` opening here declares the purpose this walk wants.
    fn nav_declares_contents(&self, element: &BytesStart<'_>) -> Result<bool, EbookError> {
        let declared = attribute(element, NAV_TYPE)?;
        Ok(match (self.nav_type, declared) {
            (None, _) => true,
            (Some(wanted), Some(declared)) => {
                declared.split_whitespace().any(|purpose| purpose == wanted)
            }
            (Some(_), None) => false,
        })
    }

    /// Opens the element `name` of a navigation list: a list, or an entry.
    fn open_entry_element(
        &mut self,
        name: &str,
        element: &BytesStart<'_>,
    ) -> Result<(), EbookError> {
        match name {
            "ol" | "ul" => {
                self.push_heading();
                self.lists.push(Vec::new());
            }
            "li" => self.items.push(Item::default()),
            "a" => {
                self.anchor = Some(Anchor {
                    href: attribute(element, "href")?.unwrap_or_default(),
                    title: String::new(),
                    depth: 0,
                });
            }
            _ => {}
        }
        Ok(())
    }

    fn end(&mut self, name: &str) {
        if self.anchor.is_some() {
            self.close_anchor(name);
            return;
        }
        if !self.collecting {
            return;
        }
        match name {
            "ol" | "ul" => self.close_list(),
            "li" => self.close_item(),
            "nav" => self.collecting = false,
            _ => {}
        }
    }

    /// Closes an element inside the `a` being read, adding the entry when it
    /// was the `a` itself.
    fn close_anchor(&mut self, name: &str) {
        let Some(anchor) = &mut self.anchor else {
            return;
        };
        if anchor.depth > 0 {
            anchor.depth -= 1;
            return;
        }
        if name == "a" {
            self.push_anchor();
        }
    }

    /// Adds the entry the `a` that just closed declared to the list being
    /// built. An `a` without a target names no entry: its title becomes the
    /// title of the item around it, so the item still stands for the entries
    /// nested under it.
    fn push_anchor(&mut self) {
        let Some(anchor) = self.anchor.take() else {
            return;
        };
        let href = anchor.href.trim();
        if href.is_empty() {
            if let Some(item) = self.items.last_mut().filter(|item| !item.entered) {
                item.title.push_str(&anchor.title);
            }
            return;
        }
        if let Some(item) = self.items.last_mut() {
            item.entered = true;
        }
        let Some(list) = self.lists.last_mut() else {
            return;
        };
        list.push(EpubTocEntry {
            title: collapse(&anchor.title).trim().to_owned(),
            href: resolve_href(href, self.base_dir, None, self.spine_hrefs),
            children: Vec::new(),
        });
    }

    /// Adds the entry the heading of the `<li>` being read contributes, when
    /// nothing else stands for the item yet.
    ///
    /// A contents heading that names no target still keeps an entry, so the
    /// entries nested under it stay nested under it instead of joining the entry
    /// before it or rising to the top of the contents.
    fn push_heading(&mut self) {
        let Some(item) = self.items.last_mut() else {
            return;
        };
        if item.entered {
            return;
        }
        let title = collapse(&item.title).trim().to_owned();
        if title.is_empty() {
            return;
        }
        item.entered = true;
        item.title.clear();
        if let Some(list) = self.lists.last_mut() {
            list.push(grouping_entry(title, Vec::new()));
        }
    }

    /// Closes the `<li>` the innermost item was opened for, listing a heading
    /// that never nested a list under it.
    fn close_item(&mut self) {
        self.push_heading();
        self.items.pop();
    }

    /// Closes a list, nesting its entries under the entry just added to the
    /// list around it, or keeping them when it is the outermost one.
    fn close_list(&mut self) {
        let Some(entries) = self.lists.pop() else {
            return;
        };
        if entries.is_empty() {
            return;
        }
        if let Some(entry) = self.lists.last_mut().and_then(|list| list.last_mut()) {
            entry.children = entries;
        } else if self.entries.is_empty() {
            self.entries = entries;
        }
    }

    fn text(&mut self, content: &str) {
        if let Some(anchor) = &mut self.anchor {
            anchor.title.push_str(content);
            return;
        }
        if let Some(item) = self.items.last_mut().filter(|item| !item.entered) {
            item.title.push_str(content);
        }
    }

    /// Adds the text a character or entity reference stands for, wherever the
    /// text around it goes: the `a` being read, or the heading of the item.
    fn reference(&mut self, reference: &BytesRef<'_>) {
        self.text(&resolve_reference(reference));
    }
}

/// Reads an EPUB 2 NCX file: the `navPoint`s nested in its `navMap`.
fn read_ncx(
    xml: &str,
    base_dir: &str,
    spine_hrefs: &[String],
) -> Result<Vec<EpubTocEntry>, EbookError> {
    let mut walk = NcxWalk {
        base_dir,
        spine_hrefs,
        open: Vec::new(),
        label: None,
        entries: Vec::new(),
    };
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
                walk.start(&element)?;
            }
            Event::End(element) => {
                depth = depth.saturating_sub(1);
                walk.end(element.local_name().into_inner());
            }
            Event::Text(text) => walk.text(text.as_ref()),
            Event::CData(data) => walk.text(data.as_ref()),
            Event::GeneralRef(reference) => walk.reference(&reference),
            Event::Eof if depth > 0 => {
                return Err(truncated("the NCX file", depth));
            }
            Event::Eof => return Ok(walk.entries),
            _ => {}
        }
    }
}

/// The parse state of one NCX file.
struct NcxWalk<'a> {
    /// The directory the file lives in.
    base_dir: &'a str,
    /// The resolved href of every spine item.
    spine_hrefs: &'a [String],
    /// The `navPoint`s being read, outermost first.
    open: Vec<Pending>,
    /// The text of the `text` element being read.
    label: Option<String>,
    /// The entries of the outermost `navPoint`.
    entries: Vec<EpubTocEntry>,
}

/// A `navPoint` that has not closed yet.
#[derive(Default)]
struct Pending {
    /// The text of the point's `navLabel`.
    title: String,
    /// The `src` of the point's `content` element.
    src: Option<String>,
    /// The points nested inside this one.
    children: Vec<EpubTocEntry>,
}

impl NcxWalk<'_> {
    fn start(&mut self, element: &BytesStart<'_>) -> Result<(), EbookError> {
        match element.local_name().into_inner() {
            "navPoint" => self.open.push(Pending::default()),
            "text" if self.label.is_none() && !self.open.is_empty() => {
                self.label = Some(String::new());
            }
            "content" if !self.open.is_empty() => {
                let src = attribute(element, "src")?;
                if let Some(pending) = self.open.last_mut() {
                    pending.src = src;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn end(&mut self, name: &str) {
        match name {
            "text" => self.close_label(),
            "navPoint" => self.close_point(),
            _ => {}
        }
    }

    /// Stores the text the `navLabel` that just closed held.
    fn close_label(&mut self) {
        let Some(label) = self.label.take() else {
            return;
        };
        if let Some(pending) = self.open.last_mut() {
            collapse(&label).trim().clone_into(&mut pending.title);
        }
    }

    /// Adds the entry the `navPoint` that just closed declares to the point
    /// around it. A point that carries a label and no target still keeps an
    /// entry, so the points nested under it stay nested; one with neither hands
    /// them to the point around it.
    fn close_point(&mut self) {
        let Some(pending) = self.open.pop() else {
            return;
        };
        let href = pending
            .src
            .as_deref()
            .map(str::trim)
            .filter(|src| !src.is_empty())
            .map(|src| resolve_href(src, self.base_dir, None, self.spine_hrefs));
        match href {
            Some(href) => self.push_entry(EpubTocEntry {
                title: pending.title,
                href,
                children: pending.children,
            }),
            None if pending.title.is_empty() => {
                for entry in pending.children {
                    self.push_entry(entry);
                }
            }
            None => self.push_entry(grouping_entry(pending.title, pending.children)),
        }
    }

    /// Adds `entry` to the point around it, or to the result when it is the
    /// outermost one.
    fn push_entry(&mut self, entry: EpubTocEntry) {
        match self.open.last_mut() {
            Some(pending) => pending.children.push(entry),
            None => self.entries.push(entry),
        }
    }

    fn text(&mut self, content: &str) {
        if let Some(label) = &mut self.label {
            label.push_str(content);
        }
    }

    fn reference(&mut self, reference: &BytesRef<'_>) {
        if self.label.is_none() {
            return;
        }
        self.text(&resolve_reference(reference));
    }
}
