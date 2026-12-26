//! BAR BASE's tab strips (`gui-component-architecture` design D1, D10, D12):
//! the top bar's destination tabs, and a segmented control's tabs.
//!
//! The top bar's strip is one row (`gui-library-tab-bar`). [`layout`] picks
//! which tabs paint, how their names paint, and which tabs move into the "+N"
//! menu. The strip measures its own width, and the layout runs on that width.
//! The "+N" button and its card sit beside the tab run, not in it, so the run's
//! clip never cuts the card.
//!
//! The tabs paint through CONTROL BASE's [`Tab`]: the bar kind is the destination
//! tab, and the segment kind is one radio of a segmented control.

mod layout;
#[cfg(test)]
mod tests;

use dioxus_html::input_data::MouseButton;
use dioxus_native::prelude::*;

use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::pill::{Pill, PillKind};
use crate::window::components::control::tab::{Tab, TabKind};
use crate::window::components::popup::menu::entry::{MenuEntry, MenuIcon};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::layout::width_resize;
use crate::window::truncate::{TextStyle, fit_text, text_width};

use layout::{NameWidth, TabNames, tab_layout};

/// The icon a menu row paints, in CSS pixels.
const MENU_ICON: u16 = 18;

/// One tab of a strip.
#[derive(Debug, Clone, PartialEq)]
pub struct BarTab {
    /// The tab's visible label, or the accessible name of a tab that paints a
    /// glyph instead.
    pub label: String,
    /// Whether this tab is the picked one.
    pub current: bool,
    /// The glyph the tab paints in place of its visible label, which stays its
    /// accessible name; the label paints when this is `None`.
    pub glyph: Option<ControlGlyph>,
    /// The glyph the tab paints before its visible label, in the tab's ink; the
    /// tab's measure counts it, and a tab without one paints its label alone.
    pub lead: Option<ControlGlyph>,
    /// A press on the tab.
    pub onpress: Callback<()>,
    /// The tab's own attributes: its position marker and its accessible name.
    pub attrs: Vec<Attribute>,
}

/// The "+N" menu of a strip: the button's facts and the card's.
#[derive(Debug, Clone, PartialEq)]
pub struct BarTabsMenu {
    /// Whether the card is open.
    pub open: bool,
    /// A press on the "+N" button: it opens or closes the card.
    pub toggle: Callback<()>,
    /// Closes the card: a pick, and a strip with no tab left in the menu.
    pub close: Callback<()>,
}

/// The top bar's destination tab strip.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct BarTabsProps {
    /// The tabs, in the frame's catalog order.
    pub tabs: Vec<BarTab>,
    /// The "+N" menu's facts: the button's press and the card's open state.
    pub menu: BarTabsMenu,
    /// The strip's own attributes: its markers.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The name widths of `labels`, at the two weights a tab paints (500, and 600
/// while current). Measured at the strip's own type size.
fn name_widths(labels: &[&str]) -> Vec<NameWidth> {
    labels
        .iter()
        .map(|label| NameWidth {
            rest: text_width(label, &name_style(false)),
            current: text_width(label, &name_style(true)),
        })
        .collect()
}

/// The accessible name of the "+N" button: "1 more library", "5 more libraries".
fn more_name(count: usize) -> String {
    let noun = if count == 1 { "library" } else { "libraries" };
    format!("{count} more {noun}")
}

/// The text style a tab name paints in: 13 px, at weight 600 while current.
fn name_style(current: bool) -> TextStyle {
    TextStyle::sans(13.0, if current { 600.0 } else { 500.0 })
}

/// A tab as the strip paints it this frame: its label, icon, and cut name.
struct PaintedTab {
    /// The tab's position in the catalog, which keys it.
    position: usize,
    label: String,
    current: bool,
    glyph: Option<ControlGlyph>,
    lead: Option<ControlGlyph>,
    cut: Option<String>,
    onpress: Callback<()>,
    attrs: Vec<Attribute>,
}

/// The painted tabs of `layout`, in paint order. A named tab shows its icon and
/// its name; an icon-only tab shows its icon, and its tooltip gives the name.
fn painted_tabs(tabs: &[BarTab], visible: &[usize], mode: TabNames) -> Vec<PaintedTab> {
    visible
        .iter()
        .map(|&position| {
            let tab = &tabs[position];
            let named = match mode {
                TabNames::All => true,
                TabNames::Current | TabNames::CurrentCut(_) => tab.current,
                TabNames::None => false,
            };
            let cut = match mode {
                TabNames::CurrentCut(width) if tab.current => {
                    Some(fit_text(&tab.label, &name_style(true), f64::from(width)))
                }
                _ => None,
            };
            PaintedTab {
                position,
                label: tab.label.clone(),
                current: tab.current,
                glyph: if named { None } else { tab.lead },
                lead: if named { tab.lead } else { None },
                cut,
                onpress: tab.onpress,
                attrs: tab.attrs.clone(),
            }
        })
        .collect()
}

