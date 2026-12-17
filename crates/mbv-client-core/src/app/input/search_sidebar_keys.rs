use crate::app::App;
use crate::app::SidebarId;

impl App {
    /// Activate a search result: navigate to the item and close the sidebar.
    /// Called by the shell `Model` when `SearchSidebarComponent` emits
    /// `Msg::Shell(SearchActivate { id, item_type })` (task 3.2). The
    /// component owns the cursor and results; the shell owns the library
    /// tabs and navigation spawn.
    pub fn activate_search_result(&mut self, item_id: String, item_type: String) {
        self.find_in_library(mbv_ui_model::context_menu::FindInLibraryRequest::Emby {
            item_id,
            item_type,
        });
        self.request_sidebar_dismiss(SidebarId::Search);
    }
}

// The debounce and key-handling tests moved to the `SearchSidebarComponent`
// unit tests in `crates/mbv-components/src/search_sidebar.rs` (task 3.2). The
// debounce is now component-owned, not App-owned.
