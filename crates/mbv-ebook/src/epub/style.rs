//! Safe semantic style extraction from EPUB stylesheets.
//!
//! Publishers frequently mark chapter headings, bold, italics, and alignment
//! through CSS classes (`<p class="CT">`, `<span class="ePub-I">`) rather than
//! semantic HTML tags (`<h2>`, `<em>`). Because Blitz never loads arbitrary
//! publisher stylesheets (which would break reader themes or leak layout), this
//! module extracts only a small whitelist of typographic intent — bold, italic,
//! underline, strikethrough, text alignment, and relative font scale — so the
//! sanitized [`EpubNode`](super::ast::EpubNode) tree preserves chapter headings
//! and inline emphasis cleanly.

use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::reader::Reader;

use crate::epub::ast::{EpubNode, InlineKind, TextAlign};
use crate::epub::{attribute, percent_decode, resolve_relative_path};

/// Maximum visible character count for a CSS-styled paragraph (for example
/// `<p class="CT">`) to be promoted to a heading: keeps chapter titles and
/// headings distinct without turning body prose into giant text.
const MAX_PROMOTED_HEADING_CHARS: usize = 200;

/// The minimum relative font scale (`em` / `rem` / `%`) that promotes a short
/// paragraph to a heading.
const HEADING_SCALE_H3: f32 = 1.25;
/// The relative font scale that promotes a short paragraph to a level-2 heading.
const HEADING_SCALE_H2: f32 = 1.45;
/// The relative font scale that promotes a short paragraph to a level-1 heading.
const HEADING_SCALE_H1: f32 = 1.8;

/// The safe typographic properties extracted from one CSS rule or inline style.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct ClassStyle {
    pub(super) bold: Option<bool>,
    pub(super) italic: Option<bool>,
    pub(super) underline: Option<bool>,
    pub(super) strikethrough: Option<bool>,
    pub(super) align: Option<TextAlign>,
    /// Font size relative to `1em` (`1.5` for `1.5em` or `150%`).
    pub(super) font_scale: Option<f32>,
}

impl ClassStyle {
    /// Whether this style records at least one property.
    fn has_any(self) -> bool {
        self.bold.is_some()
            || self.italic.is_some()
            || self.underline.is_some()
            || self.strikethrough.is_some()
            || self.align.is_some()
            || self.font_scale.is_some()
    }

    /// Overlays every property present in `other` onto `self`.
    fn merge(&mut self, other: Self) {
        if other.bold.is_some() {
            self.bold = other.bold;
        }
        if other.italic.is_some() {
            self.italic = other.italic;
        }
        if other.underline.is_some() {
            self.underline = other.underline;
        }
        if other.strikethrough.is_some() {
            self.strikethrough = other.strikethrough;
        }
        if other.align.is_some() {
            self.align = other.align;
        }
        if other.font_scale.is_some() {
            self.font_scale = other.font_scale;
        }
    }

    /// The heading level this style's relative font scale implies, or `None`
    /// when the scale is normal body size.
    #[must_use]
    pub(super) fn heading_level(self) -> Option<u8> {
        let scale = self.font_scale?;
        if scale >= HEADING_SCALE_H1 {
            Some(1)
        } else if scale >= HEADING_SCALE_H2 {
            Some(2)
        } else if scale >= HEADING_SCALE_H3 {
            Some(3)
        } else {
            None
        }
    }
}

/// A selector key: an optional lowercase element name and a class name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct StyleKey {
    tag: Option<String>,
    class: String,
}

/// Safe typographic styles extracted from a chapter's linked and inline CSS.
#[derive(Debug, Clone, Default)]
pub(super) struct ChapterStyles {
    rules: HashMap<StyleKey, ClassStyle>,
}

