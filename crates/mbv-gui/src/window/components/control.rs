//! CONTROL BASE (`gui-component-architecture` design D1, D2, D10; invariant
//! 38): the window's one control. Every pressable shape in the window — a
//! button, an icon button, a text button, a tab, a pill, a switch, a checkbox,
//! a pick button, and a row's hover action — paints through this level, so one
//! press, one hover, one focus, and one disabled look serve them all.
//!
//! A control takes data: its label, its glyph as a [`glyph::ControlGlyph`], its
//! kind or look as an enum, its press as a callback, and its own hooks as
//! [`Attribute`]s. It takes no `Element`, no children, and no closure that
//! returns one (design D2), so no consumer can hand its own markup to a shared
//! shape. The glyph is data because the icons stay leaf parts
//! (`window::icons`, D1): the control names which one it paints.
//!
//! The look lives in `assets/app.css`, keyed by the `data-control` attribute a
//! control paints and by its `data-control-kind` and `data-control-tone`. Each
//! variant, kind, look, and state sets only the control tokens' values at its
//! own root (design D10), and the control's inline style names no colour, size,
//! or radius: it reads those tokens through [`style::control_style`]. The one
//! exception is a glyph's box and stroke, which an icon paints as svg
//! attributes; [`glyph::GlyphPaint`] carries those two numbers per look.
//!
//! The hover look is the stylesheet's shared pointer veil
//! (`button:not(:disabled):hover`), not a window signal: a control that paints
//! its own pointer look sets `--hover-veil: transparent` at its root. The
//! focus look is the keyboard cursor's ring, which the Settings screen's
//! controls paint through `cursor`; the reveal of that control is
//! `cursor_reveal`'s.

pub mod button;
pub mod checkbox;
pub mod glyph;
pub mod hover_action;
pub mod icon_button;
pub mod pick_button;
pub mod pill;
pub mod row;
pub mod style;
pub mod switch;
pub mod tab;
pub mod text_button;
