//! LIST BASE's notice (design D3, D6): the load spinner, the failure line, or
//! the empty line of one list. The list frame carries one
//! [`GuiListNoticeFrame`], and the base paints it in the one look every
//! destination uses, so the three kinds cannot drift between lists.
//!
//! The failure and empty lines are a 36 px line above the rows at the muted
//! tone. A load is a spinner over the middle of the list: it takes no layout
//! space, so the rows do not move when it starts or ends. Both carry the kind in
//! `data-list-notice`.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListNoticeFrame, GuiListNoticeKind};
use crate::window::icons::LoaderCircle;
use crate::window::tokens::TypeRole;

/// The notice line's height, in logical pixels. The level that sizes a card to
/// a list's content reads it (the Search results dropdown, task 6.4c).
pub(super) const NOTICE_HEIGHT_PX: f32 = 36.0;

/// The notice line's inline padding, in logical pixels.
const NOTICE_PADDING_PX: f32 = 16.0;

/// The load spinner's edge, in logical pixels: the dialog wait's size.
const SPINNER_PX: u16 = 20;

/// One list's load spinner, centred over the list's rows. Its box is the
/// spinner's own, so the rows around it keep the pointer and the wheel.
pub(super) fn loading_overlay(notice: &GuiListNoticeFrame) -> Element {
    let offset = f32::from(SPINNER_PX) / 2.0;
    rsx! {
        div {
            style: "position: absolute; left: 50%; top: 50%; width: {SPINNER_PX}px; height: {SPINNER_PX}px; margin: -{offset}px 0 0 -{offset}px;",
            "data-list-notice": "{kind_name(notice.kind)}",
            "aria-label": "{notice.text}",
            LoaderCircle {
                size: SPINNER_PX,
                class: "animate-spin",
                color: "var(--canvas-muted)".to_owned(),
            }
        }
    }
}

/// One list's notice line: the body role in the muted tone.
pub(super) fn list_notice(notice: &GuiListNoticeFrame) -> Element {
    let style = format!(
        "height: {NOTICE_HEIGHT_PX}px; padding: 0 {NOTICE_PADDING_PX}px; {} color: var(--canvas-muted);",
        TypeRole::Body.css()
    );
    rsx! {
        div {
            class: "flex flex-none items-center",
            style: "{style}",
            "data-list-notice": "{kind_name(notice.kind)}",
            "{notice.text}"
        }
    }
}

/// The kind's word in the painted structure.
fn kind_name(kind: GuiListNoticeKind) -> &'static str {
    match kind {
        GuiListNoticeKind::Loading => "loading",
        GuiListNoticeKind::Failed => "failed",
        GuiListNoticeKind::Empty => "empty",
    }
}
