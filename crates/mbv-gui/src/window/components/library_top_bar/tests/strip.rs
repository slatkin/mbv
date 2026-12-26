//! The tab strip in the mounted header (`gui-library-tab-bar`): the strip's
//! row at each width, the "+N" menu's pick, and the icon-only tooltips. The
//! header mounts with the window's own stylesheet, so the strip measures its room
//! as the app does.

use super::*;

/// The eight destination names the strip tests use, in library order.
const STRIP_NAMES: [&str; 8] = [
    "Movies",
    "Shows",
    "Music",
    "Audiobooks",
    "Podcasts",
    "Books",
    "Videos",
    "Photos",
];

/// Eight destinations at positions 1 to 8, in the order of [`STRIP_NAMES`].
fn strip_tabs() -> Vec<GuiLibraryTabFrame> {
    STRIP_NAMES
        .iter()
        .zip(1..)
        .map(|(label, position)| GuiLibraryTabFrame {
            position,
            label: (*label).to_owned(),
            icon: GuiLibraryIcon::Music,
            identity: tab_identity(&format!("lib-{position}")),
        })
        .collect()
}

/// Build the header with `tabs` in the strip, `current_tab` picked, in a window
/// `width` CSS pixels wide.
fn built_strip(
    tabs: Vec<GuiLibraryTabFrame>,
    current_tab: Option<usize>,
    width: u32,
) -> (DioxusDocument, mpsc::Receiver<CoreInput>) {
    let (sender, receiver) = mpsc::channel::<CoreInput>();
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            styled_header_app,
            FixtureProps {
                sender,
                panel_host: false,
                screen: None,
                snapcast: SnapcastToggleFacts {
                    enabled: true,
                    configured: false,
                    play_here: false,
                },
                mini: false,
                queue_active: false,
                current_tab,
                tabs,
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(width, 900, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    (doc, receiver)
}

/// Resize the window to `width` and lay the bar out at it. The strip measures
/// its room on the first layout and lays out again on the second.
fn resize_to(doc: &mut DioxusDocument, width: u32) {
    doc.inner_mut().viewport_mut().window_size = (width, 900);
    doc.lay_out();
    doc.lay_out();
}

/// One press on the first node that `selector` names, as a pointer does: the
/// pointer moves over it, the button goes down, and it comes up.
fn click(doc: &mut DioxusDocument, selector: &str) {
    doc.lay_out();
    let (x, y) = {
        let dom = doc.inner();
        let id = dom
            .query_selector(selector)
            .expect("the selector is valid")
            .unwrap_or_else(|| panic!("{selector} paints"));
        let rect = dom
            .get_client_bounding_rect(id)
            .expect("the node is laid out");
        (
            f32_from_f64(rect.x + rect.width / 2.0),
            f32_from_f64(rect.y + rect.height / 2.0),
        )
    };
    doc.handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
    doc.handle_ui_event(pointer(
        PointerKind::Down,
        x,
        y,
        PointerKind::Down.buttons(),
    ));
    doc.handle_ui_event(pointer(PointerKind::Up, x, y, MouseEventButtons::None));
    poll_until_idle(doc);
}

/// Contract (`gui-library-tab-bar`, *The tab bar fits its destinations in one
/// row*): the painted tabs depend only on the width. A narrow window, then the
/// first width again, paints the same row as before.
#[test]
fn the_tab_row_paints_the_same_tabs_after_a_narrow_bar_and_a_wide_one() {
    let (mut doc, _receiver) = built_strip(strip_tabs(), Some(7), 1000);
    doc.lay_out();
    let wide = attribute_values(&doc, "data-library-tab");
    resize_to(&mut doc, 420);
    let narrow = attribute_values(&doc, "data-library-tab");
    resize_to(&mut doc, 1000);
    let again = attribute_values(&doc, "data-library-tab");

    assert!(
        narrow.len() < wide.len(),
        "the narrow bar hid no tab, so the test proves nothing"
    );
    assert_eq!(
        again, wide,
        "the same width painted another row after a narrowing"
    );
}

/// Contract (`gui-library-tab-bar`, *The tab bar's menu holds the destinations
/// that do not fit*): a pick in the "+N" menu makes its destination current,
/// and the menu closes.
#[test]
fn a_pick_from_the_more_menu_opens_its_destination_and_closes_the_menu() {
    let (mut doc, receiver) = built_strip(strip_tabs(), Some(7), 1000);
    doc.lay_out();
    resize_to(&mut doc, 420);
    click(&mut doc, "[data-library-tabs-more-button]");
    assert!(
        presents(&doc, "[data-library-tabs-menu]"),
        "the more button opens the menu"
    );

    click(&mut doc, "[data-chooser-entry='5']");

    assert!(
        !presents(&doc, "[data-library-tabs-menu]"),
        "a pick closes the menu"
    );
    assert!(
        receiver.try_iter().any(|input| matches!(
            input,
            CoreInput::Library(GuiLibraryCommand::OpenDestination { position: 6 })
        )),
        "the pick opens its destination"
    );
}

/// Contract (`gui-tooltips` design D1, as the strip uses it): an icon-only tab
/// carries its full name as its tooltip, and the named current tab carries no
/// tooltip, because its name paints.
#[test]
fn an_icon_only_tab_names_itself_in_its_tooltip() {
    let (mut doc, _receiver) = built_strip(strip_tabs(), Some(2), 604);
    doc.lay_out();

    assert_eq!(
        attribute_of(&doc, "[data-library-tab='1']", "data-tooltip").as_deref(),
        Some("Movies"),
        "the icon-only tab names itself in its tooltip"
    );
    assert_eq!(
        attribute_of(&doc, "[data-library-tab='2']", "data-tooltip"),
        None,
        "the named current tab paints its name, so it has no tooltip"
    );
}
