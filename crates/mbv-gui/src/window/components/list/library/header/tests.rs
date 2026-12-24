//! Headless tests of the list header: a destination's frame names the Service,
//! and the header paints that Service's own mark (task 8.5 of
//! `add-subsonic-service`); and the title line's trailing group paints in the
//! order the `gui-client` requirement names, with the List layout switch
//! offering the three layouts and marking the active one (task 3.4 of
//! `gui-library-first-layout`). Each test builds the header in a headless
//! document and reads the parts' hooks; no window opens and nothing reaches
//! the core.

use std::sync::Arc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiChoiceFrame, GuiChoiceId, GuiChoiceKey, GuiChoiceMarkFrame, GuiHeaderSwitchFrame,
    GuiHeaderSwitchOptionFrame, GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame,
    GuiListHeadingFrame, GuiListId, GuiListRefreshFrame, GuiListShape, GuiServiceMarkFrame,
};
use crate::bridge::intent::GuiListAct;
use crate::core_thread::CoreInput;
use crate::gui_core::{GuiListLayout, GuiListSort, GuiListSortFrame, GuiSortTarget};
use crate::window::channel::CoreLink;
use crate::window::input::f32_from_f64;
use crate::window::list_states::ListStates;
use crate::window::sections::SectionRef;
use crate::window::test_fixture::{PointerKind, pointer, poll_until_idle};

use super::LibraryListHeader;

/// The title line's five parts, in the order the `gui-client` requirement
/// names them, by each part's own hook.
const TITLE_LINE: [&str; 5] = [
    "data-library-list-mark",
    "data-library-refresh",
    "data-library-layout-switch",
    "data-library-choice-trigger",
    "data-library-sort-control",
];

/// The List layout switch's every choice.
const CHOICE: &str = "[data-library-layout-choice]";

/// The switch's one current choice: the segment's radio state and its current
/// fill.
const CURRENT_CHOICE: &str =
    "[data-library-layout-choice][aria-checked=\"true\"][data-control-current]";

/// A header whose heading is `mark` alone: the destination's Service mark and
/// no control.
fn mark_header(mark: GuiServiceMarkFrame) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Mark { mark, name: None },
        sort: None,
        layout: None,
        columns: Vec::new(),
        choices: Vec::new(),
        filter: None,
        refresh: GuiListRefreshFrame::None,
        view_switch: None,
    }
}

/// A header that paints the title line's whole trailing group: the refresh
/// control, the List layout switch in the Large list layout, one collection
/// dropdown, and the sort control.
fn full_header() -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Mark {
            mark: GuiServiceMarkFrame::Emby,
            name: None,
        },
        sort: Some(GuiListSortFrame {
            target: GuiSortTarget::Library(0),
            active: GuiListSort::Title,
            choices: vec![GuiListSort::Title],
        }),
        layout: Some(GuiListLayout::Large),
        columns: Vec::new(),
        choices: vec![GuiChoiceFrame {
            id: GuiChoiceId::new("collection"),
            label: "Collection".to_owned(),
            mark: GuiChoiceMarkFrame::Radio,
            filter: None,
            entries: Vec::new(),
        }],
        filter: None,
        refresh: GuiListRefreshFrame::Idle,
        view_switch: None,
    }
}

/// The list frame that carries `header`.
fn frame(header: GuiListHeaderFrame) -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new("library-list"),
        shape: GuiListShape::Flat,
        selected: None,
        header: Box::new(header),
        rows: Arc::from(Vec::new()),
        letters: None,
        notice: None,
        open_seed: None,
        reveal: None,
    }
}

/// A document whose root mounts the header of `frame`, and the channel the
/// header's acts arrive on.
fn mounted(frame: GuiListFrame) -> (DioxusDocument, mpsc::Receiver<CoreInput>) {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            move |frame: GuiListFrame| {
                provide_context(CoreLink::new(tx.clone()));
                provide_context(ListStates::new());
                let section = SectionRef::new(frame.clone());
                rsx! { LibraryListHeader { section } }
            },
            frame,
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    (doc, rx)
}

/// The act the core link received, if any.
fn sent_act(rx: &mpsc::Receiver<CoreInput>) -> Option<GuiListAct> {
    match rx.try_recv().ok()? {
        CoreInput::List(intent) => Some(intent.act),
        _ => None,
    }
}

/// The `attribute` values of the nodes `selector` matches, in paint order.
fn values(doc: &DioxusDocument, selector: &str, attribute: &str) -> Vec<String> {
    let dom = doc.inner();
    let Ok(nodes) = dom.query_selector_all(selector) else {
        return Vec::new();
    };
    nodes
        .into_iter()
        .filter_map(|id| dom.get_node(id))
        .filter_map(|node| node.attr(attribute.into()).map(str::to_owned))
        .collect()
}