/// The top bar's tab strip: the tabs that fit, the "+N" button for the rest, and
/// the card the button opens.
#[component]
pub fn BarTabs(props: BarTabsProps) -> Element {
    // The strip's own width is the room the layout works in. The strip takes its
    // width from its flex slot, not from its content, so a wider bar is seen.
    let room = use_signal(|| 0.0_f32);
    let room_resize = width_resize(room);
    let labels: Vec<&str> = props.tabs.iter().map(|tab| tab.label.as_str()).collect();
    let names = name_widths(&labels);
    let current = props.tabs.iter().position(|tab| tab.current);
    let layout = tab_layout(room.cloned(), &names, current);
    let hidden = layout.hidden.clone();
    let menu = props.menu;
    // A strip that shows every tab has no card to hold, so its open fact clears
    // here, in an effect, and not during the render.
    let close = menu.close;
    let no_hidden = hidden.is_empty();
    use_effect(use_reactive(
        (&no_hidden, &menu.open),
        move |(no_hidden, open)| {
            if no_hidden && open {
                close.call(());
            }
        },
    ));
    let painted = painted_tabs(&props.tabs, &layout.visible, layout.names);
    let hidden_tabs: Vec<BarTab> = hidden.iter().map(|&i| props.tabs[i].clone()).collect();
    let count = hidden_tabs.len();
    let entries: Vec<MenuEntry> = hidden
        .iter()
        .zip(&hidden_tabs)
        .map(|(&position, tab)| MenuEntry {
            // The chooser names its rows by key: the row carries the strip index
            // the layout hid, as the painted tabs do.
            key: Some(position.to_string()),
            label: tab.label.clone(),
            icon: tab.lead.map(|glyph| MenuIcon::new(glyph, MENU_ICON)),
            ..MenuEntry::default()
        })
        .collect();
    let on_select = Callback::new(move |index: usize| {
        if let Some(tab) = hidden_tabs.get(index) {
            tab.onpress.call(());
        }
        close.call(());
    });
    let toggle = menu.toggle;
    let mut attrs = vec![Attribute::new("data-bar-tabs", "", None, false)];
    attrs.extend(props.attrs);
    rsx! {
        div {
            class: "flex items-center",
            onresize: room_resize,
            ..attrs,
            div {
                "data-bar-tabs-run": "",
                for tab in painted {
                    Tab {
                        key: "{tab.position}",
                        label: tab.label,
                        current: tab.current,
                        kind: TabKind::Bar,
                        glyph: tab.glyph,
                        lead: tab.lead,
                        cut: tab.cut,
                        attrs: tab.attrs,
                        onpress: tab.onpress,
                    }
                }
            }
            if count > 0 {
                // The wrapper stops a primary press before the strip's own
                // handler, so the press that opens the card is not an outside
                // press (as the Search scope trigger's press is not).
                div {
                    "data-library-tabs-more": "",
                    onpointerdown: move |event: PointerEvent| {
                        if matches!(event.data.trigger_button(), Some(MouseButton::Primary)) {
                            event.stop_propagation();
                        }
                    },
                    Pill {
                        label: format!("+{count}"),
                        kind: PillKind::Nav,
                        trail: Some(if menu.open {
                            ControlGlyph::ChevronUp
                        } else {
                            ControlGlyph::ChevronDown
                        }),
                        press: Some(toggle),
                        attrs: vec![
                            Attribute::new("aria-label", more_name(count), None, false),
                            Attribute::new("aria-haspopup", "menu", None, false),
                            Attribute::new("aria-expanded", menu.open.to_string(), None, false),
                            Attribute::new("data-library-tabs-more-button", "", None, false),
                        ],
                    }
                    if menu.open {
                        Menu {
                            look: MenuLook::Chooser,
                            label: Some("More libraries".to_owned()),
                            entries,
                            on_select: Some(on_select),
                            // The card stops a press inside itself, so the
                            // strip's outside press does not close it first.
                            on_press: Some(Callback::new(|()| {})),
                            attrs: vec![Attribute::new("data-library-tabs-menu", "", None, false)],
                        }
                    }
                }
            }
        }
    }
}

/// A segmented control: one tab per choice, the picked one filled.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct BarSegmentProps {
    /// The segmented control's accessible name.
    pub label: String,
    /// The choices, in paint order.
    pub choices: Vec<BarTab>,
    /// The control's own attributes: its markers.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

/// The segmented control.
#[component]
pub fn BarSegment(props: BarSegmentProps) -> Element {
    let mut attrs = vec![
        Attribute::new("data-control-group", "segmented", None, false),
        Attribute::new("role", "radiogroup", None, false),
    ];
    attrs.extend(props.attrs);
    let label = props.label;
    rsx! {
        div { "aria-label": "{label}", ..attrs,
            for choice in props.choices {
                {
                    let label = choice.label.clone();
                    let current = choice.current;
                    let glyph = choice.glyph;
                    let attrs = choice.attrs.clone();
                    let onpress = choice.onpress;
                    rsx! {
                        Tab {
                            label,
                            current,
                            kind: TabKind::Segment,
                            glyph,
                            lead: None,
                            attrs,
                            onpress,
                        }
                    }
                }
            }
        }
    }
}
