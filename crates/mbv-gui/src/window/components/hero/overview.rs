//! The Hero's overview (`gui-library-first-layout` design D4): the item's
//! cleaned overview text, at most six lines until a press shows it in full.
//!
//! The cut is the shared wrapped cut (`truncate::cut_lines`): the text wraps at
//! the block's own measured width — the text block reports its width through an
//! `onresize` handler — and a collapsed Hero paints the text cut to the six
//! lines, ending in `…`. That same cut of the whole text decides the control: it
//! paints only while the text needs more than the six lines, so the painter
//! never reads the height of the text it cut. The expanded fact is the Library's
//! window state, keyed by the Hero's item: the Hero (`hero.rs`) settles it
//! whenever it paints another item, so a new pick shows the new overview cut
//! even while this part does not paint.
//!
//! No line clamp and no transition: Blitz has no `-webkit-line-clamp`, and no
//! width or height animates. The box keeps its `max-height` and hidden overflow
//! as the clip for the frames before it reports its width.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowKey;
use crate::window::components::hero::frame::own;
use crate::window::library::state::LibraryState;
use crate::window::truncate::{TextStyle, cut_lines};

/// The text's font size, in CSS pixels (change `gui-ui-refresh` design D1): the
/// canvas's 13 px description.
const OVERVIEW_FONT_PX: f32 = 13.0;

/// The text's weight (design D1): the canvas's light description.
const OVERVIEW_WEIGHT: f32 = 300.0;

/// The text's line height, in CSS pixels (design D1): the canvas's 21 px line.
const OVERVIEW_LINE_HEIGHT_PX: f32 = 21.0;

/// The lines the cut shows.
const OVERVIEW_CUT_LINES: u16 = 6;

/// The overview text's look (design D2 of `gui-hero-design-polish`): the
/// artboard's body text, at the size, weight, and leading the cut measures it
/// at.
fn overview_style() -> String {
    format!(
        "margin: 0; font-size: {OVERVIEW_FONT_PX}px; font-weight: {OVERVIEW_WEIGHT}; line-height: {OVERVIEW_LINE_HEIGHT_PX}px; color: var(--canvas-muted);"
    )
}

/// The cut height, in CSS pixels: the cut's lines at the text's line height.
const OVERVIEW_CUT_HEIGHT_PX: f32 = OVERVIEW_CUT_LINES as f32 * OVERVIEW_LINE_HEIGHT_PX;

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
    let expanded = library.hero_overview_expanded(props.item.as_ref());
    // The text block's measured width, in CSS pixels: the block reports it on
    // every resize, so the cut follows the text at the pane's width.
    let mut width = use_signal(|| 0.0_f64);
    // The whole overview cut to the cut's lines, over the face, size, and weight
    // it paints at: `None` while it fits the cut, or before the box reports.
    let cut = cut_lines(
        &props.text,
        &TextStyle::sans(OVERVIEW_FONT_PX, OVERVIEW_WEIGHT),
        width.cloned(),
        usize::from(OVERVIEW_CUT_LINES),
    );
    // The control shows only while the whole text runs past the cut — the cut of
    // the whole overview says so, never the height of the text it painted.
    let past_the_cut = cut.is_some();
    let painted = if expanded {
        props.text.clone()
    } else {
        cut.unwrap_or_else(|| props.text.clone())
    };
    let item = props.item.clone();
    let style = overview_style();
    let cut_style = if expanded {
        style.clone()
    } else {
        format!("{style} max-height: {OVERVIEW_CUT_HEIGHT_PX}px; overflow: hidden;")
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
                    style: "{style}",
                    onresize: move |event: Event<ResizeData>| {
                        let Ok(border) = event.data().get_border_box_size() else {
                            return;
                        };
                        let measured = border.width;
                        if (*width.peek() - measured).abs() > 0.5 {
                            width.set(measured);
                        }
                    },
                    "{painted}"
                }
            }
            if past_the_cut {
                button {
                    "type": "button",
                    style: "{CONTROL_STYLE}",
                    onclick: move |_| {
                        let expanded = library.hero_overview_expanded(item.as_ref());
                        library.set_hero_overview(item.as_ref(), !expanded);
                    },
                    ..vec![Attribute::new(own(props.attr, "overview-toggle"), control_wire, None, false)],
                    "{control}"
                }
            }
        }
    }
}
