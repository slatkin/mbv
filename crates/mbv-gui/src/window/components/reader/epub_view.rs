//! `EpubNode` to `rsx!` (design D5 of `add-opds-ebook-reader`): every node of a
//! chapter's sanitized tree paints as the element it names, so no markup the
//! parser dropped can come back through the renderer.
//!
//! An internal link calls the reader's jump handler instead of leaning on the
//! document's own navigation, which Blitz never performs. An external link
//! paints as text that carries its target, because a reader that cannot leave
//! the window must not pretend it will.
//!
//! An element that carries an `id` also carries the attributes the reader's
//! landing spreads here, while a jump is landing on that `id` (`landing.rs`,
//! review fix for PR #1166).

use dioxus_native::prelude::*;
use mbv_ebook::{EpubHref, EpubNode, EpubTableRow, InlineKind, TextAlign};

use super::landing::Landing;
use crate::book::resource_url;

/// A jump an internal link asks the reader to make: the chapter in the reading
/// order, and the `id` inside it the link names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct EpubJump {
    /// The index of the target document in the spine.
    pub(super) spine_idx: usize,
    /// The `id` inside that document the link names, which the reader lands on
    /// (review fix for PR #1166).
    pub(super) fragment: Option<String>,
}

/// A run of nodes, each painting in the order the document wrote it: a whole
/// chapter and the contents of one container are the same run.
pub(super) fn chapter(
    session_id: u64,
    nodes: &[EpubNode],
    on_jump: EventHandler<EpubJump>,
    landing: Option<&Landing>,
) -> Element {
    rsx! {
        for node in nodes {
            {node_element(session_id, node, on_jump, landing)}
        }
    }
}

/// Whether `nodes` paint a node carrying `id` (review fix for PR #1166): a jump to
/// an `id` the chapter does not paint lands at the chapter's first line instead.
#[must_use]
pub(super) fn carries(nodes: &[EpubNode], id: &str) -> bool {
    nodes.iter().any(|node| {
        painted_id(node) == Some(id)
            || match node {
                EpubNode::Heading { children, .. }
                | EpubNode::Paragraph { children, .. }
                | EpubNode::Block { children, .. }
                | EpubNode::BlockQuote { children, .. }
                | EpubNode::Inline { children, .. }
                | EpubNode::Link { children, .. } => carries(children, id),
                EpubNode::List { items, .. } => items.iter().any(|item| carries(item, id)),
                EpubNode::Table { rows, .. } => rows
                    .iter()
                    .any(|row| row.cells.iter().any(|cell| carries(cell, id))),
                EpubNode::Text(_)
                | EpubNode::Pre { .. }
                | EpubNode::Code { .. }
                | EpubNode::Image { .. }
                | EpubNode::LineBreak
                | EpubNode::HorizontalRule => false,
            }
    })
}