impl ChapterStyles {
    /// Parses simple class rules from `css` and merges them into this map.
    pub(super) fn parse_css(&mut self, css: &str) {
        let stripped = strip_comments(css);
        let bytes = stripped.as_bytes();
        let mut cursor = 0;
        while cursor < bytes.len() {
            skip_whitespace(bytes, &mut cursor);
            if cursor >= bytes.len() {
                break;
            }
            if bytes[cursor] == b'@' {
                skip_at_rule(bytes, &mut cursor);
                continue;
            }
            let selector_start = cursor;
            while cursor < bytes.len() && bytes[cursor] != b'{' && bytes[cursor] != b'}' {
                cursor += 1;
            }
            if cursor >= bytes.len() {
                break;
            }
            if bytes[cursor] == b'}' {
                cursor += 1;
                continue;
            }
            let selectors = &stripped[selector_start..cursor];
            cursor += 1;
            let body_start = cursor;
            let mut depth = 1_usize;
            while cursor < bytes.len() && depth > 0 {
                match bytes[cursor] {
                    b'{' => depth += 1,
                    b'}' => depth -= 1,
                    _ => {}
                }
                cursor += 1;
            }
            let body_end = if depth == 0 { cursor - 1 } else { cursor };
            let style = parse_declarations(&stripped[body_start..body_end]);
            if !style.has_any() {
                continue;
            }
            for selector in selectors.split(',') {
                if let Some(key) = parse_class_selector(selector) {
                    self.rules.entry(key).or_default().merge(style);
                }
            }
        }
    }

    /// Resolves the merged style for an element named `tag` carrying optional
    /// `class` and inline `style` attributes.
    #[must_use]
    pub(super) fn resolve(
        &self,
        tag: &str,
        class_attr: Option<&str>,
        inline_style: Option<&str>,
    ) -> ClassStyle {
        let mut resolved = ClassStyle::default();
        if let Some(classes) = class_attr {
            let tag_lower = tag.to_ascii_lowercase();
            for class in classes.split_whitespace() {
                if let Some(rule) = self.rules.get(&StyleKey {
                    tag: None,
                    class: class.to_owned(),
                }) {
                    resolved.merge(*rule);
                }
                if let Some(rule) = self.rules.get(&StyleKey {
                    tag: Some(tag_lower.clone()),
                    class: class.to_owned(),
                }) {
                    resolved.merge(*rule);
                }
            }
        }
        if let Some(inline) = inline_style {
            resolved.merge(parse_declarations(inline));
        }
        resolved
    }
}

/// Extracts linked stylesheet paths (resolved against `chapter_zip_dir`) and
/// inline `<style>` bodies from one chapter XHTML document.
pub(super) fn extract_chapter_css_sources(
    xhtml: &str,
    chapter_zip_dir: &str,
) -> (Vec<String>, Vec<String>) {
    let mut linked = Vec::new();
    let mut inline = Vec::new();
    let mut reader = Reader::from_str(xhtml);
    reader.config_mut().expand_empty_elements = true;
    let mut in_style = false;
    let mut style_text = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let name = element.local_name().into_inner();
                if name.eq_ignore_ascii_case("link") {
                    if let Some(href) = stylesheet_href(&element, chapter_zip_dir) {
                        linked.push(href);
                    }
                } else if name.eq_ignore_ascii_case("style") {
                    in_style = true;
                    style_text.clear();
                } else if name.eq_ignore_ascii_case("body") {
                    break;
                }
            }
            Ok(Event::End(element)) => {
                if in_style
                    && element
                        .local_name()
                        .into_inner()
                        .eq_ignore_ascii_case("style")
                {
                    in_style = false;
                    if !style_text.trim().is_empty() {
                        inline.push(std::mem::take(&mut style_text));
                    }
                }
            }
            Ok(Event::Text(text)) if in_style => style_text.push_str(text.as_ref()),
            Ok(Event::CData(data)) if in_style => style_text.push_str(data.as_ref()),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    (linked, inline)
}

/// The resolved archive path of a `<link rel="stylesheet" href="...">` element.
fn stylesheet_href(
    element: &quick_xml::events::BytesStart<'_>,
    chapter_zip_dir: &str,
) -> Option<String> {
    let rel = attribute(element, "rel").ok()??;
    let is_stylesheet = rel
        .split_whitespace()
        .any(|token| token.eq_ignore_ascii_case("stylesheet"));
    if !is_stylesheet {
        return None;
    }
    let href = attribute(element, "href").ok()??;
    let href = href.trim();
    if href.is_empty() || super::is_absolute(href) {
        return None;
    }
    let resolved = resolve_relative_path(chapter_zip_dir, &percent_decode(href));
    (!resolved.is_empty()).then_some(resolved)
}

