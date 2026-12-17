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
/// which the List mode rows keep too. It is not the tree's row padding, which
/// the tree band starts at: the panel's tabs line up with its own rows' right
/// edge, so the band stays on the scroller's 8 px line.
const BAND_INSET_PX: f32 = 8.0;

/// The gap between the band's controls, in logical pixels: the panel's own
/// rhythm, which no tree geometry names, so it is no tree gap.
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

/// The toolbar's box (design D3): its controls at the band's own gap, pushed to
/// the band's far edge.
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
         background: {}; --top-bar-control-height: {TAB_HEIGHT_PX}px;",
        ef_var(EfToken::Bg1),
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
                {hide_played}
                {mode}
            }
        }
    }
}

/// One summary tab (design D3): the category's word and the frame's count, on
/// the band tab the top bar paints, with the frame's active tab current. A press
/// asks the core to open the tab it names.
fn tab_control(tab: &GuiSummaryTabFrame, send: Callback<GuiSummaryAct>) -> Element {
    let (label, hook) = tab_word(tab.tab);
    let category = tab.tab;
    let onpress = Callback::new(move |()| send.call(GuiSummaryAct::SelectTab(category)));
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

/// One segmented control of the toolbar (design D3): the `label` names it, each
/// choice carries its own label, hook, current mark, and act, and a press asks
/// the core for the act its choice names. `segment_hook` names the control and
/// `choice_hook` each choice, so the two controls differ only in their choices.
fn segment_control(
    label: &str,
    segment_hook: &'static str,
    choice_hook: &'static str,
    choices: impl IntoIterator<Item = (String, String, bool, GuiSummaryAct)>,
    send: Callback<GuiSummaryAct>,
) -> Element {
    let choices: Vec<BarTab> = choices
        .into_iter()
        .map(|(choice_label, hook, current, act)| BarTab {
            label: choice_label.clone(),
            current,
            glyph: None,
            attrs: vec![
                Attribute::new(choice_hook, hook, None, false),
                Attribute::new("aria-label", choice_label, None, false),
            ],
            onpress: Callback::new(move |()| send.call(act.clone())),
        })
        .collect();
    rsx! {
        BarSegment {
            label: label.to_owned(),
            choices,
            attrs: vec![Attribute::new(segment_hook, "", None, false)],
        }
    }
}

/// The rolling-window switch (design D3): the frame's own `7d` / `14d` / `30d`
/// options as one segmented control, with the frame's active option current. A
/// press names the option's key as `SetWindow`.
fn window_control(switch: &GuiRowSwitchFrame, send: Callback<GuiSummaryAct>) -> Element {
    let choices = switch.options.iter().map(|option| {
        (
            option.label.clone(),
            option.key.as_str().to_owned(),
            option.active,
            GuiSummaryAct::SetWindow(option.key.clone()),
        )
    });
    segment_control(
        &switch.label,
        "data-summary-window-switch",
        "data-summary-window-option",
        choices,
        send,
    )
}

/// The Hide played toggle (design D3): painted only while the active tab
/// carries a played state, so Shows Upcoming — whose premieres have none —
/// offers none. A press asks for the state the toggle is not in.
fn hide_played_control(on: bool, send: Callback<GuiSummaryAct>) -> Element {
    let onpress = Callback::new(move |()| send.call(GuiSummaryAct::SetHidePlayed(!on)));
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
fn mode_control(mode: GuiSummaryMode, send: Callback<GuiSummaryAct>) -> Element {
    let choices = MODE_CHOICES.iter().map(|&(choice, label, hook)| {
        (
            label.to_owned(),
            hook.to_owned(),
            choice == mode,
            GuiSummaryAct::SetMode(choice),
        )
    });
    segment_control(
        MODE_SWITCH_LABEL,
        "data-summary-mode-switch",
        "data-summary-mode-option",
        choices,
        send,
    )
}
