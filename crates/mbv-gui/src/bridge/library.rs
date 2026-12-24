//! The `library` command's wire form (add-gui-library-panel design D2;
//! `gui-component-architecture` design D7): the Library panel's window content
//! sends one semantic request, and the neutral
//! [`crate::gui_core::GuiLibraryCommand`] this module builds from it is what the
//! Client core applies. Item identities are stable Service ids, never row
//! positions, so a command built from a stale paint addresses the item that
//! paint showed or nothing.
//!
//! Every row act, Hero act, list-header act, and dropdown act crosses as a
//! [`GuiListIntent`](crate::bridge::intent::GuiListIntent) or a
//! [`GuiHeroIntent`](crate::bridge::intent::GuiHeroIntent) instead, so this enum
//! holds only the acts that name no row and no Hero action.

/// One request from the Library panel's window content (design D2). The
/// variants and their field names are the wire vocabulary the window
/// sends; the translation into [`crate::gui_core::GuiLibraryCommand`] is the only place
/// the two shapes meet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiLibraryCommand {
    /// Open the destination at `position`: the tab position the section's
    /// destination tabs carry, where 0 is Home.
    OpenDestination { position: usize },
    /// Run the row menu's entry at `index`.
    MenuEntry {
        row: crate::gui_core::GuiLibraryMenuRow,
        index: usize,
    },
    /// Close the row menu: the window's Esc close clears the row the frame
    /// carried, so the next right-press opens clean.
    RowMenuClose,
    /// Send the Search field's query (add-gui-library-panel design D12, row
    /// 12.1; change `expand-global-search-services` design D1): the field's
    /// typing sends one, and an empty query clears the results. `scope` names
    /// the Services it searches, so a narrowed search asks one Service and All
    /// asks each searchable one. Cross-destination, so no library index rides
    /// it.
    SearchQuery {
        query: String,
        scope: mbv_ui_model::search_sidebar::SearchScope,
    },
    /// Close the Search results (row 12.1): the Esc in the field.
    SearchClose,
    /// Open the URL in the user's browser (the Hero's `IMDb` link, TUI
    /// parity): the scheme gate runs in the core, because the url comes
    /// from the window — only an http or https url reaches the opener, and
    /// any other scheme changes nothing.
    OpenUrl { url: String },
    /// Pin or unpin a navigation-rail section (change
    /// `add-miniview-navigation-rail` design D5): the rail's right press on
    /// `pin`.
    ToggleRailPin { pin: mbv_config::GuiRailPin },
    /// Select the OPDS catalog's browse mode at `index` (change
    /// `add-opds-ebook-reader`, design D4): the browse band's pill press.
    OpdsMode { index: usize },
    /// Pop the OPDS browse's breadcrumb trail (change `add-opds-ebook-reader`,
    /// design D4): the browse band's Back control, one feed up.
    OpdsBack,
    /// Search the OPDS catalog (change `add-opds-ebook-reader`, design D4): the
    /// text the Books destination's field committed, or `None` when the field
    /// was cleared and the feed it searched must come back.
    OpdsSearch { query: Option<String> },
}

impl From<GuiLibraryCommand> for crate::gui_core::GuiLibraryCommand {
    fn from(command: GuiLibraryCommand) -> Self {
        use GuiLibraryCommand as G;
        match command {
            G::OpenDestination { position } => Self::OpenDestination { position },
            G::MenuEntry { row, index } => Self::MenuEntry { row, index },
            G::RowMenuClose => Self::RowMenuClose,
            G::SearchQuery { query, scope } => Self::SearchQuery { query, scope },
            G::SearchClose => Self::SearchClose,
            G::OpenUrl { url } => Self::OpenUrl { url },
            G::ToggleRailPin { pin } => Self::ToggleRailPin { pin },
            G::OpdsMode { index } => Self::OpdsMode { index },
            G::OpdsBack => Self::OpdsBack,
            G::OpdsSearch { query: Some(query) } => Self::OpdsSearch { query },
            G::OpdsSearch { query: None } => Self::OpdsClearSearch,
        }
    }
}
