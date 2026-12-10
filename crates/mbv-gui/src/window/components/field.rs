//! FIELD BASE (`gui-component-architecture` design D1, D2, D10, D11; invariant
//! 38): the window's one text field. Every text field in the window — the
//! Library list's `/` filter, the top bar's Search field, a menu popover's
//! filter row, and a Settings form's field — paints through this level, so one
//! frame, one input, one empty-field hint, one clear control, one
//! commit-and-cancel rule, and one focus-while-open effect serve them all.
//!
//! A field takes data: its draft text, its look as a [`look::FieldLook`], its
//! accessible name, its placeholder, its writes as callbacks, and its own hooks
//! as [`Attribute`]s. It takes no `Element`, no children, and no closure that
//! returns one (design D2), so no consumer can hand its own markup to a shared
//! shape.
//!
//! Blitz paints no `placeholder` attribute, so the level paints the hint itself
//! over the input's text box while the field holds no text; a look that names
//! its field with a label above the input paints none.
//!
//! The draft stays the consumer's: the field paints the text it is given
//! (`value`) and reports every keystroke (`on_input`). The clear control
//! empties the draft through that same write, a commit and a cancel are the
//! consumer's acts, named by their callbacks, and the per-list filter text and
//! the tree's rename draft belong to their owners (design D11). The field syncs
//! the DOM focus onto the consumer's open fact (design D1's
//! *focus-while-open*), and it takes a bare Enter or Esc only where the
//! consumer names one, so a field with no commit act leaves both keys to the
//! window's key router.
//!
//! The look lives in `assets/app.css`, keyed by the `data-field` attribute the
//! frame paints with its look's name (design D10): each look sets only the
//! field tokens' values at its own root, and the field's inline styles name no
//! colour, size, or radius of their own but read those tokens through
//! [`style`].

pub mod clear;
pub mod focus;
pub mod input;
pub mod keys;
pub mod look;
pub mod reveal;
pub mod style;

#[cfg(test)]
mod tests;
