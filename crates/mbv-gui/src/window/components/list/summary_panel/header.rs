//! The summary panel's header (design D6 of `gui-ui-refresh`): the fixed `34 px`
//! row carrying the destination's summary tabs on the left and its toolbar on
//! the right.
//!
//! The tabs are the frame's own, in the frame's order: one [`TypeRole::Label`]
//! word in the primary ink while it is active and in `grey2` at rest, with the
//! category's count in a [`TypeRole::SmallNumber`] pill on `bg2`. The active tab
//! carries the two pixel Library accent underline and its pill takes the accent's
//! tint (design D4), so the shelf's active tab reads as the destination's own.
//! The frame carries no label, so the window derives it from the category
//! ([`tab_word`]) — one word per category, the same on every destination.
//!
//! The toolbar is the controls the frame turns on, right-aligned in design D6's
//! order: the rolling-window switch where the tab offers one (Homevideos and
//! Podcasts Recent), the Hide played control as an `All | Unplayed` segmented
//! control while the tab carries a played state, the `Carousel | List` mode
//! switch, and — in Carousel mode alone — the strip's previous and next
//! controls. Every press is a [`GuiSummaryIntent`] through `CoreLink`, or one
//! step of the panel's shared strip ([`Strip`]), so the core resolves it against
//! the destination the window shows and the next frame paints the result back;
//! the header holds no state of its own.
//!
//! The band's look is the tree band's (design D3 of `library-summary-panel`):
//! the raised `--ef-bg1` surface the list's collection bands paint, so the
//! panel's header reads as the destination's own band and not as a second list
//! header.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowSwitchFrame;
use crate::bridge::frame::summary::{
    GuiSummaryFrame, GuiSummaryMode, GuiSummaryTab, GuiSummaryTabFrame,
};
use crate::bridge::intent::{GuiSummaryAct, GuiSummaryIntent};
use crate::window::channel::CoreLink;
use crate::window::components::bar::BarTab;
use crate::window::components::bar::tabs::BarSegment;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook};
use crate::window::sections::SectionRef;
use crate::window::theme::{EfToken, ef_var};
use crate::window::tokens::TypeRole;

use super::SUMMARY_HEADER_HEIGHT_PX;
use super::carousel::Strip;

/// The band's horizontal padding, in logical pixels: the panel's content line,
/// which the List mode rows keep too. It is not the tree's row padding, which
/// the tree band starts at: the panel's tabs line up with its own rows' right
/// edge, so the band stays on the scroller's 8 px line.
const BAND_INSET_PX: f32 = 8.0;

/// The gap between two summary tabs, in logical pixels (design D6).
const TAB_GAP_PX: f32 = 20.0;

/// The gap between a tab's word and its count pill, in logical pixels.
const TAB_WORD_GAP_PX: f32 = 6.0;

/// The gap between the band's controls, in logical pixels: the panel's own
/// rhythm, which no tree geometry names, so it is no tree gap.
const BAND_GAP_PX: f32 = 8.0;

/// The gap between the two step controls, in logical pixels (design D6).
const STEP_GAP_PX: f32 = 4.0;

/// The count pill's line, in logical pixels (design D6): its one line's height,
/// which is the pill's own height.
const PILL_LINE_PX: f32 = 18.0;

/// The count pill's padding either side of its line, in logical pixels.
const PILL_PAD_PX: f32 = 7.0;

/// The count pill's corner radius, in logical pixels: half its line, so it reads
/// as a pill (design D6).
const PILL_RADIUS_PX: f32 = 9.0;

/// The active tab's underline, in logical pixels (design D6).
const TAB_UNDERLINE_PX: f32 = 2.0;

/// One summary tab's box (design D6): the band's own height, so the active tab's
/// underline sits on the band's bottom edge, with its word and pill at the tab's
/// inner gap.
fn tab_button_style() -> String {
    format!(
        "position: relative; display: inline-flex; align-items: center; \
         gap: {TAB_WORD_GAP_PX}px; height: {SUMMARY_HEADER_HEIGHT_PX}px; padding: 0; \
         border: 0; background: transparent; cursor: pointer; flex: none;"
    )
}

