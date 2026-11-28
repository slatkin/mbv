//! The picked item's menu's Esc close, over the shared harness. The lists'
//! and the Heroes' own keys route through the one LIBRARY LIST key map
//! (`window/components/list/library/keys`), whose contracts its own tests
//! hold, so no test here routes a list row.

use super::*;

// Esc closes the open item menu and sends no key.
#[test]
fn esc_closes_the_open_item_menu() {
    let list = music_list(Vec::new());
    let (facts, rx) = run(move |state, facts| {
        carry(state, list.clone(), music_detail(None));
        let mut ui = state.ui;
        ui.with_mut(|ui| ui.item_menu_open = true);
        route(state, facts, "escape", "Escape", false);
        facts.lock().expect("facts").push(ui_facts(state));
    });
    assert_eq!(facts[0], "escape=Handled");
    assert!(
        facts[1].contains("filter_open=false"),
        "the Esc reached the window's own menu, not the core"
    );
    assert_eq!(commands(&rx), []);
}
