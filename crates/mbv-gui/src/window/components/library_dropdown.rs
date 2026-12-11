//! The Library dropdown's shared presentation (gui-collection-dropdown design
//! D6, D8): the borderless trigger in CONTROL BASE's trigger pill and the
//! MENU popover under it. The collection dropdown, the view dropdown, the Mini
//! arrangement's destination dropdown, and the Shows Hero's season dropdown
//! supply the label, the entries, the hooks, and the callbacks; this component
//! owns no destination vocabulary and no selection rule. The collection
//! dropdown keeps its filter; the others omit it, so a view press replaces the
//! active entry and closes the popover.
//!
//! The trigger measures itself so a trailing-anchored popover shifts right when
//! its leading edge would leave the window; the measured shift rides the MENU's
//! placement and never a second popover.
//!
//! The dropdown paints the same box wherever it sits — the one trigger look
//! `assets/app.css`'s `trigger` pill carries, which is the Queue header's
//! dropdown box — and a consumer that names a group paints its static word
//! before the trigger (`heading`), so the trigger's own label stays the chosen
//! value alone.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::pill::{Pill, PillKind, PillTone};
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::MenuEntry;
use crate::window::components::popup::menu::{Menu, MenuFilter, MenuLook};
use crate::window::input::f32_from_f64;

/// The popover's width in logical pixels (`20rem` at the 16 px root).
const MENU_WIDTH_PX: f32 = 320.0;

/// The gap the popover keeps from the window's leading edge when it shifts
/// right to fit.
const MENU_EDGE_PX: f32 = 16.0;

/// How far right a trailing-anchored popover shifts so its leading edge stays
/// on screen: the trigger's right edge minus the popover's width is the
/// leading edge, and a leading edge left of the margin moves right to it.
fn trailing_shift(trigger_right: f32) -> f32 {
    (MENU_EDGE_PX - (trigger_right - MENU_WIDTH_PX)).max(0.0)
}

/// The props of the one dropdown presentation.
#[derive(Props, Clone, PartialEq)]
pub struct LibraryDropdownProps {
    /// The static word the band paints before the trigger, when the trigger's
    /// label is the choice's value alone (the Shows Hero's `Season`).
    #[props(default)]
    pub heading: Option<String>,
    /// The trigger's label, naming the active choice.
    pub label: String,
    /// Whether the popover paints.
    pub open: bool,
    /// The rows the open popover paints, in display order.
    pub entries: Vec<MenuEntry>,
    /// The dropdown's accessible name and the menu's accessible name.
    pub aria_label: &'static str,
    /// The trigger's test attribute.
    pub trigger_attr: &'static str,
    /// The popover's test attribute.
    pub menu_attr: &'static str,
    /// The filter row when the dropdown paints one.
    #[props(default)]
    pub filter: Option<MenuFilter>,
    /// Open or close the popover.
    pub on_toggle: Callback<()>,
    /// Select the row whose key the callback carries.
    pub on_select: Callback<String>,
    /// A press that landed on the dropdown's own surface.
    pub on_inside_press: Callback<()>,
    /// Whether the trigger sits at the wrapper's trailing edge and the popover
    /// anchors to the trigger's right. The collection and view dropdowns sit in
    /// the list header's trailing slot. The Mini arrangement's destination
    /// dropdown and the Shows Hero's season dropdown lead their bands instead,
    /// so a trigger that names `false` and its open popover both sit at the
    /// band's left edge.
    #[props(default = true)]
    pub align_end: bool,
}

/// The callbacks carry no painted fact, so the debug form names only the
/// values the dropdown paints.
impl std::fmt::Debug for LibraryDropdownProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryDropdownProps")
            .field("heading", &self.heading)
            .field("label", &self.label)
            .field("open", &self.open)
            .field("entries", &self.entries)
            .field("align_end", &self.align_end)
            .finish_non_exhaustive()
    }
}

