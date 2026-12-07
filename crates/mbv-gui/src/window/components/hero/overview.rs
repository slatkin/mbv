//! The Hero's overview (`gui-library-first-layout` design D4): the item's
//! cleaned overview text, at most six lines until a press shows it in full.
//!
//! The cut is a box whose height stops at the six lines' height; the text
//! block inside it reports its own full height through an `onresize` handler
//! (the `truncate.rs` / `natural_size.rs` measure), so the control paints only
//! while the text runs past the cut, and a cut box still hears the height it
//! hides. The expanded fact is the Library's window state, keyed by the Hero's
//! item, and the Hero drops it as soon as it paints another item, so a new
//! pick shows the new overview cut.
//!
//! No line clamp and no transition: Blitz has no `-webkit-line-clamp`, and no
//! width or height animates.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowKey;
use crate::window::components::hero::frame::own;
use crate::window::library::state::LibraryState;

/// The overview text's look (design D2 of `gui-hero-design-polish`): the
/// artboard's body text.
const OVERVIEW_STYLE: &str =
    "margin: 0; font-size: 14px; line-height: 1.5; color: var(--canvas-muted);";

/// The text's line height, in CSS pixels: the look's 14 px at its 1.5 line
/// spacing.
const OVERVIEW_LINE_HEIGHT_PX: f32 = 21.0;

/// The lines the cut shows.
const OVERVIEW_CUT_LINES: f32 = 6.0;

/// The cut height, in CSS pixels: the cut's lines at the text's line height.
const OVERVIEW_CUT_HEIGHT_PX: f32 = OVERVIEW_CUT_LINES * OVERVIEW_LINE_HEIGHT_PX;

/// The control's look: the label style of the Hero's own sections, as one
/// pressable word under the text.
const CONTROL_STYLE: &str = "font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.08em; text-transform: uppercase; color: var(--canvas-source); background: none; border: 0; padding: 0; cursor: pointer;";

/// The props of the overview (the `LibraryHeroOverview` props, in order).
#[derive(Props, Debug, Clone, PartialEq)]
pub(in crate::window::components::hero) struct LibraryHeroOverviewProps {
    /// The cleaned overview text.
    pub text: String,
    /// The destination's attribute prefix: empty for Music, as in `shows` or
    /// `emby` for the rest.
    pub attr: &'static str,
    /// The Hero's item key: the item the expanded fact is keyed by, `None`
    /// while the section names no picked row.
    pub item: Option<GuiRowKey>,
}

/// The Hero's overview: the text at the six-line cut, with the control that
/// shows the rest and cuts it again.
#[component]
pub(in crate::window::components::hero) fn LibraryHeroOverview(
    props: LibraryHeroOverviewProps,
) -> Element {
    let library = consume_context::<LibraryState>();
    // A new pick shows the new overview cut (design D4): the expanded fact
    // names the item it showed, so the Hero drops it as soon as it paints
    // another item — and a later pick of the former item is cut again.
    let settle_library = library.clone();
    use_effect(use_reactive(&props.item, move |item| {
        settle_library.settle_hero_overview_item(item.as_ref());
    }));
    let expanded = library.hero_overview_expanded(props.item.as_ref());
    // The text block's own height, in CSS pixels: the block reports it on
    // every resize, so the control follows the text at the pane's width.
    let mut full_height = use_signal(|| 0.0_f64);
    // The control shows only while the text runs past the cut.
    let past_the_cut = full_height() > f64::from(OVERVIEW_CUT_HEIGHT_PX) + 0.5;
    let press_library = library;
    let item = props.item.clone();
    let on_press = Callback::new(move |()| {
        let expanded = press_library.hero_overview_expanded(item.as_ref());
        press_library.set_hero_overview(item.as_ref(), !expanded);
    });
    let cut_style = if expanded {
        OVERVIEW_STYLE.to_owned()
    } else {
        format!("{OVERVIEW_STYLE} max-height: {OVERVIEW_CUT_HEIGHT_PX}px; overflow: hidden;")
    };
    let control = if expanded { "Show less" } else { "Show more" };
    let control_wire = if expanded { "less" } else { "more" };

    rsx! {
        div {
            class: "flex flex-col",
            style: "gap: 8px;",
            ..vec![Attribute::new(own(props.attr, "overview"), "", None, false)],
            div {
                style: "{cut_style}",
                div {
                    style: "{OVERVIEW_STYLE}",
                    onresize: move |event: Event<ResizeData>| {
                        let Ok(border) = event.data().get_border_box_size() else {
                            return;
                        };
                        let measured = border.height;
                        if (*full_height.peek() - measured).abs() > 0.5 {
                            full_height.set(measured);
                        }
                    },
                    "{props.text}"
                }
            }
            if past_the_cut {
                button {
                    "type": "button",
                    style: "{CONTROL_STYLE}",
                    onclick: move |_| on_press.call(()),
                    ..vec![Attribute::new(own(props.attr, "overview-toggle"), control_wire, None, false)],
                    "{control}"
                }
            }
        }
    }
}
