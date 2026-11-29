//! LIST BASE's notice line (design D3, D6): the load line, the failure line, or
//! the empty line one list paints above its rows. The list frame carries one
//! [`GuiListNoticeFrame`], and the base paints it in the one look every
//! destination uses, so the three kinds cannot drift between lists.
//!
//! The look is the Library list's: a 36 px line at the muted tone, with the
//! line's kind in `data-list-notice`.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListNoticeFrame, GuiListNoticeKind};

/// The notice line's height, in logical pixels. The level that sizes a card to
/// a list's content reads it (the Search results dropdown, task 6.4c).
pub(super) const NOTICE_HEIGHT_PX: f32 = 36.0;

/// The notice line's inline padding, in logical pixels.
const NOTICE_PADDING_PX: f32 = 16.0;

/// The notice line's font size, in CSS pixels.
const NOTICE_FONT_PX: f32 = 14.0;

/// One list's notice line.
pub(super) fn list_notice(notice: &GuiListNoticeFrame) -> Element {
    rsx! {
        div {
            class: "flex flex-none items-center",
            style: "height: {NOTICE_HEIGHT_PX}px; padding: 0 {NOTICE_PADDING_PX}px; font-size: {NOTICE_FONT_PX}px; color: var(--canvas-muted);",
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
