//! The popup's looks (`gui-component-architecture` design D1, D10): each look
//! names one card the window anchors over a surface, and `assets/app.css` sets
//! that look's popup token values at its `data-popup` root. The card's mechanics
//! — placement, chrome, direction, padding, and gap — stay one implementation in
//! `style.rs`; a look changes only values.

/// One anchored card's look, as the card's `data-popup` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::window::components::popup) enum PopupLook {
    /// The canvas menu card: the row menus, the player menu, the Settings pick
    /// and Feed kind menus, the playlist actions, and the Library item menu.
    Menu,
    /// A Library dropdown's popover: the collection, view, tab, and season
    /// dropdowns, under their trigger.
    Dropdown,
    /// A chooser card in the Queue column's `--ef-*` chrome: the Queue chooser
    /// and the playback-target chooser.
    Chooser,
    /// The player panel's track popover.
    Popover,
    /// A window-modal dialog's scrim.
    Modal,
    /// The attach screen: the window's own pre-attach surface, with no scrim and
    /// no card chrome.
    Screen,
}

impl PopupLook {
    /// The look's `data-popup` value.
    pub(in crate::window::components::popup) const fn name(self) -> &'static str {
        match self {
            Self::Menu => "menu",
            Self::Dropdown => "dropdown",
            Self::Chooser => "chooser",
            Self::Popover => "popover",
            Self::Modal => "modal",
            Self::Screen => "screen",
        }
    }
}
