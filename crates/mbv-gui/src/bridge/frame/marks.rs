//! The marks section: every GUI list's multi-selection but the Queue's.
//!
//! A list's marks are the rows the user picked with a Ctrl press, a Shift
//! press, or a drag box ([`ListMarks`](crate::gui_core::GuiClientState)). The
//! ledger builds this section over the store, and the window paints a row the
//! section names with the marked fill. The Queue carries its own marks inside
//! its own frame section, because its bulk acts, its drag, and its footer read
//! them from the Surface state.
//!
//! The section is compared on every tick, so a press that moves a mark reaches
//! the window on the next tick with no mark of its own, and a row a refresh
//! dropped leaves the set without a second rule.

use crate::bridge::frame::list::{GuiListId, GuiRowKey};

/// One update of the marks: the lists that hold a mark, and the rows each one
/// names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuiMarksFrame {
    /// The marked lists in the order the store holds them, each with its marks
    /// in the order the user added them. A list with no mark is absent.
    pub lists: Vec<GuiListMarksFrame>,
}

/// One list's marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiListMarksFrame {
    /// The list instance the marks belong to.
    pub list: GuiListId,
    /// The marked rows, in addition order.
    pub marks: Vec<GuiRowKey>,
}

impl GuiMarksFrame {
    /// One list's marks, or an empty slice for a list that holds none.
    #[must_use]
    pub fn marks_of(&self, list: &GuiListId) -> &[GuiRowKey] {
        self.lists
            .iter()
            .find(|entry| entry.list == *list)
            .map_or(&[], |entry| entry.marks.as_slice())
    }
}
