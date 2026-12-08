//! LIBRARY LIST's drag source (`gui-native-drag-and-drop` design D3): which of
//! the level's rows a plain primary press carries, and where the drop goes.
//!
//! The Library panel's main list is an `Enqueue` source, and nothing else is:
//! the panel passes the flag, so the Search results list and the Playlists tree
//! arm no drag (design D3). A row of a source list arms one only when it offers
//! the Enqueue control, because a drop does nothing the row's Enqueue cannot
//! (the `gui-drag-and-drop` spec). A Thumbnails tile starts no drag even though
//! it offers the control (`gui-library-layouts`, "A tile keeps the row's marks
//! and acts").
//!
//! The drop is the row's own `Drop` act through the level's sink: the core
//! resolves it as the row's Enqueue, re-anchored at the position the release
//! showed, and ignores a drop that names no Queue at all — so the window
//! forwards every drop and names no destination.

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListDrop};
use crate::window::components::list::{ListRow, ListSink};
use crate::window::components::list_drag::{DragKind, DragSourceSpec};

/// Whether `row` arms an `Enqueue` drag (design D3): it is a row rather than a
/// Thumbnails tile, and its hover controls offer Enqueue.
#[must_use]
fn arms_enqueue<Extra>(row: &ListRow<GuiRowKey, Extra>) -> bool {
    row.tile.is_none() && row.hover_actions.actions.contains(&GuiRowActionId::Enqueue)
}

/// The rows a Library drag starting on `pressed` carries (design D3): the
/// pressed row alone when it arms one, and no row when it arms none — a row that
/// offers no Enqueue, and a tile.
#[must_use]
fn carried_rows<Extra>(rows: &[ListRow<GuiRowKey, Extra>], pressed: &GuiRowKey) -> Vec<GuiRowKey> {
    rows.iter()
        .find(|row| &row.key == pressed)
        .filter(|row| arms_enqueue(row))
        .map(|row| vec![row.key.clone()])
        .unwrap_or_default()
}

/// The Library level's drop (design D3): one `Drop` of the pressed row to the
/// position the release showed, through the level's own sink. The core owns the
/// target rule — it resolves the Queue's position and ignores every other target
/// — so the window forwards each drop and names no destination.
fn send_drop(sink: &ListSink<GuiRowKey>, rows: Vec<GuiRowKey>, drop: GuiListDrop) {
    let Some(pressed) = rows.into_iter().next() else {
        return;
    };
    sink.send(GuiListAct::Drop(pressed, drop));
}

/// The level's drag source (design D3), `None` on a list the panel made no
/// source. `armed` is the panel's flag, so the Search results list and the
/// Playlists tree return none and their rows arm nothing.
#[must_use]
pub(super) fn use_drag_source<Extra>(
    armed: bool,
    rows: Arc<[ListRow<GuiRowKey, Extra>]>,
    sink: &ListSink<GuiRowKey>,
) -> Option<DragSourceSpec>
where
    Extra: 'static,
{
    // Each rule is the scope's one callback: a plain `Callback::new` registers a
    // new entry per render and frees it only when the scope drops, so a
    // re-rendering view would leak one per render. The rule reads the rows this
    // render painted, so a filter that rebuilt them arms from the new set.
    let carries = use_callback(move |pressed: GuiRowKey| carried_rows(&rows, &pressed));
    let drop_sink = sink.clone();
    let on_drop = use_callback(move |(rows, drop): (Vec<GuiRowKey>, GuiListDrop)| {
        send_drop(&drop_sink, rows, drop);
    });
    armed.then(|| DragSourceSpec::new(DragKind::Enqueue, carries, on_drop))
}
