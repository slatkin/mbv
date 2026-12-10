//! LIST BASE's `Enqueue` drag source rule (`gui-native-drag-and-drop` design
//! D3): which row of an `Enqueue` source level a plain primary press carries,
//! and where the drop goes.
//!
//! The two `Enqueue` levels — the Library panel's main list and the Hero's
//! Workspace table — arm a drag by this one rule: the pressed row alone, and
//! only when its hover controls offer `Enqueue`, because a drop does nothing
//! the row's Enqueue cannot do (the `gui-drag-and-drop` spec). A Thumbnails
//! tile starts no drag even though it offers the control (`gui-library-layouts`,
//! "A tile keeps the row's marks and acts"); a table row carries no tile, so
//! the rule leaves it to its controls.
//!
//! The drop is the row's own `Drop` act through the level's sink: the core
//! resolves it as the row's Enqueue, re-anchored at the position the release
//! showed, and ignores a drop that names no Queue at all — so the window
//! forwards every drop and names no destination. A Workspace table's sink is
//! the HERO body's, which wraps every act into `GuiHeroAct::Body`; the level
//! names no consumer either way.

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListDrop};
use crate::window::components::list::row::role_offers_actions;
use crate::window::components::list::{ListRow, ListSink};
use crate::window::components::list_drag::{DragKind, DragSourceSpec};

/// Whether `row` arms an `Enqueue` drag (design D3): it is a row rather than a
/// Thumbnails tile, its role arms a drag at all, and its hover controls offer
/// Enqueue. A collection row arms none (design D5, spec "A collection row ...
/// SHALL start no drag").
#[must_use]
fn arms_enqueue<Extra>(row: &ListRow<GuiRowKey, Extra>) -> bool {
    row.tile.is_none()
        && role_offers_actions(row.role)
        && row.hover_actions.actions.contains(&GuiRowActionId::Enqueue)
}

/// The rows an `Enqueue` drag starting on `pressed` carries (design D3): the
/// pressed row alone when it arms one, and no row when it arms none — a row
/// that offers no Enqueue, and a tile.
#[must_use]
fn carried_rows<Extra>(rows: &[ListRow<GuiRowKey, Extra>], pressed: &GuiRowKey) -> Vec<GuiRowKey> {
    rows.iter()
        .find(|row| &row.key == pressed)
        .filter(|row| arms_enqueue(row))
        .map(|row| vec![row.key.clone()])
        .unwrap_or_default()
}

/// An `Enqueue` level's drop (design D3): one `Drop` of the pressed row to the
/// position the release showed, through the level's own sink. The core owns the
/// target rule — it resolves the Queue's position and ignores every other target
/// — so the window forwards each drop and names no destination.
fn send_drop(sink: &ListSink<GuiRowKey>, rows: Vec<GuiRowKey>, drop: GuiListDrop) {
    let Some(pressed) = rows.into_iter().next() else {
        return;
    };
    sink.send(GuiListAct::Drop(pressed, drop));
}

/// An `Enqueue` level's drag source (design D3), `None` on a level that is not
/// a source. `armed` is the level's own flag: the Library panel passes it to
/// the one list it makes a source, so the Search results list and the Playlists
/// tree return none and their rows arm nothing; the Workspace table passes
/// `true`, because every table the window paints is a Hero body's list band.
#[must_use]
pub(super) fn use_enqueue_source<Extra>(
    armed: bool,
    rows: Arc<[ListRow<GuiRowKey, Extra>]>,
    sink: &ListSink<GuiRowKey>,
) -> Option<DragSourceSpec>
where
    Extra: 'static,
{
    // The rows rule is the scope's one callback: a plain `Callback::new`
    // registers a new entry per render and frees it only when the scope drops,
    // so a re-rendering view would leak one per render. It reads the rows this
    // render painted, so a filter that rebuilt them arms from the new set. The
    // drop sender is a plain closure over the sink, so a drag that keeps it
    // after this list unmounts still reaches it (design D2).
    let carries = use_callback(move |pressed: GuiRowKey| carried_rows(&rows, &pressed));
    let drop_sink = sink.clone();
    let on_drop = move |rows: Vec<GuiRowKey>, drop: GuiListDrop| {
        send_drop(&drop_sink, rows, drop);
    };
    armed.then(|| DragSourceSpec::new(DragKind::Enqueue, carries, on_drop))
}
