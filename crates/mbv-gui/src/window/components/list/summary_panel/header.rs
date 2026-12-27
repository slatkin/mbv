//! The summary panel's header (design D3 of `library-summary-panel`): the fixed
//! `32 px` band carrying the destination's summary tabs on the left and its
//! toolbar on the right.
//!
//! The tabs are the frame's own, in the frame's order: one band-styled label
//! and count per [`GuiSummaryTabFrame`], matching the tree's collection band
//! typography (`12 px` uppercase mono label at `0.14 em` tracking with an
//! `11 px` mono count beside it). The active tab highlights its label in the
//! tree band's open green tone (`--ef-green`) rather than adopting the top
//! destination tab bar's accent pill. The frame carries no label, so the
//! window derives it from the category ([`tab_word`]) — one word per category,
//! the same on every destination.
//!
//! The toolbar is the three controls the frame turns on: the rolling-window
//! switch where the tab offers one (Homevideos and Podcasts Recent), the plain
//! Unplayed switch while the tab carries a played state, and the plain
//! Carousel / List Lucide icon controls. Every press is a [`GuiSummaryIntent`]
//! through `CoreLink`, so the core resolves it against the destination the
//! window shows and the next frame paints the result back; the band holds no
//! state of its own.
//!
//! The band paints `--ef-bg1` (`#2e383c`) with a `2 px` `--canvas-source`
//! (`#7fbbb3`) bottom border inside its `32 px` height.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowSwitchFrame;
use crate::bridge::frame::summary::{
    GuiSummaryFrame, GuiSummaryMode, GuiSummaryTab, GuiSummaryTabFrame,
};
use crate::bridge::intent::{GuiSummaryAct, GuiSummaryIntent};
use crate::window::channel::CoreLink;
use crate::window::components::bar::BarTab;
use crate::window::components::bar::tabs::BarSegment;
use crate::window::icons::{GalleryHorizontal, List};
use crate::window::sections::SectionRef;
use crate::window::theme::{EfToken, canvas_var, ef_var};

use super::SUMMARY_HEADER_HEIGHT_PX;

/// The band's horizontal padding, in logical pixels: the panel's content line,
/// which the List mode rows keep too. It is not the tree's row padding, which
/// the tree band starts at: the panel's tabs line up with its own rows' right
/// edge, so the band stays on the scroller's 8 px line.
const BAND_INSET_PX: f32 = 8.0;

/// The gap between the band's controls, in logical pixels: the panel's own
/// rhythm, which no tree geometry names, so it is no tree gap.
const BAND_GAP_PX: f32 = 8.0;

/// The bottom rule along the tab row's lower edge, in logical pixels: sits
/// inside `SUMMARY_HEADER_HEIGHT_PX` via `border-box`.
const BAND_RULE_PX: f32 = 2.0;

/// The band tab label's font size, in CSS pixels: the shelf tabs' 11 px.
const TAB_LABEL_FONT_PX: f32 = 11.0;

/// The band tab label's weight: the shelf tabs' 500.
const TAB_LABEL_WEIGHT: f32 = 500.0;

/// The band tab label's letter spacing, in em: the tree collection band's
/// `0.14 em` tracking.
const TAB_LABEL_TRACKING_EM: f32 = 0.14;

/// The band tab count's font size, in CSS pixels: the tree collection band's
/// mono 11 px.
const TAB_COUNT_FONT_PX: f32 = 11.0;

/// One summary tab button's box: plain band text with no tab-bar border or
/// underline, keeping a comfortable hit box inside the `32 px` band.
const TAB_BUTTON_STYLE: &str = concat!(
    "display: inline-flex; align-items: center; gap: 6px; height: 24px; ",
    "padding: 0 6px; border: 0; border-radius: 4px; background: transparent; ",
    "cursor: pointer; flex: none;",
);

/// The Unplayed switch's dot diameter, in logical pixels.
const UNPLAYED_DOT_PX: u16 = 8;

