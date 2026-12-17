//! The summary panel's header (design D3 of `library-summary-panel`): the fixed
//! `32 px` band carrying the destination's summary tabs on the left and its
//! toolbar on the right.
//!
//! The tabs are the frame's own, in the frame's order: one CONTROL BASE tab per
//! [`GuiSummaryTabFrame`], labelled with the category's word and its count. The
//! frame carries no label, so the window derives it from the category
//! ([`tab_word`]) — one word per category, the same on every destination.
//!
//! The toolbar is the three controls the frame turns on: the rolling-window
//! switch where the tab offers one (Homevideos and Podcasts Recent), the Hide
//! played toggle while the tab carries a played state, and the Carousel / List
//! mode switch. Every press is a [`GuiSummaryIntent`] through `CoreLink`, so the
//! core resolves it against the destination the window shows and the next frame
//! paints the result back; the band holds no state of its own.
//!
//! The band's look is the tree band's (design D3): the raised `--ef-bg1` surface
//! the list's collection bands paint, so the panel's header reads as the
//! destination's own band and not as a second list header.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowSwitchFrame;
use crate::bridge::frame::summary::{
    GuiSummaryFrame, GuiSummaryMode, GuiSummaryTab, GuiSummaryTabFrame,
};
use crate::bridge::intent::{GuiSummaryAct, GuiSummaryIntent};
use crate::window::channel::CoreLink;
use crate::window::components::bar::BarTab;
use crate::window::components::bar::tabs::BarSegment;
use crate::window::components::control::switch::Switch;
use crate::window::components::control::tab::{Tab, TabKind};
use crate::window::sections::SectionRef;
use crate::window::theme::{EfToken, ef_var};

use super::SUMMARY_HEADER_HEIGHT_PX;

/// The band's horizontal padding, in logical pixels: the panel's content line,
/// which the List mode rows keep too.
const BAND_INSET_PX: f32 = 8.0;

/// The gap between the band's controls, in logical pixels.
const BAND_GAP_PX: f32 = 8.0;

/// The band tab's height, in CSS pixels: short of the band's own, so the tab
/// sits inside the band rather than filling it.
const TAB_HEIGHT_PX: u16 = 26;

/// The mode switch's accessible name (design D3).
const MODE_SWITCH_LABEL: &str = "Summary layout";

/// The Hide played toggle's visible name (design D3).
const HIDE_PLAYED_LABEL: &str = "Hide played";

/// The mode switch's two choices (design D3): the mode, its accessible name,
/// and its hook's value.
const MODE_CHOICES: [(GuiSummaryMode, &str, &str); 2] = [
    (GuiSummaryMode::Carousel, "Carousel", "carousel"),
    (GuiSummaryMode::List, "List", "list"),
];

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

/// The band: the tab strip, then the toolbar pushed to the band's far edge.
pub(super) fn summary_header(section: &SectionRef<GuiSummaryFrame>) -> Element {
    let frame = &**section;
    let link = consume_context::<CoreLink>();

    let tabs: Vec<Element> = frame
        .tabs
        .iter()
        .map(|tab| tab_control(tab, &link))
        .collect();
    let window_switch = frame
        .window_switch
        .as_ref()
        .map(|switch| window_control(switch, &link));
    let hide_played = frame.hide_played.map(|on| hide_played_control(on, &link));
    let mode = mode_control(frame.mode, &link);

    let band_style = format!(
        "height: {SUMMARY_HEADER_HEIGHT_PX}px; flex: none; display: flex; align-items: center; \
         gap: {BAND_GAP_PX}px; box-sizing: border-box; padding: 0 {BAND_INSET_PX}px; \
         background: {}; --top-bar-control-height: {TAB_HEIGHT_PX}px;",
        ef_var(EfToken::Bg1),
    );
    let trail_style = format!(
        "display: flex; align-items: center; justify-content: flex-end; flex: 1 1 0%; \
         min-width: 0; gap: {BAND_GAP_PX}px;"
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
                style: "{trail_style}",
                {window_switch}
                {hide_played}
                {mode}
            }
        }
    }
}

/// One summary tab (design D3): the category's word and the frame's count, on
/// the band tab the top bar paints, with the frame's active tab current. A press
/// asks the core to open the tab it names.
fn tab_control(tab: &GuiSummaryTabFrame, link: &CoreLink) -> Element {
    let (label, hook) = tab_word(tab.tab);
    let category = tab.tab;
    let press_link = CoreLink::clone(link);
    let onpress = Callback::new(move |()| {
        press_link.summary(GuiSummaryIntent {
            act: GuiSummaryAct::SelectTab(category),
        });
    });
    rsx! {
        Tab {
            label: format!("{label} {}", tab.count),
            current: tab.active,
            kind: TabKind::Bar,
            attrs: vec![Attribute::new("data-summary-tab", hook, None, false)],
            onpress,
        }
    }
}

/// The rolling-window switch (design D3): the frame's own `7d` / `14d` / `30d`
/// options as one segmented control, with the frame's active option current. A
/// press names the option's key as `SetWindow`.
fn window_control(switch: &GuiRowSwitchFrame, link: &CoreLink) -> Element {
    let choices = switch
        .options
        .iter()
        .map(|option| {
            let key = option.key.clone();
            let press_link = CoreLink::clone(link);
            BarTab {
                label: option.label.clone(),
                current: option.active,
                glyph: None,
                attrs: vec![
                    Attribute::new(
                        "data-summary-window-option",
                        option.key.as_str(),
                        None,
                        false,
                    ),
                    Attribute::new("aria-label", option.label.clone(), None, false),
                ],
                onpress: Callback::new(move |()| {
                    press_link.summary(GuiSummaryIntent {
                        act: GuiSummaryAct::SetWindow(key.clone()),
                    });
                }),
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

/// The Hide played toggle (design D3): painted only while the active tab
/// carries a played state, so Shows Upcoming — whose premieres have none —
/// offers none. A press asks for the state the toggle is not in.
fn hide_played_control(on: bool, link: &CoreLink) -> Element {
    let press_link = CoreLink::clone(link);
    let onpress = Callback::new(move |()| {
        press_link.summary(GuiSummaryIntent {
            act: GuiSummaryAct::SetHidePlayed(!on),
        });
    });
    rsx! {
        Switch {
            label: HIDE_PLAYED_LABEL.to_owned(),
            checked: on,
            attrs: vec![Attribute::new("data-summary-hide-played", "", None, false)],
            onpress,
        }
    }
}

/// The Carousel / List mode switch (design D3): one segmented control over the
/// two modes, the frame's own mode current. A press asks the core to paint the
/// panel in the mode it names.
fn mode_control(mode: GuiSummaryMode, link: &CoreLink) -> Element {
    let choices = MODE_CHOICES
        .iter()
        .map(|&(choice, label, hook)| {
            let press_link = CoreLink::clone(link);
            BarTab {
                label: label.to_owned(),
                current: choice == mode,
                glyph: None,
                attrs: vec![
                    Attribute::new("data-summary-mode-option", hook, None, false),
                    Attribute::new("aria-label", label.to_owned(), None, false),
                ],
                onpress: Callback::new(move |()| {
                    press_link.summary(GuiSummaryIntent {
                        act: GuiSummaryAct::SetMode(choice),
                    });
                }),
            }
        })
        .collect();
    rsx! {
        BarSegment {
            label: MODE_SWITCH_LABEL.to_owned(),
            choices,
            attrs: vec![Attribute::new("data-summary-mode-switch", "", None, false)],
        }
    }
}
