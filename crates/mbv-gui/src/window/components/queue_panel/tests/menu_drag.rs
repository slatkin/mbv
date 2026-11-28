//! The Queue panel's menu contracts (`QueuePanel.test.ts`, the Menus
//! artboard): the open row menu's canvas chrome, hints, and destructive entry,
//! and the menu's anchor-row overlap. The drag's ghost and insertion line are
//! the QUEUE level's now (`gui-component-architecture` task 10.2), so they
//! paint inside the level's viewport and report no panel contract here.

use blitz_dom::local_name;

use super::harness::*;
use crate::window::components::queue_panel::{LIST_TOP_GAP_PX, MENU_OVERLAP_PX, ROW_HEIGHT_PX};

/// Contract (`QueuePanel.test.ts`, the Menus artboard B.2): the open row
/// menu paints the canvas chrome — a 230 px card in the menu fill, border,
/// radius, and shadow with 6 px padding and 2 px gap — 34 px entries at
/// 13 px, the muted mono hints with the paint-time `⏎` glyph for the core's
/// raw `Enter` chord, the cursor row in the selected fill, and the
/// destructive entry in the destructive tone above its divider.
#[test]
fn the_open_row_menu_paints_the_canvas_chrome_hints_and_destructive_entry() {
    let rows = vec![item(1)];
    let mut rows_frame = queue(rows);
    rows_frame.hover = Some(1);
    let fixture = built_with_frame(queue_panel_app, rows_frame, summary(), Some(row_menu()));

    let menu_style = fixture.style_of("[data-row-menu]");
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
    assert!(menu_style.contains("width: 230px"), "{menu_style}");
    assert!(menu_style.contains("padding: 6px"), "{menu_style}");
    assert!(menu_style.contains("gap: 2px"), "{menu_style}");
    assert!(
        menu_style.contains("background: var(--canvas-menu)"),
        "{menu_style}"
    );
    assert!(
        menu_style.contains("border: 1px solid var(--canvas-menu-border)"),
        "{menu_style}"
    );
    assert!(menu_style.contains("border-radius: 8px"), "{menu_style}");
    assert!(
        menu_style.contains("box-shadow: var(--canvas-menu-shadow)"),
        "{menu_style}"
    );

    let entries = fixture.all("[data-menu-entry]");
    assert_eq!(entries.len(), 4);
    let first = fixture.text_of("[data-menu-entry=\"0\"]");
    assert!(first.contains("Play now"), "{first}");
    assert!(first.contains("⏎"), "{first}");
    assert!(!fixture.text().contains("Enter"));

    let first_style = fixture.style_of("[data-menu-entry=\"0\"]");
    assert!(first_style.contains("height: 34px"), "{first_style}");
    assert!(first_style.contains("padding: 0 10px"), "{first_style}");
    assert!(first_style.contains("font-size: 13px"), "{first_style}");
    let hint = fixture.style_of("[data-menu-entry=\"0\"] span");
    assert!(hint.contains("font-size: 11px"), "{hint}");
    assert!(hint.contains("color: var(--canvas-muted)"), "{hint}");

    let cursor_style = fixture.style_of("[data-menu-entry=\"1\"]");
    assert!(
        cursor_style.contains("background: var(--canvas-selected)"),
        "{cursor_style}"
    );
    let remove_style = fixture.style_of("[data-menu-entry=\"3\"]");
    assert!(
        remove_style.contains("color: var(--canvas-destructive)"),
        "{remove_style}"
    );
    let divider = fixture.style_of("[data-menu-divider]");
    assert!(
        divider.contains("background: var(--canvas-menu-border)"),
        "{divider}"
    );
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
    rows_frame.hover = Some(3);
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
