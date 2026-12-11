//! WORKSPACE (`gui-component-architecture` design D1, D2, D4, D10; invariant
//! 38): the list level whose rows are a table — the Hero's list band and the
//! Music artist page's body. It extends LIST BASE with what only a table has:
//! the column grid, the column header row, the playing bars in the number
//! cell, and the section header its expandable `Heading` rows paint
//! ([`section_header`]).
//!
//! The level paints three looks ([`WorkspaceLook`]): the `Table` of a Hero's
//! list band (change `artist-page-album-sections` design D2), the `Tracklist`
//! of the Music Hero bodies — the album Hero's body and the artist page's body,
//! whose album headers open and close the tracks under them (design D5, the
//! level's `sections`) — and the `Seasons` of a Shows series' body (change
//! `shows-hero-season-sections` design D4), whose season headers do the same
//! over their episodes. A grouped look's fold ([`sections::fold_sections`])
//! drops a closed section's rows before the base lays the rows out, and its
//! `[data-workspace-tracklist]` / `[data-workspace-seasons]` rules paint the
//! plain row: no card, no stripe, no fill, no column header.
//!
//! The level reads one neutral [`GuiListFrame`] — the Hero body's own list —
//! and paints it through the base's viewport, so the table shares the list's
//! mechanics: the visible-row window, the scroll reports, the fills, the hover
//! controls, and the row menu. Its own look is the level's: the row painter
//! ([`row`]) paints the grid inside this level, named through
//! [`RowExtra::paint_row`](crate::window::components::list::RowExtra), and the
//! level's look tokens (`assets/app.css`'s `[data-workspace-list]` rules and
//! this module's heading values) carry the playing row's fill and the zebra
//! stripe (design D10).
//!
//! The table keeps no cursor and no pick of its own: a press on a data row
//! sends the core one `Press` act, a double-click sends `Activate`, a
//! right-press sends `Menu`, and the core resolves each to the destination's
//! own behaviour (design D7). A non-expandable heading row takes no press, as
//! every list's heading does (design D3); an expandable heading — the section
//! header ([`section_header`]) — is a button whose press toggles its section and
//! sends no act.
//!
//! HERO BASE mounts the level for its body list (`hero/frame.rs`): a
//! `Workspace` body paints the `Table` look, and a `Tracklist` body the look
//! its `section_rows` names — `Tracklist` for a Music track list, and `Seasons`
//! for a Shows series' seasons (change `shows-hero-season-sections` design D6).

mod episode_row;
mod fit;
mod header;
mod heights;
mod row;
mod section_header;
mod sections;
mod source;
#[cfg(test)]
mod tests;
mod view;

pub use view::{WorkspaceLook, WorkspaceView};