/// Parses a CSS declaration list (`prop: value; ...`) into [`ClassStyle`].
pub(super) fn parse_declarations(body: &str) -> ClassStyle {
    let mut style = ClassStyle::default();
    for declaration in body.split(';') {
        let Some((name, raw_value)) = declaration.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = strip_important(raw_value).trim().to_ascii_lowercase();
        if value.is_empty() {
            continue;
        }
        match name.as_str() {
            "font-weight" => style.bold = parse_font_weight(&value).or(style.bold),
            "font-style" => style.italic = parse_font_style(&value).or(style.italic),
            "text-decoration" | "text-decoration-line" => apply_text_decoration(&mut style, &value),
            "text-align" => style.align = parse_text_align(&value).or(style.align),
            "font-size" => style.font_scale = parse_font_scale(&value).or(style.font_scale),
            _ => {}
        }
    }
    style
}

/// Parses a simple `.class` or `tag.class` selector, rejecting combinators,
/// pseudo-classes, attribute selectors, and chained classes.
fn parse_class_selector(raw: &str) -> Option<StyleKey> {
    let selector = raw.trim();
    if selector.is_empty()
        || selector.contains(|character: char| {
            character.is_whitespace()
                || matches!(character, '>' | '+' | '~' | ':' | '[' | ']' | '*' | '#')
        })
    {
        return None;
    }
    let (tag, class) = selector.split_once('.')?;
    if class.is_empty() || class.contains('.') {
        return None;
    }
    let tag = (!tag.is_empty()).then(|| tag.to_ascii_lowercase());
    Some(StyleKey {
        tag,
        class: class.to_owned(),
    })
}

