//! SETTINGS ROW (`gui-component-architecture` design D1, D2, D10; invariant 38):
//! the window's one Settings row. Every Settings surface paints its rows through
//! this level — the F2 pages' setting rows, the action rows, the activatable
//! entry rows of Library and Feeds, one card of rows, the checkbox
//! grid, and the forms' wells — so one row height, one padding, one divider, one
//! cursor fill, one card chrome, and one well chrome serve them all.
//!
//! A row takes its content as data: the label, the detail it shows, and the
//! controls or field at its trailing end (design D1). The controls are
//! [`SettingsRowSlot`] values — a text run, a switch, a block button, a text
//! button, or a pick button with its values menu — and the row paints each
//! through CONTROL BASE and POPUP BASE. A card takes its body as data too: rows,
//! entry rows, a packed run of entry rows, a run of action buttons, a notice
//! line, a choice grid, or a form well. No base takes an `Element`, children, or
//! a closure that returns one (design D2), so no consumer hands this level its
//! own markup.
//!
//! The entry row is the level's activatable row: a pressable row with a choice
//! mark, a leading glyph, and a trailing value, painted through CONTROL BASE's
//! row control. The consumers keep the state and the acts (design D11): the
//! level paints the facts it is given and never reads the Settings store.
//!
//! The look lives in `assets/app.css`, keyed by the `data-settings-row`,
//! `data-settings-card`, and `data-settings-well` attributes (design D10): the
//! level's inline styles name no colour, size, or radius of their own but read
//! the `--settings-*` tokens through [`style`], and the palette hues it paints
//! come from [`SettingsInk`].

mod card;
mod entry;
mod grid;
mod row;
mod style;
mod well;

pub use card::{
    SettingsActionData, SettingsActionLook, SettingsCard, SettingsCardBlock, SettingsCardCount,
    SettingsCardData, SettingsCardState, SettingsCardTrail, SettingsChoice, SettingsChoices,
    SettingsEntryAction, SettingsNotice,
};
pub use entry::{SettingsEntryData, SettingsEntryLead, SettingsEntryRow};
pub use grid::{CheckboxOption, SettingsCheckboxGrid, SettingsGridData};
pub use row::{
    SettingsInk, SettingsRow, SettingsRowButton, SettingsRowData, SettingsRowLook, SettingsRowPick,
    SettingsRowSlot, SettingsRowSwitch, SettingsRowText, SettingsRowWord, pick_entries,
};
pub use well::{
    SettingsWell, SettingsWellBlock, SettingsWellChoice, SettingsWellData, SettingsWellField,
    SettingsWellText, SettingsWellValue,
};