/// The Unplayed switch's off-state ring stroke width, in logical pixels.
const UNPLAYED_RING_STROKE: f32 = 1.5;

/// The Unplayed switch's off-state ring radius (`(8 - 1.5) / 2`), keeping the
/// stroke flush inside the 8 px viewBox.
const UNPLAYED_RING_RADIUS: f32 = 3.25;

/// The Unplayed switch's on-state solid dot radius (`8 / 2`).
const UNPLAYED_DOT_RADIUS: f32 = 4.0;

/// The Unplayed switch's tooltip and accessible name.
const UNPLAYED_LABEL: &str = "Unplayed only";

/// The Unplayed switch button: plain control with no background or border, at
/// least 24 px high so nothing shifts between off and on states.
const UNPLAYED_BUTTON_STYLE: &str = concat!(
    "display: inline-flex; align-items: center; gap: 6px; height: 24px; ",
    "padding: 0; border: 0; background: none; cursor: pointer; flex: none;",
);

/// The Carousel / List icon size, in CSS pixels.
const MODE_ICON_PX: u16 = 16;

/// The mode switch's accessible name (design D3).
const MODE_SWITCH_LABEL: &str = "Summary layout";

/// The mode switch's two choices (design D3): the mode, its tooltip /
/// accessible name, and its hook's value.
const MODE_CHOICES: [(GuiSummaryMode, &str, &str); 2] = [
    (GuiSummaryMode::Carousel, "Carousel", "carousel"),
    (GuiSummaryMode::List, "List", "list"),
];

/// The Carousel / List icon group: two 16 px icons 10 px apart.
const MODE_GROUP_STYLE: &str = "display: flex; align-items: center; gap: 10px; flex: none;";

/// One plain Carousel / List icon button: no background or border, 24 px tall.
const MODE_BUTTON_STYLE: &str = concat!(
    "display: inline-flex; align-items: center; justify-content: center; ",
    "width: 16px; height: 24px; padding: 0; border: 0; background: none; ",
    "cursor: pointer; flex: none;",
);

/// The plain controls' group (Unplayed switch + view icons): 24 px apart.
const PLAIN_CONTROLS_STYLE: &str = "display: flex; align-items: center; gap: 24px; flex: none;";

/// The toolbar's box (design D3): its controls pushed to the band's far edge.
const TRAIL_STYLE: &str = concat!(
    "display: flex; align-items: center; justify-content: flex-end; flex: 1 1 0%; ",
    "min-width: 0; gap: 8px;",
);

/// The category's word and its hook (design D3). The frame carries no label, so
/// the window names each category once: Recent is the newest items, or the
/// rolling window's; Upcoming is the premieres Shows holds next; Favourites is
/// the destination's own favourites.
fn tab_word(tab: GuiSummaryTab) -> (&'static str, &'static str) {
    match tab {
        GuiSummaryTab::Recent => ("Recent", "recent"),
        GuiSummaryTab::Upcoming => ("Upcoming", "upcoming"),
        GuiSummaryTab::Favourites => ("Favourites", "favourites"),
    }
}

/// The shared uppercase tab text style for tab labels and the Unplayed switch.
fn tab_label_style(tone: &str) -> String {
    format!(
        "font-family: var(--font-mono); font-size: {TAB_LABEL_FONT_PX}px; \
         font-weight: {TAB_LABEL_WEIGHT}; letter-spacing: {TAB_LABEL_TRACKING_EM}em; \
         color: {tone};"
    )
}

/// The props of the summary panel's header.
#[derive(Props, Debug, Clone, PartialEq)]
pub(super) struct SummaryHeaderProps {
    /// The neutral summary frame whose band the header paints.
    pub section: SectionRef<GuiSummaryFrame>,
}

