//! LIST BASE's cached rows (design D3, D11): a level's painted rows, their top
//! edges, and — for a list that drags its rows, one whose build took a sink —
//! their boxes, built once for one revision of the level's data.
//!
//! A level's view reads the list map (design D11) — its scroll store and its
//! row facts — so every native scroll tick re-renders the view, and building
//! the rows there would clone every row's strings once per tick of a list that
//! can hold thousands. The rows are a function of the level's frame and filter,
//! which a scroll never changes, so [`use_list_rows`] keeps them in the view's
//! own scope and hands the same values back until the dependencies differ.
//!
//! The dependencies must contain everything the build reads: a level that reads
//! a value the key does not carry would paint the rows of an older revision.

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::window::components::list::ListRow;
use crate::window::components::list::ListSink;
use crate::window::components::list::viewport::heights::RowHeights;
use crate::window::components::list::viewport::reorder::{RowBoxes, row_boxes};
use crate::window::components::list::viewport::window::RowLayout;

#[cfg(test)]
mod tests;

/// One level's rows, ready for the viewport: the rows in paint order, their top
/// edges, and the boxes a reorderable list's drag resolves its drop against.
#[derive(Debug, Clone)]
pub struct ListRows<Key, Extra> {
    /// The rows the list paints, in paint order.
    pub rows: Arc<[ListRow<Key, Extra>]>,
    /// The top edge of every row, and the list's painted height.
    pub layout: RowLayout,
    /// Every row's box, for a list that reorders — one whose build took its
    /// sink.
    boxes: Option<RowBoxes>,
}

impl<Key, Extra> ListRows<Key, Extra> {
    /// Build one revision's rows, at `heights`. A reordering list passes its
    /// `keys` (its sink), and its rows then carry their drag boxes; `None`
    /// builds no boxes and the list cannot reorder.
    #[must_use]
    pub fn new(
        rows: Vec<ListRow<Key, Extra>>,
        heights: RowHeights,
        keys: Option<&ListSink<Key>>,
    ) -> Self
    where
        Key: Clone + 'static,
    {
        let rows: Arc<[ListRow<Key, Extra>]> = rows.into();
        let layout = RowLayout::new(&rows, heights);
        let boxes = keys.map(|sink| row_boxes(&rows, heights, sink));
        Self {
            rows,
            layout,
            boxes,
        }
    }

    /// Every row's box, in paint order, for a list that reorders; `None` when
    /// the build took no sink.
    #[must_use]
    pub(super) fn boxes(&self) -> Option<&RowBoxes> {
        self.boxes.as_ref()
    }
}

/// One level's row cache: the dependencies its rows were built from, the
/// heights they were laid out at, and the rows themselves.
type RowCache<Key, Extra, Deps> = CopyValue<Option<(Deps, RowHeights, ListRows<Key, Extra>)>>;

/// The level's rows for this render: the cached rows while `deps` and `heights`
/// are the ones they were built from, and a fresh build otherwise.
///
/// # Panics
///
/// Panics when the cache holds no rows after the build, which cannot happen: the
/// first call always builds.
pub fn use_list_rows<Key, Extra, Deps>(
    deps: Deps,
    heights: RowHeights,
    keys: Option<&ListSink<Key>>,
    build: impl FnOnce() -> Vec<ListRow<Key, Extra>>,
) -> ListRows<Key, Extra>
where
    Key: Clone + 'static,
    Extra: Clone + 'static,
    Deps: PartialEq + Clone + 'static,
{
    let mut cache: RowCache<Key, Extra, Deps> = use_hook(|| CopyValue::new(None));
    let stale = cache
        .peek()
        .as_ref()
        .is_none_or(|(held, held_heights, _)| held != &deps || *held_heights != heights);
    if stale {
        let rows = ListRows::new(build(), heights, keys);
        cache.set(Some((deps, heights, rows)));
    }
    cache
        .peek()
        .as_ref()
        .map(|(_, _, rows)| rows.clone())
        .expect("the list rows hook builds on its first call")
}