/// The `id` element `node` paints, when it paints one.
fn painted_id(node: &EpubNode) -> Option<&str> {
    match node {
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

/// The attributes the element carrying `id` spreads (review fix for PR #1166): the
/// node a pending jump names records and measures its own box, and every other
/// node spreads nothing.
fn landing_attrs(landing: Option<&Landing>, id: Option<&str>) -> Vec<Attribute> {
    landing.map_or_else(Vec::new, |landing| landing.attributes(id))
}

/// One node as the element it names.
fn node_element(
    session_id: u64,
    node: &EpubNode,
    on_jump: EventHandler<EpubJump>,
    landing: Option<&Landing>,
) -> Element {
    match node {
        EpubNode::Text(text) => rsx! { "{text}" },
        EpubNode::Heading {
            level,
            id,
            align,
            children: inner,
        } => heading(
            *level,
            id.as_deref(),
            *align,
            inner,
            session_id,
            on_jump,
            landing,
        ),
        EpubNode::Paragraph {
            id,
            align,
            children: inner,
        } => rsx! {
            p {
                id: id.clone(),
                style: align_style(*align),
                ..landing_attrs(landing, id.as_deref()),
                {chapter(session_id, inner, on_jump, landing)}
            }
        },
        EpubNode::Block {
            id,
            children: inner,
        } => rsx! {
            div {
                id: id.clone(),
                ..landing_attrs(landing, id.as_deref()),
                {chapter(session_id, inner, on_jump, landing)}
            }
        },
        EpubNode::BlockQuote {
            id,
            children: inner,
        } => rsx! {
            blockquote {
                id: id.clone(),
                ..landing_attrs(landing, id.as_deref()),
                {chapter(session_id, inner, on_jump, landing)}
            }
        },
        EpubNode::Pre { id, text } => rsx! {
            pre {
                id: id.clone(),
                ..landing_attrs(landing, id.as_deref()),
                "{text}"
            }
        },
        EpubNode::Code { text } => rsx! {
            code { "{text}" }
        },
        EpubNode::List { ordered, id, items } => {
            list(*ordered, id.as_deref(), session_id, items, on_jump, landing)
        }
        EpubNode::Inline {
            kind,
            id,
            children: inner,
        } => inline(*kind, id.as_deref(), inner, session_id, on_jump, landing),
        EpubNode::Link {
            href,
            id,
            children: inner,
        } => link(href, id.as_deref(), session_id, inner, on_jump, landing),
        EpubNode::Image {
            src_zip_path,
            alt,
            id,
        } => rsx! {
            img {
                id: id.clone(),
                src: resource_url(session_id, src_zip_path),
                alt: alt.clone(),
                ..landing_attrs(landing, id.as_deref()),
            }
        },
        EpubNode::Table { id, rows } => rsx! {
            table {
                id: id.clone(),
                ..landing_attrs(landing, id.as_deref()),
                tbody {
                    for row in rows {
                        {table_row(session_id, row, on_jump, landing)}
                    }
                }
            }
        },
        EpubNode::LineBreak => rsx! { br {} },
        EpubNode::HorizontalRule => rsx! { hr {} },
    }
}

/// A heading, in the element its level names.
fn heading(
    level: u8,
    id: Option<&str>,
    align: TextAlign,
    inner: &[EpubNode],
    session_id: u64,
    on_jump: EventHandler<EpubJump>,
    landing: Option<&Landing>,
) -> Element {
    let id = id.map(str::to_owned);
    let attrs = landing_attrs(landing, id.as_deref());
    let style = align_style(align);
    let body = chapter(session_id, inner, on_jump, landing);
    match level {
        1 => rsx! { h1 { id: id.clone(), style, ..attrs, {body} } },
        2 => rsx! { h2 { id: id.clone(), style, ..attrs, {body} } },
        3 => rsx! { h3 { id: id.clone(), style, ..attrs, {body} } },
        4 => rsx! { h4 { id: id.clone(), style, ..attrs, {body} } },
        5 => rsx! { h5 { id: id.clone(), style, ..attrs, {body} } },
        _ => rsx! { h6 { id: id.clone(), style, ..attrs, {body} } },
    }
}

/// A list, ordered or not, with one item per node list.
fn list(
    ordered: bool,
    id: Option<&str>,
    session_id: u64,
    items: &[Vec<EpubNode>],
    on_jump: EventHandler<EpubJump>,
    landing: Option<&Landing>,
) -> Element {
    let id = id.map(str::to_owned);
    let attrs = landing_attrs(landing, id.as_deref());
    if ordered {
        rsx! {
            ol {
                id: id.clone(),
                ..attrs,
                for item in items {
                    li { {chapter(session_id, item, on_jump, landing)} }
                }
            }
        }
    } else {
        rsx! {
            ul {
                id: id.clone(),
                ..attrs,
                for item in items {
                    li { {chapter(session_id, item, on_jump, landing)} }
                }
            }
        }
    }
}

/// One table row, one cell per column.
fn table_row(
    session_id: u64,
    row: &EpubTableRow,
    on_jump: EventHandler<EpubJump>,
    landing: Option<&Landing>,
) -> Element {
    rsx! {
        tr {
            for cell in &row.cells {
                td { {chapter(session_id, cell, on_jump, landing)} }
            }
        }
    }
}

/// An inline run in the element its emphasis names.
fn inline(
    kind: InlineKind,
    id: Option<&str>,
    inner: &[EpubNode],
    session_id: u64,
    on_jump: EventHandler<EpubJump>,
    landing: Option<&Landing>,
) -> Element {
    let id = id.map(str::to_owned);
    let attrs = landing_attrs(landing, id.as_deref());
    let inner = chapter(session_id, inner, on_jump, landing);
    match kind {
        InlineKind::Emphasis => rsx! { em { id: id.clone(), ..attrs, {inner} } },
        InlineKind::Strong => rsx! { strong { id: id.clone(), ..attrs, {inner} } },
        InlineKind::Superscript => rsx! { sup { id: id.clone(), ..attrs, {inner} } },
        InlineKind::Subscript => rsx! { sub { id: id.clone(), ..attrs, {inner} } },
        InlineKind::Underline => rsx! { u { id: id.clone(), ..attrs, {inner} } },
        InlineKind::Strikethrough => rsx! { s { id: id.clone(), ..attrs, {inner} } },
        InlineKind::Span => rsx! { span { id: id.clone(), ..attrs, {inner} } },
    }
}

/// A link: an internal one calls the reader's jump, an external one paints the
/// text it wraps and the target it cannot reach.
fn link(
    href: &EpubHref,
    id: Option<&str>,
    session_id: u64,
    inner: &[EpubNode],
    on_jump: EventHandler<EpubJump>,
    landing: Option<&Landing>,
) -> Element {
    let id = id.map(str::to_owned);
    let attrs = landing_attrs(landing, id.as_deref());
    let inner = chapter(session_id, inner, on_jump, landing);
    match href {
        EpubHref::Internal {
            spine_idx,
            fragment,
        } => {
            let jump = EpubJump {
                spine_idx: *spine_idx,
                fragment: fragment.clone(),
            };
            rsx! {
                a {
                    id: id.clone(),
                    class: "reader-link",
                    "data-reader-link": "",
                    onclick: move |_| on_jump.call(jump.clone()),
                    ..attrs,
                    {inner}
                }
            }
        }
        EpubHref::External(url) => rsx! {
            span {
                id: id.clone(),
                class: "reader-link-external",
                "data-reader-external": "{url}",
                ..attrs,
                {inner}
            }
        },
    }
}

/// The `text-align` a paragraph's alignment asks for.
fn align_style(align: TextAlign) -> &'static str {
    match align {
        TextAlign::Left => "text-align: left;",
        TextAlign::Center => "text-align: center;",
        TextAlign::Right => "text-align: right;",
        TextAlign::Justify => "text-align: justify;",
    }
}
