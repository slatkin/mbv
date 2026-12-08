//! QUEUE (`gui-component-architecture` design D1, D2, D4, D9, D10, D11): the
//! list level the Queue panel and the folded queue paint. It extends LIST BASE
//! with the facts only the Queue has — the stable `QueueSlotId` rows, the padded
//! queue ordinal, the progress ring in the right column, the now-playing and
//! marked fills, and the `Reorder` drag its rows arm
//! (`gui-native-drag-and-drop` design D3) — and the Queue's own resolution turns
//! the drop into the move request it sends.
//!
//! The level reads the queue frame's rows — one `Root` row per slot, the
//! structural rows a queue never mints — and paints them through the base's
//! viewport, so the Queue shares every list mechanic: the virtual window, the
//! native scroll, the hover controls, the pointer markers, the play marks, and
//! the row press that arms the window's one drag. Its own look is the level's:
//! the row painter ([`row`]) paints the ordinal, the title, and the trailing
//! cluster inside this level, named through
//! [`RowPainter`](crate::window::components::list::private::RowPainter), and the
//! level's look tokens (`assets/app.css`'s `[data-queue-list]` rules and this
//! module's root values) carry the now-playing, marked, and hovered fills
//! (design D10).
//!
//! The row facts are the window's own (design D11): the slot under the cursor
//! reveals itself, a marked slot paints the marked fill, and the slot that
//! carries the now-playing marker is the base's `ActiveRow` fact — the level
//! states the fact (the row plays) and the base owns the fill. The level keeps
//! no cursor, no mark, and no scroll of its own: the frame carries them and the
//! window's list map holds the scroll.
//!
//! Nothing mounts the level yet (task 10.2 mounts it in the Queue panel and the
//! folded queue, and deletes the old row painters).

mod heights;
mod row;
mod rows;
mod source;
#[cfg(test)]
mod tests;
mod view;

pub use view::QueueView;
