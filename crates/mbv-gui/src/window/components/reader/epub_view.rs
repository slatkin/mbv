//! `EpubNode` to `rsx!` (design D5 of `add-opds-ebook-reader`): every node of a
//! chapter's sanitized tree paints as the element it names, so no markup the
//! parser dropped can come back through the renderer.
//!
//! An internal link calls the reader's jump handler instead of leaning on the
//! document's own navigation, which Blitz never performs. An external link
//! paints as text that carries its target, because a reader that cannot leave
//! the window must not pretend it will.

use dioxus_native::prelude::*;
use mbv_ebook::{EpubHref, EpubNode, EpubTableRow, InlineKind, TextAlign};

use crate::book::resource_url;

/// A jump an internal link asks the reader to make: the chapter in the reading
/// order, and the `id` inside it the link names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct EpubJump {
    /// The index of the target document in the spine.
    pub(super) spine_idx: usize,
    /// The `id` the link jumps to, when it names one: the anchor the reader
    /// lands on once Blitz offers a way to scroll to a node (task 8.2b).
    pub(super) fragment: Option<String>,
}

/// A whole chapter's nodes, each painting in the order the document wrote it.
pub(super) fn chapter(
    session_id: u64,
    nodes: &[EpubNode],
    on_jump: EventHandler<EpubJump>,
) -> Element {
    rsx! {
        for node in nodes {
            {node_element(session_id, node, on_jump)}
        }
    }
}

/// The nodes of one container, in order.
fn children(session_id: u64, nodes: &[EpubNode], on_jump: EventHandler<EpubJump>) -> Element {
    rsx! {
        for node in nodes {
            {node_element(session_id, node, on_jump)}
        }
    }
}

/// One node as the element it names.
fn node_element(session_id: u64, node: &EpubNode, on_jump: EventHandler<EpubJump>) -> Element {
    match node {
        EpubNode::Text(text) => rsx! { "{text}" },
        EpubNode::Heading {
            level,
            id,
            children: inner,
        } => heading(*level, id.as_deref(), children(session_id, inner, on_jump)),
        EpubNode::Paragraph {
            id,
            align,
            children: inner,
        } => rsx! {
            p {
                id: id.clone(),
                style: align_style(*align),
                {children(session_id, inner, on_jump)}
            }
        },
        EpubNode::Block {
            id,
            children: inner,
        } => rsx! {
            div {
                id: id.clone(),
                {children(session_id, inner, on_jump)}
            }
        },
        EpubNode::BlockQuote {
            id,
            children: inner,
        } => rsx! {
            blockquote {
                id: id.clone(),
                {children(session_id, inner, on_jump)}
            }
        },
        EpubNode::Pre { id, text } => rsx! {
            pre {
                id: id.clone(),
                "{text}"
            }
        },
        EpubNode::Code { text } => rsx! {
            code { "{text}" }
        },
        EpubNode::List { ordered, id, items } => {
            list(*ordered, id.as_deref(), session_id, items, on_jump)
        }
        EpubNode::Inline {
            kind,
            id,
            children: inner,
        } => inline(*kind, id.as_deref(), children(session_id, inner, on_jump)),
        EpubNode::Link {
            href,
            id,
            children: inner,
        } => link(
            href,
            id.as_deref(),
            children(session_id, inner, on_jump),
            on_jump,
        ),
        EpubNode::Image {
            src_zip_path,
            alt,
            id,
        } => rsx! {
            img {
                id: id.clone(),
                src: resource_url(session_id, src_zip_path),
                alt: alt.clone(),
            }
        },
        EpubNode::Table { id, rows } => rsx! {
            table {
                id: id.clone(),
                tbody {
                    for row in rows {
                        {table_row(session_id, row, on_jump)}
                    }
                }
            }
        },
        EpubNode::LineBreak => rsx! { br {} },
        EpubNode::HorizontalRule => rsx! { hr {} },
    }
}

/// A heading, in the element its level names.
fn heading(level: u8, id: Option<&str>, inner: Element) -> Element {
    let id = id.map(str::to_owned);
    match level {
        1 => rsx! { h1 { id: id.clone(), {inner} } },
        2 => rsx! { h2 { id: id.clone(), {inner} } },
        3 => rsx! { h3 { id: id.clone(), {inner} } },
        4 => rsx! { h4 { id: id.clone(), {inner} } },
        5 => rsx! { h5 { id: id.clone(), {inner} } },
        _ => rsx! { h6 { id: id.clone(), {inner} } },
    }
}

/// A list, ordered or not, with one item per node list.
fn list(
    ordered: bool,
    id: Option<&str>,
    session_id: u64,
    items: &[Vec<EpubNode>],
    on_jump: EventHandler<EpubJump>,
) -> Element {
    let id = id.map(str::to_owned);
    if ordered {
        rsx! {
            ol {
                id: id.clone(),
                for item in items {
                    li { {children(session_id, item, on_jump)} }
                }
            }
        }
    } else {
        rsx! {
            ul {
                id: id.clone(),
                for item in items {
                    li { {children(session_id, item, on_jump)} }
                }
            }
        }
    }
}

/// One table row, one cell per column.
fn table_row(session_id: u64, row: &EpubTableRow, on_jump: EventHandler<EpubJump>) -> Element {
    rsx! {
        tr {
            for cell in &row.cells {
                td { {children(session_id, cell, on_jump)} }
            }
        }
    }
}

/// An inline run in the element its emphasis names.
fn inline(kind: InlineKind, id: Option<&str>, inner: Element) -> Element {
    let id = id.map(str::to_owned);
    match kind {
        InlineKind::Emphasis => rsx! { em { id: id.clone(), {inner} } },
        InlineKind::Strong => rsx! { strong { id: id.clone(), {inner} } },
        InlineKind::Superscript => rsx! { sup { id: id.clone(), {inner} } },
        InlineKind::Subscript => rsx! { sub { id: id.clone(), {inner} } },
        InlineKind::Underline => rsx! { u { id: id.clone(), {inner} } },
        InlineKind::Strikethrough => rsx! { s { id: id.clone(), {inner} } },
        InlineKind::Span => rsx! { span { id: id.clone(), {inner} } },
    }
}

/// A link: an internal one calls the reader's jump, an external one paints the
/// text it wraps and the target it cannot reach.
fn link(
    href: &EpubHref,
    id: Option<&str>,
    inner: Element,
    on_jump: EventHandler<EpubJump>,
) -> Element {
    let id = id.map(str::to_owned);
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
                    {inner}
                }
            }
        }
        EpubHref::External(url) => rsx! {
            span {
                id: id.clone(),
                class: "reader-link-external",
                "data-reader-external": "{url}",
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