/// The tab run's box (design D6): the tabs at their own gap, in the frame's
/// order.
fn tabs_style() -> String {
    format!(
        "display: flex; align-items: center; height: {SUMMARY_HEADER_HEIGHT_PX}px; \
         flex: none; gap: {TAB_GAP_PX}px;"
    )
}

/// The step controls' box (design D6): the two chevrons at their own gap.
fn steps_style() -> String {
    format!("display: flex; align-items: center; flex: none; gap: {STEP_GAP_PX}px;")
}

/// The active tab's underline (design D6): the accent's two pixels along the
/// tab's own bottom edge.
fn tab_underline_style() -> String {
    format!(
        "position: absolute; left: 0; right: 0; bottom: 0; height: {TAB_UNDERLINE_PX}px; \
         background: var(--library-accent);"
    )
}

/// The mode switch's accessible name (design D6).
const MODE_SWITCH_LABEL: &str = "Summary layout";

/// The played filter's accessible name.
const PLAYED_FILTER_LABEL: &str = "Played filter";

/// The played filter's two choices: whether played items stay shown (`All`) or
/// are filtered out (`Unplayed`), in the same segmented control the toolbar
/// uses for every other toggle.
const PLAYED_CHOICES: [(bool, &str, &str); 2] =
    [(false, "All", "all"), (true, "Unplayed", "unplayed")];

/// The mode switch's two choices (design D6): the mode, its accessible name,
/// and its hook's value.
const MODE_CHOICES: [(GuiSummaryMode, &str, &str); 2] = [
    (GuiSummaryMode::Carousel, "Carousel", "carousel"),
    (GuiSummaryMode::List, "List", "list"),
];

/// The toolbar's box (design D6): its controls at the band's own gap, pushed to
/// the band's far edge.
const TRAIL_STYLE: &str = concat!(
    "display: flex; align-items: center; justify-content: flex-end; flex: 1 1 0%; ",
    "min-width: 0; gap: 8px;",
);

/// The category's word and its hook (design D3 of `library-summary-panel`). The
/// frame carries no label, so the window names each category once: Recent is the
/// newest items, or the rolling window's; Upcoming is the premieres Shows holds
/// next; Favourites is the destination's own favourites.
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
    /// The strip's state, which the header's step controls move (design D6).
    pub strip: Strip,
}

/// The band (design D6): the tab run, then the toolbar pushed to the band's far
/// edge.
///
/// It is a component, so the frame's handle and the strip's state are its props
/// and the band holds its own scope: one core link clone and one send serve
/// every control, and a control's press carries only its act.
#[component]
pub(super) fn SummaryHeader(props: SummaryHeaderProps) -> Element {
    let frame = &*props.section;
    let strip = props.strip;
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
    // The strip's step controls paint in Carousel mode alone (design D6, spec
    // "List mode shows no stepping controls"): List mode has no strip to step.
    let steps = (frame.mode == GuiSummaryMode::Carousel).then(|| step_controls(strip));

    let band_style = format!(
        "height: {SUMMARY_HEADER_HEIGHT_PX}px; flex: none; display: flex; align-items: center; \
         gap: {BAND_GAP_PX}px; box-sizing: border-box; padding: 0 {BAND_INSET_PX}px; \
         background: {};",
        ef_var(EfToken::Bg1),
    );
    rsx! {
        div {
            "data-summary-header": "",
            style: "{band_style}",
            div {
                "data-summary-tabs": "",
                style: tabs_style(),
                for tab in tabs {
                    {tab}
                }
            }
            div {
                "data-summary-toolbar": "",
                style: TRAIL_STYLE,
                {window_switch}
                {hide_played}
                {mode}
                {steps}
            }
        }
    }
}

