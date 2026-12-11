//! The sealed list-source trait (design D2): what a list level hands the base.
//!
//! A source is the level's whole data — its list identity, its rows in paint
//! order, the capabilities it turns on, and where its acts go. The base reads
//! it as data and paints it; it never asks the level for markup. The trait is
//! sealed ([`super::private::Sealed`]), so only the levels inside `list` can be
//! a list.

use std::fmt::Debug;
use std::hash::Hash;

use crate::bridge::frame::list::{GuiListId, GuiListNoticeFrame};
use crate::window::components::list_drag::DragSourceSpec;

use super::{ListCaps, ListRow, ListSink, RowExtra, RowState};

/// One list level's data (design D2): the list instance, its rows, the
/// mechanics it paints, and its intent sink.
pub trait ListSource: super::private::Sealed + 'static {
    /// The level's stable row identity: `GuiRowKey` for a Library list,
    /// `QueueSlotId` for the Queue. The sink's row-key mapping names the core's
    /// row, and the pointer marker's row token is that mapped key.
    type Key: Clone + Eq + Hash + Debug + 'static;

    /// The level's own row cells.
    type Extra: RowExtra;

    /// The list instance's identity: the state key and the pointer marker's
    /// list token.
    fn id(&self) -> &GuiListId;

    /// The list's rows, in paint order.
    fn rows(&self) -> &[ListRow<Self::Key, Self::Extra>];

    /// The mechanics the level turns on (design D2, D3).
    fn caps(&self) -> ListCaps;

    /// Where the level's acts go (design D2, D7).
    fn sink(&self) -> ListSink<Self::Key>;

    /// The window's own facts about `row` (design D11): the selection, the
    /// marks, the active row, the stripe, the cursor, and the open state. The
    /// base paints them; a level that paints none keeps the empty facts.
    fn row_state(&self, _row: &ListRow<Self::Key, Self::Extra>) -> RowState {
        RowState::default()
    }

    /// Whether the base's rows-in-view report (design D7) carries `row`'s key:
    /// every row the window paints, by default. A level whose report narrows to
    /// a fact of its own states it here — the Workspace's sectioned bodies
    /// report only the section their state holds open (change
    /// `shows-hero-season-sections`), because only an open season's block
    /// paints an image and a closed season's header would fetch one for
    /// nothing.
    fn reports_row(&self, _row: &ListRow<Self::Key, Self::Extra>) -> bool {
        true
    }

    /// The one notice the list paints above its rows (design D3, D6), `None`
    /// while the list paints no line.
    fn notice(&self) -> Option<&GuiListNoticeFrame> {
        None
    }

    /// The row the level marks as the keyboard cursor, if it marks one (task 10
    /// correction): the base reveals that row from the layout whether or not the
    /// window paints it. No list but the Queue marks a cursor row.
    fn cursor(&self) -> Option<&Self::Key> {
        None
    }

    /// The row the level paints as picked, if it paints one: the base scrolls
    /// the list to it once when the pick changes, so a pick the core moved
    /// (a Search result opened in its library) shows without a manual scroll.
    fn pick(&self) -> Option<&Self::Key> {
        None
    }

    /// The level's drag source (design D3), `None` on a list whose rows arm no
    /// drag: what a plain primary press on one of its rows carries, what the
    /// drop means, and the level's own sender. Only the lists the design names
    /// return one — the Queue, the Library panel's main list, and the Workspace
    /// table — so no other list arms the window's drag.
    fn drag_source(&self) -> Option<DragSourceSpec> {
        None
    }

    /// Whether a drag over this list's rows picks them (LIST BASE's
    /// [`super::viewport::box_drag`]): the core's mark store takes the set, or
    /// the Queue's own `SetMarks`. The Snapcast screen says `false`, because its
    /// rows keep their marks in the screen's own state and it has no box — so a
    /// press there is always its row's move.
    fn drag_box(&self) -> bool {
        true
    }
}