/// The band (design D3): the tab strip, then the toolbar pushed to the band's
/// far edge.
///
/// It is a component, so the frame's handle is its one prop and the band holds
/// its own scope: one core link clone and one send serve every control, and a
/// control's press carries only its act.
#[component]
pub(super) fn SummaryHeader(props: SummaryHeaderProps) -> Element {
    let frame = &*props.section;
    let link = consume_context::<CoreLink>();
    let send = use_callback(move |act: GuiSummaryAct| {
        link.summary(GuiSummaryIntent { act });
    });

    let tabs: Vec<Element> = frame
        .tabs
        .iter()
        .map(|tab| tab_control(tab, send))
        .collect();
    let window_switch = frame
        .window_switch
        .as_ref()
        .map(|switch| window_control(switch, send));
    let hide_played = frame.hide_played.map(|on| hide_played_control(on, send));
    let mode = mode_control(frame.mode, send);

    let band_style = format!(
        "height: {SUMMARY_HEADER_HEIGHT_PX}px; flex: none; display: flex; align-items: center; \
         gap: {BAND_GAP_PX}px; box-sizing: border-box; padding: 0 {BAND_INSET_PX}px; \
         background: {}; border-bottom: {BAND_RULE_PX}px solid {};",
        ef_var(EfToken::Bg1),
        canvas_var("source"),
    );
    rsx! {
        div {
            "data-summary-header": "",
            style: "{band_style}",
            for tab in tabs {
                {tab}
            }
            div {
                "data-summary-toolbar": "",
                style: TRAIL_STYLE,
                {window_switch}
                div {
                    style: PLAIN_CONTROLS_STYLE,
                    {hide_played}
                    {mode}
                }
            }
        }
    }
}

/// One summary tab (design D3): the category's upper-cased word and its count
/// in the tree band's typography, highlighting the active tab's text colour in
/// `--ef-green` instead of painting top-bar tab chrome. A press asks the core
/// to open the tab it names.
fn tab_control(tab: &GuiSummaryTabFrame, send: Callback<GuiSummaryAct>) -> Element {
    let (word, hook) = tab_word(tab.tab);
    let category = tab.tab;
    let label = word.to_uppercase();
    let tone = if tab.active {
        ef_var(EfToken::Green)
    } else {
        ef_var(EfToken::Fg)
    };
    let label_style = tab_label_style(tone);
    let count_style = format!(
        "font-family: var(--font-mono); font-size: {TAB_COUNT_FONT_PX}px; \
         font-weight: 400; letter-spacing: 0; font-variant-numeric: tabular-nums; color: {};",
        ef_var(EfToken::Fg)
    );
    rsx! {
        button {
            "type": "button",
            style: TAB_BUTTON_STYLE,
            "data-summary-tab": hook,
            "aria-current": tab.active.then_some("page"),
            onclick: move |_| send.call(GuiSummaryAct::SelectTab(category)),
            span { style: "{label_style}", "{label}" }
            span { style: "{count_style}", "{tab.count}" }
        }
    }
}

/// The rolling-window switch (design D3): the frame's own `7d` / `14d` / `30d`
/// options as one segmented control, with the frame's active option current. A
/// press names the option's key as `SetWindow`.
fn window_control(switch: &GuiRowSwitchFrame, send: Callback<GuiSummaryAct>) -> Element {
    let choices: Vec<BarTab> = switch
        .options
        .iter()
        .map(|option| {
            let key = option.key.clone();
            BarTab {
                label: option.label.clone(),
                current: option.active,
                glyph: None,
                lead: None,
                attrs: vec![
                    Attribute::new("data-summary-window-option", key.as_str(), None, false),
                    Attribute::new("aria-label", option.label.clone(), None, false),
                ],
                onpress: Callback::new(move |()| send.call(GuiSummaryAct::SetWindow(key.clone()))),
            }
        })
        .collect();
    rsx! {
        BarSegment {
            label: switch.label.clone(),
            choices,
            attrs: vec![Attribute::new("data-summary-window-switch", "", None, false)],
        }
    }
}

