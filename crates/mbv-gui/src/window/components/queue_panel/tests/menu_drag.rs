//! The Queue panel's menu contracts (`QueuePanel.test.ts`, the Menus
//! artboard): the open row menu's canvas chrome, hints, and destructive entry,
//! and the menu's anchor-row overlap. The drag's ghost and insertion line are
//! the QUEUE level's now (`gui-component-architecture` task 10.2), so they
//! paint inside the level's viewport and report no panel contract here.

use blitz_dom::{LocalName, local_name};

use super::harness::*;
use crate::window::components::queue_panel::{LIST_TOP_GAP_PX, MENU_OVERLAP_PX, ROW_HEIGHT_PX};

/// Contract (`QueuePanel.test.ts`, the Menus artboard B.2): the open row
/// menu hangs in MENU's row-actions look — the canvas menu card and its
/// entries, the paint-time `⏎` glyph for the core's raw `Enter` chord, the
/// cursor row marked, and the destructive entry in the destructive tone
/// above its divider.
#[test]
fn the_open_row_menu_paints_the_canvas_chrome_hints_and_destructive_entry() {
    let rows = vec![item(1)];
    let rows_frame = queue(rows);
    let fixture = built_with_frame(queue_panel_app, rows_frame, summary(), Some(row_menu()));

    assert_eq!(
        fixture
            .attr_of("[data-row-menu]", local_name!("role"))
            .as_deref(),
        Some("menu")
    );
    assert_eq!(
        fixture
            .attr_of("[data-row-menu]", local_name!("aria-label"))
            .as_deref(),
        Some("Row actions")
    );
    assert_eq!(
        fixture
            .attr_of("[data-row-menu]", LocalName::from("data-popup"))
            .as_deref(),
        Some("menu")
    );
    assert_eq!(
        fixture
            .attr_of("[data-row-menu]", LocalName::from("data-menu"))
            .as_deref(),
        Some("row-actions")
    );

    let entries = fixture.all("[data-menu-entry]");
    assert_eq!(entries.len(), 4);
    let first = fixture.text_of("[data-menu-entry=\"0\"]");
    assert!(first.contains("Play now"), "{first}");
    assert!(first.contains("⏎"), "{first}");
    assert!(!fixture.text().contains("Enter"));

    assert_eq!(
        fixture.text_of("[data-menu-entry=\"0\"] [data-menu-shortcut]"),
        "⏎"
    );
    assert!(fixture.presents("[data-menu-entry=\"1\"][data-menu-entry-current]"));
    assert_eq!(
        fixture
            .attr_of(
                "[data-menu-entry=\"3\"]",
                LocalName::from("data-menu-entry-tone")
            )
            .as_deref(),
        Some("destructive")
    );
    assert!(fixture.presents("[data-menu-divider]"));
}

/// Contract (`QueuePanel.test.ts`): the open menu overlaps the bottom edge
/// of the row its anchorSlot names — the second painted row — not the
/// hovered row's and not the cursor row's. The top counts the list box's gap
/// under the header (a 2026-11-19 fix: the offset had left it out, so the menu
/// sat 8 px high).
#[test]
fn the_open_menu_overlaps_the_bottom_edge_of_the_row_its_anchor_slot_names() {
    let rows = vec![item(1), item(2), item(3)];
    let mut rows_frame = queue(rows);
    rows_frame.cursor = Some(1);
    let fixture = built_with_frame(queue_panel_app, rows_frame, summary(), Some(row_menu()));

    let below = LIST_TOP_GAP_PX + 2 * ROW_HEIGHT_PX - MENU_OVERLAP_PX;
    let menu_style = fixture.style_of("[data-row-menu]");
    assert!(
        menu_style.contains(&format!(
            "top: calc(var(--canvas-queue-header-height) + {below}px)"
        )),
        "{menu_style}"
    );
}