/// The texts of the nodes `selector` matches, in paint order.
fn texts(doc: &DioxusDocument, selector: &str) -> Vec<String> {
    let dom = doc.inner();
    let Ok(nodes) = dom.query_selector_all(selector) else {
        return Vec::new();
    };
    nodes
        .into_iter()
        .filter_map(|id| dom.get_node(id))
        .map(blitz_dom::Node::text_content)
        .collect()
}

/// The title line's painted parts, in document order: whichever hook of
/// [`TITLE_LINE`] each painted node carries.
fn title_line(doc: &DioxusDocument) -> Vec<String> {
    let selector = TITLE_LINE.map(|part| format!("[{part}]")).join(", ");
    let dom = doc.inner();
    let Ok(nodes) = dom.query_selector_all(&selector) else {
        return Vec::new();
    };
    nodes
        .into_iter()
        .filter_map(|id| dom.get_node(id))
        .filter_map(|node| {
            TITLE_LINE
                .into_iter()
                .find(|part| node.attr((*part).into()).is_some())
                .map(str::to_owned)
        })
        .collect()
}

/// Contract (task 8.5 of `add-subsonic-service`): a destination's header paints
/// its own Service's mark, so a Subsonic destination resolves the Subsonic mark
/// and an Emby destination still resolves its own.
#[rstest]
#[case::subsonic(GuiServiceMarkFrame::Subsonic, "subsonic")]
#[case::emby(GuiServiceMarkFrame::Emby, "emby")]
fn a_destination_header_paints_its_own_service_mark(
    #[case] mark: GuiServiceMarkFrame,
    #[case] slug: &str,
) {
    let (doc, _core) = mounted(frame(mark_header(mark)));
    assert_eq!(
        values(&doc, "[data-library-list-mark]", "data-library-list-mark"),
        vec![slug.to_owned()]
    );
}

/// Contract (user request 2026-12-08): the heading paints the destination's
/// library name beside the mark, and a mark with no name paints the Service's
/// own name.
#[test]
fn a_named_mark_paints_the_destination_name_beside_the_mark() {
    let mut header = mark_header(GuiServiceMarkFrame::Emby);
    header.heading = GuiListHeadingFrame::Mark {
        mark: GuiServiceMarkFrame::Emby,
        name: Some("Sci-Fi Movies".to_owned()),
    };
    let (named, _core) = mounted(frame(header));
    assert_eq!(
        values(
            &named,
            "[data-library-list-mark-name]",
            "data-library-list-mark-name"
        ),
        vec![String::new()],
        "the name span carries its hook"
    );
    assert_eq!(
        texts(&named, "[data-library-list-mark-name]"),
        ["Sci-Fi Movies"],
        "the heading did not paint the library name beside the mark"
    );

    let (unnamed, _core) = mounted(frame(mark_header(GuiServiceMarkFrame::Emby)));
    assert_eq!(
        texts(&unnamed, "[data-library-list-mark-name]"),
        ["Emby"],
        "a mark with no name did not paint the Service's own"
    );
}

/// Contract (task 3.4 of `gui-library-first-layout`): the title line paints the
/// Service mark, then the refresh control, then the List layout switch, then
/// the collection dropdown trigger, then the sort control.
#[test]
fn the_title_line_paints_its_parts_in_the_named_order() {
    let (doc, _core) = mounted(frame(full_header()));
    assert_eq!(title_line(&doc), TITLE_LINE);
}

/// The heading line's parts a filtering list paints, by each part's own hook:
/// the heading, the `/` filter, and one control.
const FILTERING_LINE: [&str; 3] = [
    "data-library-list-mark",
    "data-library-filter",
    "data-library-refresh",
];

/// A header that paints a filter beside its heading, as every filtering Library
/// list does.
fn filtering_header() -> GuiListHeaderFrame {
    let mut header = full_header();
    header.filter = Some(GuiListFilterFrame {
        placeholder: "Filter items".to_owned(),
        label: "Filter library".to_owned(),
        search: false,
        value: None,
    });
    header
}

