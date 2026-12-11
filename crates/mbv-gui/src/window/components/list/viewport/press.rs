//! LIST BASE's row press (design D3): what a press on a row of a source list
//! arms the window's drag with.
//!
//! The press is the one place a list starts a row move, and the list's own
//! selection decides it. A row arms a move when the tree provides the window's
//! session, the level declares itself a source
//! ([`ListSource::drag_source`](crate::window::components::list::ListSource)),
//! the row's role takes a press, the press is a plain primary one, and the row
//! is one the list already holds in its selection — its pick, or one of the
//! core's marks. A press on any other row is the drag box's
//! ([`super::box_drag`]), so a plain drag over unselected rows selects them
//! instead of moving one, and the row a click just picked is the one a drag
//! then carries. The carried rows, what the drag means, and the sender are the
//! level's ([`DragSourceSpec`]); the card the drag shows and the offset the user
//! grabbed the row at are the row's and the list's own facts, so no DOM read
//! answers them.
//!
//! A press arms the session; the window root captures the pointer at the motion
//! that crosses the threshold and drives every step after it
//! (`gui-native-drag-and-drop` design D2), so a source list that unmounts
//! mid-drag keeps its drag.

use dioxus_html::input_data::MouseButton;
use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListId, GuiRowKey, GuiRowThumbFrame};
use crate::window::components::gesture::DragPoint;
use crate::window::components::list::ListRow;
use crate::window::components::list::role_takes_press;
use crate::window::components::list_drag::resolve::{ListBox, RowBoxes};
use crate::window::components::list_drag::{
    DragPreview, DragSource, DragSourceSpec, ListDragSession,
};

/// Whether `press` is a plain primary press (design D3): the primary button, and
/// no Ctrl, Shift, or Meta held. Those three are the selection's own presses — a
/// toggle and a range — and never start a move.
fn plain_primary(press: &PointerEvent) -> bool {
    matches!(press.data.trigger_button(), Some(MouseButton::Primary))
        && !press
            .data
            .modifiers()
            .intersects(Modifiers::CONTROL | Modifiers::SHIFT | Modifiers::META)
}

/// The list's own facts a row press arms a drag with (design D3): the window's
/// session, the level's source, the list's identity, its measured box, its every
/// row's box, and the offset this paint laid out at. The shell builds one per
/// paint and hands it to every painted row.
#[derive(Clone)]
pub(super) struct PressFacts {
    /// The window's drag session, `None` in a tree that provides none.
    pub(super) session: Option<ListDragSession>,
    /// The level's source, `None` on a list whose rows arm no drag.
    pub(super) source: Option<DragSourceSpec>,
    /// The list the rows belong to.
    pub(super) list: GuiListId,
    /// The list's measured box, in the window's client pixels.
    pub(super) viewport: Signal<ListBox>,
    /// Every row's box in paint order, the table a press names its row's place
    /// in; `None` on a list whose row build passed no sink.
    pub(super) boxes: Option<RowBoxes>,
    /// The scroll offset this paint laid out at.
    pub(super) scroll_top: f32,
}

/// One painted row's drag press (design D3): the row a plain primary press
/// carries, the card it shows from its own cells, and the facts the grab offset
/// is built from.
pub(super) struct RowPress {
    /// The window's one drag session.
    session: ListDragSession,
    /// The level's source: what the press carries and where the drop goes.
    source: DragSourceSpec,
    /// The list the row belongs to.
    list: GuiListId,
    /// The row the press carries.
    pressed: GuiRowKey,
    /// The row's art thumb, which its card shows.
    art: Option<GuiRowThumbFrame>,
    /// The row's title, which its card shows.
    title: String,
    /// The row's subtitle, which its card shows when it carries one.
    subtitle: Option<String>,
    /// The row is one the list already holds in its selection — its pick, or one
    /// of the core's marks — so a press on it moves it instead of drawing the
    /// drag box.
    selected: bool,
    /// The list's measured box.
    viewport: Signal<ListBox>,
    /// The row's top edge, in the list content's y.
    top: f32,
    /// The scroll offset this paint laid out at.
    scroll_top: f32,
}

impl RowPress {
    /// One painted row's press (design D3), `None` unless the tree provides the
    /// session, the level is a source, the row's role takes a press, and the row
    /// carries a box in the list's table.
    pub(super) fn of<Key, Extra>(
        facts: &PressFacts,
        row: &ListRow<Key, Extra>,
        key: GuiRowKey,
        selected: bool,
    ) -> Option<Self> {
        if !role_takes_press(row.role) {
            return None;
        }
        let session = facts.session.clone()?;
        let source = facts.source.clone()?;
        let top = facts
            .boxes
            .as_ref()?
            .iter()
            .find(|box_row| box_row.key == key)?
            .top;
        Some(Self {
            session,
            source,
            list: facts.list.clone(),
            pressed: key,
            art: row.art.clone(),
            title: row.cells.title.clone(),
            subtitle: row.cells.subtitle.clone(),
            selected,
            viewport: facts.viewport,
            top,
            scroll_top: facts.scroll_top,
        })
    }

    /// Arm the window's drag for this row at the press (design D3, D8): a plain
    /// primary press starts one only on a row the list already holds in its
    /// selection, so the drag box keeps every other press — a drag over
    /// unselected rows selects them, and the row a click picked is the one a drag
    /// carries. A press on a row the level's rule carries nothing from arms
    /// nothing either — the Library's Upcoming row, which offers no Enqueue.
    pub(super) fn arm(&self, press: &PointerEvent) {
        if !self.selected || !plain_primary(press) {
            return;
        }
        let rows = self.source.rows(self.pressed.clone());
        if rows.is_empty() {
            return;
        }
        let at = DragPoint::from_event(press);
        let grab = self.viewport.peek().grab_of(at, self.top, self.scroll_top);
        let preview = DragPreview::of(
            self.art.clone(),
            self.title.clone(),
            self.subtitle.clone(),
            rows.len(),
        );
        let sender = self.source.sender(rows.clone());
        let mut session = self.session.clone();
        session.arm(
            at,
            DragSource::new(
                self.list.clone(),
                rows,
                self.source.kind(),
                preview,
                grab,
                sender,
            ),
        );
    }
}
