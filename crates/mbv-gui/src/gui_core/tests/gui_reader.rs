//! The reader's own commands (change `add-opds-ebook-reader`, design D3, D8):
//! the display preferences its controls change reach the `[reader]` table on
//! disk, so the next launch reads a book at them. The command drives `GuiCore`
//! over a stub `App`, and the save lands in the test's own state directory, so
//! no test reads or writes the user's `config.toml`.

use super::*;

use mbv_client_core::config::TestStateDirGuard;
use mbv_config::{PageFitMode, ReaderSettings, ReaderTheme};

/// Contract (change `add-opds-ebook-reader`, design D3; PR #1166): the font
/// size, theme, fit, and zoom a reader changed become its `[reader]`
/// preferences, on disk and in the running config the next book opens at, so
/// neither the close nor the next launch loses them.
#[test]
fn a_reader_preference_change_reaches_the_reader_table_on_disk() {
    let _guard = TestStateDirGuard::new();
    let mut core = GuiCore::new(make_app_stub());
    let settings = ReaderSettings {
        epub_font_size_px: 24,
        epub_theme: ReaderTheme::Sepia,
        page_fit_mode: PageFitMode::FitHeight,
        page_zoom_percent: 150,
    };

    core.apply_gui_reader_command(GuiReaderCommand::SavePreferences { settings });

    assert_eq!(
        mbv_config::load_config()
            .expect("the saved config loads")
            .reader,
        settings,
        "the preferences reached the disk"
    );
    assert_eq!(
        core.app().config_snapshot().reader,
        settings,
        "and the running config the next book opens at"
    );
}