/// Contract (user request 2026-12-11): the `/` filter paints on the heading
/// line, inside the band, between the heading and the control group, so the list
/// paints no row of its own for the filter.
#[test]
fn the_filter_paints_on_the_heading_line_between_the_heading_and_the_controls() {
    let (doc, _core) = mounted(frame(filtering_header()));
    let dom = doc.inner();
    let selector = FILTERING_LINE.map(|part| format!("[{part}]")).join(", ");
    let nodes = dom
        .query_selector_all(&selector)
        .expect("the selector is valid");

    let painted: Vec<&str> = nodes
        .into_iter()
        .filter_map(|id| dom.get_node(id))
        .filter_map(|node| {
            FILTERING_LINE
                .into_iter()
                .find(|part| node.attr((*part).into()).is_some())
        })
        .collect();
    assert_eq!(
        painted, FILTERING_LINE,
        "the filter did not paint between the heading and the controls"
    );
    assert_eq!(
        values(
            &doc,
            "[data-bar=\"list-header\"] [data-library-filter]",
            "data-library-filter"
        ),
        vec![String::new()],
        "the filter painted outside the heading band"
    );
}

/// Contract (task 3.4, design D7): the List layout switch paints the three
/// layouts in the requirement's order, names each choice for a screen reader,
/// and marks the frame's own layout as its only current choice.
#[test]
fn the_layout_switch_paints_its_choices_and_marks_the_active_layout() {
    let (doc, _core) = mounted(frame(full_header()));
    assert_eq!(
        values(&doc, CHOICE, "data-library-layout-choice"),
        ["compact", "large", "thumbnails"]
    );
    assert_eq!(
        values(&doc, CHOICE, "aria-label"),
        ["Compact list", "Large list", "Thumbnails"]
    );
    assert_eq!(
        values(&doc, CURRENT_CHOICE, "data-library-layout-choice"),
        ["large"]
    );
}

/// A header that paints the refresh control and a two-option view switch whose
/// `Grouped` option is the active one.
fn switching_header() -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        refresh: GuiListRefreshFrame::Idle,
        view_switch: Some(GuiHeaderSwitchFrame {
            id: GuiChoiceId::new("view-mode"),
            label: "View".to_owned(),
            options: vec![
                GuiHeaderSwitchOptionFrame {
                    key: GuiChoiceKey::new("grouped"),
                    label: "Grouped".to_owned(),
                    active: true,
                },
                GuiHeaderSwitchOptionFrame {
                    key: GuiChoiceKey::new("flat"),
                    label: "Flat".to_owned(),
                    active: false,
                },
            ],
        }),
        ..mark_header(GuiServiceMarkFrame::Emby)
    }
}

/// Contract (change `movies-grouped-tree-view` design D3): the view switch
/// paints directly after the refresh control, with one choice per option and
/// the frame's active option as its only current choice.
#[test]
fn the_view_switch_paints_after_the_refresh_control_and_marks_the_active_option() {
    let (doc, _core) = mounted(frame(switching_header()));

    assert_eq!(
        values(
            &doc,
            "[data-library-view-choice]",
            "data-library-view-choice"
        ),
        ["grouped", "flat"]
    );
    assert_eq!(
        values(
            &doc,
            "[data-library-view-choice][aria-checked=\"true\"][data-control-current]",
            "data-library-view-choice"
        ),
        ["grouped"]
    );
    assert_eq!(
        values(
            &doc,
            "[data-library-refresh] ~ [data-library-view-switch]",
            "aria-label"
        ),
        ["View"],
        "the switch did not follow the refresh control"
    );
}

/// Contract (design D3): pressing an option sends `Choose` with the switch's id
/// and the option's key, and nothing else.
#[test]
fn pressing_a_view_switch_option_sends_choose_with_its_key() {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            move |frame: GuiListFrame| {
                provide_context(CoreLink::new(tx.clone()));
                provide_context(ListStates::new());
                let section = SectionRef::new(frame.clone());
                rsx! { LibraryListHeader { section } }
            },
            frame(switching_header()),
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(600, 200, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    doc.inner.borrow_mut().resolve(0.0);
    let node = doc
        .inner()
        .query_selector("[data-library-view-choice=\"flat\"]")
        .expect("the selector is valid")
        .expect("the header paints the option");
    let rect = doc
        .inner()
        .get_client_bounding_rect(node)
        .expect("the option is laid out");
    let x = f32_from_f64(rect.x + rect.width / 2.0);
    let y = f32_from_f64(rect.y + rect.height / 2.0);

    doc.handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
    doc.handle_ui_event(pointer(PointerKind::Down, x, y, MouseEventButtons::Primary));
    doc.handle_ui_event(pointer(PointerKind::Up, x, y, MouseEventButtons::None));
    poll_until_idle(&mut doc);

    assert_eq!(
        sent_act(&rx),
        Some(GuiListAct::Choose(
            GuiChoiceId::new("view-mode"),
            GuiChoiceKey::new("flat")
        )),
        "the option's press sent the wrong act"
    );
}
