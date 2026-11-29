//! The one line a library list paints in place of rows: the loading, failure,
//! or empty notice. Each section supplies its own words and the three facts.

use crate::bridge::frame::list::{GuiListNoticeFrame, GuiListNoticeKind};

/// The words one section paints for each notice.
pub(super) struct NoticeTexts {
    pub(super) loading: &'static str,
    pub(super) failed: &'static str,
    pub(super) empty: &'static str,
}

/// The notice over a list, or `None` when rows paint: the loading line while
/// the rows have not landed, else the failure line, else the empty line over a
/// landed list holding no row.
pub(super) fn list_notice(
    loading: bool,
    failed: bool,
    empty: bool,
    texts: &NoticeTexts,
) -> Option<GuiListNoticeFrame> {
    let (kind, text) = if loading {
        (GuiListNoticeKind::Loading, texts.loading)
    } else if failed {
        (GuiListNoticeKind::Failed, texts.failed)
    } else if empty {
        (GuiListNoticeKind::Empty, texts.empty)
    } else {
        return None;
    };
    Some(GuiListNoticeFrame {
        kind,
        text: text.to_owned(),
    })
}