/// The one trigger, popover, and row presentation.
#[component]
pub fn LibraryDropdown(props: LibraryDropdownProps) -> Element {
    let mut anchor: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let mut shift = use_signal(|| 0.0_f32);
    let open = props.open;
    let align_end = props.align_end;
    use_effect(use_reactive(
        &(open, align_end),
        move |(open, align_end)| {
            let mounted = anchor.cloned();
            spawn(async move {
                if !open || !align_end {
                    shift.set(0.0);
                    return;
                }
                let Some(event) = mounted else {
                    return;
                };
                let Ok(rect) = event.get_client_rect().await else {
                    return;
                };
                // A trigger with no laid-out width is unmeasured: leave the
                // popover on its anchor.
                if rect.width() <= 0.0 {
                    return;
                }
                shift.set(trailing_shift(f32_from_f64(rect.max_x())));
            });
        },
    ));
    // `0.0 - shift`, not `-shift`: a rest shift of zero paints `0`, not `-0`.
    let right = 0.0 - shift.cloned();
    let placement = if align_end {
        PopupPlacement {
            right: Some(format!("{right}px")),
            ..PopupPlacement::default()
        }
    } else {
        PopupPlacement {
            left: Some("0".to_owned()),
            ..PopupPlacement::default()
        }
    };
    // One flag paints both alignments: the wrapper justifies the trigger to the
    // flag's edge, and the popover anchors there — hung off the trigger's right
    // edge by `right` px, or led from the wrapper's edge at `0`.
    let justify = if align_end {
        "justify-end"
    } else {
        "justify-start"
    };
    let keys: Vec<String> = props
        .entries
        .iter()
        .map(|entry| entry.key.clone().unwrap_or_default())
        .collect();
    let on_select = props.on_select;
    let select = Callback::new(move |index: usize| {
        if let Some(key) = keys.get(index) {
            on_select.call(key.clone());
        }
    });
    let on_toggle = props.on_toggle;
    let on_inside_press = props.on_inside_press;
    let chevron = if open {
        ControlGlyph::ChevronUp
    } else {
        ControlGlyph::ChevronDown
    };
    let trigger_attrs = vec![
        Attribute::new(props.trigger_attr, "", None, false),
        Attribute::new(
            "aria-label",
            format!("Select {}", props.aria_label),
            None,
            false,
        ),
        Attribute::new("aria-haspopup", "menu", None, false),
        Attribute::new("aria-expanded", open.to_string(), None, false),
    ];
    let menu_attrs = vec![Attribute::new(props.menu_attr, "", None, false)];
    let label = props.label;
    let aria_label = props.aria_label;
    let heading = props.heading;
    let entries = props.entries;
    let filter = props.filter;
    rsx! {
        div {
            class: "relative flex min-w-0 flex-1 items-center {justify}",
            role: "group",
            "aria-label": "{aria_label}",
            style: "gap: 12px;",
            div {
                class: "relative flex min-w-0 items-center",
                style: "gap: 6px;",
                onmounted: move |event: Event<MountedData>| anchor.set(Some(event)),
                // A press on the dropdown's own surface never reaches the root's
                // every-press close: the trigger's own press would otherwise
                // close the popover and the click reopen it. It still runs the
                // consumer's inside press, as the wrapper did, so a trigger press
                // closes the Library row menu an open popover left behind.
                onpointerdown: move |event: PointerEvent| {
                    event.stop_propagation();
                    on_inside_press.call(());
                },
                // The group's static word leads the trigger, so the trigger's
                // own label stays the chosen value alone.
                if let Some(heading) = heading {
                    span {
                        class: "flex-none",
                        style: "color: var(--canvas-muted); font-size: 13px;",
                        "data-library-choice-heading": "",
                        "{heading}"
                    }
                }
                Pill {
                    label,
                    kind: PillKind::Trigger,
                    tone: PillTone::Neutral,
                    trail: Some(chevron),
                    press: Some(on_toggle),
                    attrs: trigger_attrs,
                }
                Menu {
                    look: MenuLook::Dropdown,
                    open,
                    placement,
                    label: Some(aria_label.to_owned()),
                    entries,
                    filter,
                    on_select: Some(select),
                    on_press: Some(on_inside_press),
                    attrs: menu_attrs,
                }
            }
        }
    }
}