/// One summary tab (design D6): the category's word at [`TypeRole::Label`] in
/// the primary ink while it is active and in `grey2` at rest, its count in a
/// [`TypeRole::SmallNumber`] pill on `bg2`, and — while it is active — the
/// Library accent's underline and tint. A press asks the core to open the tab it
/// names.
fn tab_control(tab: &GuiSummaryTabFrame, send: Callback<GuiSummaryAct>) -> Element {
    let (word, hook) = tab_word(tab.tab);
    let category = tab.tab;
    let label = word.to_uppercase();
    let tone = if tab.active {
        ef_var(EfToken::Fg)
    } else {
        ef_var(EfToken::Grey2)
    };
    let label_style = format!("{} color: {tone};", TypeRole::Label.css());
    // The active tab's pill takes the Library accent's tint, which its primary
    // ink reads on (design D4); every other pill rests on `bg2`.
    let pill_fill = if tab.active {
        "var(--library-accent-tint)"
    } else {
        ef_var(EfToken::Bg2)
    };
    let pill_style = format!(
        "display: inline-flex; align-items: center; height: {PILL_LINE_PX}px; \
         padding: 0 {PILL_PAD_PX}px; border-radius: {PILL_RADIUS_PX}px; \
         line-height: {PILL_LINE_PX}px; background: {pill_fill}; color: {}; {}",
        ef_var(EfToken::Fg),
        TypeRole::SmallNumber.css(),
    );
    rsx! {
        button {
            "type": "button",
            style: tab_button_style(),
            "data-summary-tab": hook,
            "aria-current": tab.active.then_some("page"),
            onclick: move |_| send.call(GuiSummaryAct::SelectTab(category)),
            span { style: "{label_style}", "{label}" }
            span { "data-summary-count": "", style: "{pill_style}", "{tab.count}" }
            if tab.active {
                span {
                    "data-summary-tab-underline": "",
                    style: tab_underline_style(),
                }
            }
        }
    }
}

/// The strip's previous and next controls (design D6): the two 32 px bordered
/// chevrons at the toolbar's end, each one step of the panel's shared strip. A
/// control at a still edge paints disabled and sends nothing, because its step
/// would move neither the pick nor the window.
fn step_controls(strip: Strip) -> Element {
    rsx! {
        div {
            "data-summary-steps": "",
            style: steps_style(),
            IconButton {
                glyph: ControlGlyph::ChevronStepLeft,
                label: "Previous summary item".to_owned(),
                tooltip: "Previous item".to_owned(),
                look: IconButtonLook::SummaryStep,
                disabled: !strip.back,
                attrs: vec![Attribute::new("data-summary-prev", "", None, false)],
                onpress: Some(Callback::new(move |()| strip.step.call(false))),
            }
            IconButton {
                glyph: ControlGlyph::ChevronStepRight,
                label: "Next summary item".to_owned(),
                tooltip: "Next item".to_owned(),
                look: IconButtonLook::SummaryStep,
                disabled: !strip.forward,
                attrs: vec![Attribute::new("data-summary-next", "", None, false)],
                onpress: Some(Callback::new(move |()| strip.step.call(true))),
            }
        }
    }
}

/// One segmented control of the toolbar (design D6): the `label` names it, each
/// choice carries its own label, hook, current mark, and act, and a press asks
/// the core for the act its choice names. `segment_hook` names the control and
/// `choice_hook` each choice, so the controls differ only in their choices.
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
            mark: None,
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

/// The rolling-window switch (design D6): the frame's own `7d` / `14d` / `30d`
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

/// The played filter (design D6): painted only while the active tab carries a
/// played state, so Shows Upcoming — whose premieres have none — offers none.
/// The toolbar's one segmented control paints `All | Unplayed`, where `Unplayed`
/// is Hide played on.
fn hide_played_control(on: bool, send: Callback<GuiSummaryAct>) -> Element {
    let choices = PLAYED_CHOICES.iter().map(|&(choice, label, hook)| {
        (
            label.to_owned(),
            hook.to_owned(),
            choice == on,
            GuiSummaryAct::SetHidePlayed(choice),
        )
    });
    segment_control(
        PLAYED_FILTER_LABEL,
        "data-summary-hide-played",
        "data-summary-played-option",
        choices,
        send,
    )
}

/// The Carousel / List mode switch (design D6): one segmented control over the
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