/// The Unplayed switch: painted only while the active tab carries a played
/// state, so Shows Upcoming — whose premieres have none — offers none. Off
/// paints an 8 px `1.5 px` ring and `"UNPLAYED"` in `--ef-fg`; on paints a
/// solid 8 px dot and `"UNPLAYED"` in `--ef-green`, with fixed geometry so
/// nothing shifts.
fn hide_played_control(on: bool, send: Callback<GuiSummaryAct>) -> Element {
    let tone = if on {
        ef_var(EfToken::Green)
    } else {
        ef_var(EfToken::Fg)
    };
    let label_style = tab_label_style(tone);
    let next = !on;
    let dot = if on {
        rsx! {
            svg {
                xmlns: "http://www.w3.org/2000/svg",
                width: "{UNPLAYED_DOT_PX}",
                height: "{UNPLAYED_DOT_PX}",
                view_box: "0 0 8 8",
                fill: "currentColor",
                stroke: "none",
                style: "color: {tone}; flex: none;",
                "aria-hidden": "true",
                "data-summary-unplayed-dot": "solid",
                circle { cx: "4", cy: "4", r: "{UNPLAYED_DOT_RADIUS}" }
            }
        }
    } else {
        rsx! {
            svg {
                xmlns: "http://www.w3.org/2000/svg",
                width: "{UNPLAYED_DOT_PX}",
                height: "{UNPLAYED_DOT_PX}",
                view_box: "0 0 8 8",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "{UNPLAYED_RING_STROKE}",
                style: "color: {tone}; flex: none;",
                "aria-hidden": "true",
                "data-summary-unplayed-dot": "ring",
                circle { cx: "4", cy: "4", r: "{UNPLAYED_RING_RADIUS}" }
            }
        }
    };
    rsx! {
        button {
            "type": "button",
            "role": "switch",
            "aria-checked": if on { "true" } else { "false" },
            "aria-label": UNPLAYED_LABEL,
            "data-tooltip": UNPLAYED_LABEL,
            "data-summary-hide-played": if on { "on" } else { "off" },
            style: UNPLAYED_BUTTON_STYLE,
            onclick: move |_| send.call(GuiSummaryAct::SetHidePlayed(next)),
            {dot}
            span { style: "{label_style}", "UNPLAYED" }
        }
    }
}

/// The Carousel / List mode switch: two plain 16 px Lucide icon controls
/// (`gallery-horizontal` and `list`) 10 px apart, active in `--ef-green` and
/// inactive in `--ef-fg`.
fn mode_control(mode: GuiSummaryMode, send: Callback<GuiSummaryAct>) -> Element {
    rsx! {
        div {
            "role": "radiogroup",
            "aria-label": MODE_SWITCH_LABEL,
            "data-summary-mode-switch": "",
            style: MODE_GROUP_STYLE,
            for (choice, label, hook) in MODE_CHOICES {
                {mode_button(choice, label, hook, choice == mode, send)}
            }
        }
    }
}

/// One plain mode icon button (`Carousel` or `List`): fixed 16 × 24 px hit
/// box, no background or border, and tooltip naming the view.
fn mode_button(
    choice: GuiSummaryMode,
    label: &'static str,
    hook: &'static str,
    active: bool,
    send: Callback<GuiSummaryAct>,
) -> Element {
    let tone = if active {
        ef_var(EfToken::Green)
    } else {
        ef_var(EfToken::Fg)
    };
    let icon = match choice {
        GuiSummaryMode::Carousel => rsx! {
            GalleryHorizontal {
                size: MODE_ICON_PX,
                color: tone.to_owned(),
                aria_hidden: true,
            }
        },
        GuiSummaryMode::List => rsx! {
            List {
                size: MODE_ICON_PX,
                color: tone.to_owned(),
                aria_hidden: true,
            }
        },
    };
    rsx! {
        button {
            "type": "button",
            "role": "radio",
            "aria-checked": if active { "true" } else { "false" },
            "aria-label": label,
            "data-tooltip": label,
            "data-summary-mode-option": hook,
            style: MODE_BUTTON_STYLE,
            onclick: move |_| send.call(GuiSummaryAct::SetMode(choice)),
            {icon}
        }
    }
}