/// Removes `/* ... */` CSS comments.
fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("*/") {
            rest = &after[end + 2..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

/// Advances `cursor` past ASCII whitespace.
fn skip_whitespace(bytes: &[u8], cursor: &mut usize) {
    while *cursor < bytes.len() && bytes[*cursor].is_ascii_whitespace() {
        *cursor += 1;
    }
}

/// Advances `cursor` past one `@rule;` or `@rule { ... }` block.
fn skip_at_rule(bytes: &[u8], cursor: &mut usize) {
    while *cursor < bytes.len() {
        match bytes[*cursor] {
            b';' => {
                *cursor += 1;
                return;
            }
            b'{' => {
                *cursor += 1;
                let mut depth = 1_usize;
                while *cursor < bytes.len() && depth > 0 {
                    match bytes[*cursor] {
                        b'{' => depth += 1,
                        b'}' => depth -= 1,
                        _ => {}
                    }
                    *cursor += 1;
                }
                return;
            }
            _ => *cursor += 1,
        }
    }
}

/// Removes a trailing `!important` flag from a CSS declaration value.
fn strip_important(value: &str) -> &str {
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    if let Some(prefix_len) = lower.strip_suffix("important").and_then(|before| {
        let before = before.trim_end();
        before.strip_suffix('!').map(str::len)
    }) {
        &trimmed[..prefix_len]
    } else {
        trimmed
    }
}

fn parse_font_weight(value: &str) -> Option<bool> {
    match value {
        "bold" | "bolder" => Some(true),
        "normal" | "lighter" => Some(false),
        other => other.parse::<u16>().ok().map(|weight| weight >= 600),
    }
}

fn parse_font_style(value: &str) -> Option<bool> {
    match value {
        "italic" | "oblique" => Some(true),
        "normal" => Some(false),
        _ => None,
    }
}

fn apply_text_decoration(style: &mut ClassStyle, value: &str) {
    for token in value.split_whitespace() {
        match token {
            "none" => {
                style.underline = Some(false);
                style.strikethrough = Some(false);
            }
            "underline" => style.underline = Some(true),
            "line-through" => style.strikethrough = Some(true),
            _ => {}
        }
    }
}

fn parse_text_align(value: &str) -> Option<TextAlign> {
    match value {
        "center" => Some(TextAlign::Center),
        "right" | "end" => Some(TextAlign::Right),
        "justify" => Some(TextAlign::Justify),
        "left" | "start" => Some(TextAlign::Left),
        _ => None,
    }
}

fn parse_font_scale(value: &str) -> Option<f32> {
    match value {
        "large" => Some(1.2),
        "x-large" => Some(1.5),
        "xx-large" | "xxx-large" => Some(2.0),
        other => {
            if let Some(num) = other
                .strip_suffix("rem")
                .or_else(|| other.strip_suffix("em"))
            {
                num.trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|scale| scale.is_finite() && *scale > 0.0)
            } else if let Some(num) = other.strip_suffix('%') {
                num.trim()
                    .parse::<f32>()
                    .ok()
                    .map(|percent| percent / 100.0)
                    .filter(|scale| scale.is_finite() && *scale > 0.0)
            } else {
                None
            }
        }
    }
}

/// Builds a styled inline node for a `<span>` carrying safe CSS emphasis.
pub(super) fn styled_span(
    id: Option<String>,
    children: Vec<EpubNode>,
    style: ClassStyle,
) -> EpubNode {
    let mut kinds = emphasis_kinds(style);
    let Some(outer) = kinds.pop() else {
        return EpubNode::Inline {
            kind: InlineKind::Span,
            id,
            children,
        };
    };
    let mut wrapped = children;
    for kind in kinds {
        wrapped = vec![EpubNode::Inline {
            kind,
            id: None,
            children: wrapped,
        }];
    }
    EpubNode::Inline {
        kind: outer,
        id,
        children: wrapped,
    }
}

/// Wraps `children` in any safe CSS emphasis declared on a paragraph or heading.
pub(super) fn wrap_emphasis(mut children: Vec<EpubNode>, style: ClassStyle) -> Vec<EpubNode> {
    if children.is_empty() {
        return children;
    }
    for kind in emphasis_kinds(style) {
        children = vec![EpubNode::Inline {
            kind,
            id: None,
            children,
        }];
    }
    children
}

/// The inline emphasis kinds active in `style`.
fn emphasis_kinds(style: ClassStyle) -> Vec<InlineKind> {
    let mut kinds = Vec::new();
    if style.strikethrough == Some(true) {
        kinds.push(InlineKind::Strikethrough);
    }
    if style.underline == Some(true) {
        kinds.push(InlineKind::Underline);
    }
    if style.italic == Some(true) {
        kinds.push(InlineKind::Emphasis);
    }
    if style.bold == Some(true) {
        kinds.push(InlineKind::Strong);
    }
    kinds
}

/// Whether `nodes` hold non-empty text short enough to be promoted from a
/// CSS-scaled paragraph to a heading.
pub(super) fn is_heading_sized(nodes: &[EpubNode]) -> bool {
    let count = visible_text_len(nodes);
    count > 0 && count <= MAX_PROMOTED_HEADING_CHARS
}

/// The visible character count inside `nodes`.
fn visible_text_len(nodes: &[EpubNode]) -> usize {
    nodes
        .iter()
        .map(|node| match node {
            EpubNode::Text(text) | EpubNode::Pre { text, .. } | EpubNode::Code { text } => {
                text.chars().count()
            }
            EpubNode::Heading { children, .. }
            | EpubNode::Paragraph { children, .. }
            | EpubNode::Block { children, .. }
            | EpubNode::BlockQuote { children, .. }
            | EpubNode::Inline { children, .. }
            | EpubNode::Link { children, .. } => visible_text_len(children),
            EpubNode::List { items, .. } => items.iter().map(|item| visible_text_len(item)).sum(),
            EpubNode::Table { rows, .. } => rows
                .iter()
                .flat_map(|row| row.cells.iter())
                .map(|cell| visible_text_len(cell))
                .sum(),
            EpubNode::Image { .. } | EpubNode::LineBreak | EpubNode::HorizontalRule => 0,
        })
        .sum()
}
