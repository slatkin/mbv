//! FIELD BASE's look (`gui-component-architecture` design D1, D10): the box a
//! field paints, named by the `data-field` attribute that keys its token values
//! in `assets/app.css`.

use crate::window::truncate::TextStyle;

/// The field's look: the one box the window's text fields paint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FieldLook {
    /// The Library list's `/` filter: the bordered 32 px box under a list
    /// heading, with its clear control in the row after the input.
    #[default]
    Filter,
    /// The top bar's Search field: the 28 px box whose clear control overlays
    /// the box's trailing end.
    Search,
    /// A menu popover's filter row: the 40 px row with a divider under it.
    Menu,
    /// A Settings form's field: the canvas's 38 px mono box under a muted
    /// label.
    Settings,
}

impl FieldLook {
    /// The look's `data-field` name.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Filter => "filter",
            Self::Search => "search",
            Self::Menu => "menu",
            Self::Settings => "settings",
        }
    }

    /// The type the input's text and its hint paint at, for the measure: the
    /// look's `--field-input-font-family` and `--field-input-font-size` token
    /// values in `assets/app.css`.
    pub(super) fn text_style(self) -> TextStyle {
        match self {
            Self::Filter | Self::Menu => TextStyle::sans(14.0, 400.0),
            Self::Search => TextStyle::sans(13.0, 400.0),
            Self::Settings => TextStyle::mono(13.0, 400.0),
        }
    }
}
