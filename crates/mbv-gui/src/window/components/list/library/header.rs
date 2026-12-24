//! LIBRARY LIST's header (design D4, D6, D7, D10): the heading line, the
//! destination's trailing control group, and the `/` filter field under both.
//!
//! The heading line is BAR BASE's `list-header` look. Its title slot carries
//! the frame's heading — a Service mark or Home's text title — and its trailing
//! slots carry the control group: the refresh control, the List layout switch,
//! the dropdowns, and the sort control. The frame decides which of them paint
//! (design D6), so a list with no sort paints none.
//!
//! Every control sends a [`GuiListAct`] for this list (design D7): the header
//! controls as [`GuiListAct::Header`], and a dropdown entry as
//! [`GuiListAct::Choose`], so no control names a destination. The dropdowns are
//! MENU data — the trigger and the popover are the shared [`LibraryDropdown`] —
//! and the sort control is one segmented control over the frame's choices, the
//! group's rightmost item.
//!
//! The filter field under the band is FIELD BASE's. Its text is the list's own
//! (design D11), and its open fact is the list state's: the field takes the
//! keyboard while the list's filter is open, and closes keeping the text when it
//! loses it, as Enter does.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{
    GuiChoiceEntryFrame, GuiChoiceFrame, GuiChoiceKey, GuiChoiceMarkFrame, GuiHeaderSwitchFrame,
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiServiceMarkFrame,
};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct, GuiListIntent};
use crate::gui_core::{GuiListLayout, GuiListSortFrame};
use crate::window::channel::CoreLink;
use crate::window::components::bar::{
    Bar, BarField, BarIcon, BarInk, BarLook, BarMark, BarMenu, BarSegmentProps, BarSlot, BarTab,
    BarText,
};
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButtonLook, IconButtonTone};
use crate::window::components::field::look::FieldLook;
use crate::window::components::library_dropdown::LibraryDropdownProps;
use crate::window::components::list::viewport::reset_scroll_top;
use crate::window::components::popup::menu::MenuFilter;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuMark, chosen_flags};
use crate::window::list_states::{ListState, ListStates};
use crate::window::sections::SectionRef;
use crate::window::service_mark::ServiceMark;

use super::rows::filter_match;

/// The heading band's wrapper: the band at the list column's own padding, whose
/// left inset is the rows' own 8 px text inset, so the heading starts on the
/// rows' line.
const BAND_STYLE: &str = "padding: 14px 16px 10px 8px;";

/// The filter field's hooks: the frame's hover hook and the input's own hook.
fn filter_attrs() -> Vec<Attribute> {
    vec![Attribute::new("data-hover-frame", "", None, false)]
}

/// The props of the list's header band.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct LibraryListHeaderProps {
    /// The frame whose header facts the band paints.
    pub section: SectionRef<GuiListFrame>,
}

/// The heading band and its filter field (design D4, D6): the frame's header
/// facts, over the list's own state and acts. A frame that carries no filter
/// fact paints no field, so the Search results and a Hero body list keep the
/// band they paint today.
///
/// The band is its own component, so the panel that stacks it over the summary
/// panel and the list re-renders for a new section alone while the band alone
/// re-renders for the list state it reads (design D11).
#[component]
pub fn LibraryListHeader(props: LibraryListHeaderProps) -> Element {
    let states = consume_context::<ListStates>();
    let frame = &*props.section;
    let id = frame.id.clone();
    let state = states.state(&id);
    // The band's acts (design D7): one act for this list, and a sort returns
    // the list to its first row as the old painters did (gui-flat-list-sort
    // design D7) — the offset is the window's own.
    let sort_states = states.clone();
    let send = use_callback({
        let link = consume_context::<CoreLink>();
        let id = id.clone();
        move |act: GuiListAct| {
            if matches!(act, GuiListAct::Header(GuiListHeaderAct::Sort(_))) {
                reset_scroll_top(sort_states.store(&id));
            }
            link.list(GuiListIntent::new(id.clone(), act));
        }
    });
    let header = &frame.header;
    // A frame that carries no heading and no control paints no band at all: the
    // Search results' frame is the one such list, and the results dropdown it
    // rides paints no heading line (task 6.4c).
    if !paints_band(header) {
        return rsx! {};
    }
    // The core's own field text (change `add-opds-ebook-reader`, design D4): a
    // searched catalog's query. The window mirrors it while the field is closed,
    // so a press that ends the search — a mode pill, the Back control — empties
    // the box the query was typed in, and a closed box never shows a query the
    // list does not answer. An open field is the reader's own draft and is never
    // overwritten.
    if let Some(value) = header
        .filter
        .as_ref()
        .and_then(|filter| filter.value.clone())
        && !state.filter_open
    {
        states.mirror(&id, |state| state.filter = value);
    }
    let state = states.state(&id);
    let heading = heading_slot(&header.heading);
    let trail = trail_slots(header, &state, &id, &states, send);
    // The filter rides the heading line (user request 2026-12-11): it takes the
    // line's middle, between the heading and the control group.
    let filter = header
        .filter
        .as_ref()
        .map(|filter| filter_slot(filter, &state, &states, &id, send));
    rsx! {
        div {
            class: "flex flex-none flex-col",
            style: "{BAND_STYLE}",
            "data-library-list-header": "",
            Bar { look: BarLook::ListHeader, lead: vec![heading], title: filter, trail }
        }
    }
}

/// Whether the header band paints anything (design D4, D6): a text heading, a
/// Service mark, or one of its controls. The Search results' frame carries an
/// empty title and every control off, so its list paints the card's rows alone,
/// as the results dropdown did before LIBRARY LIST painted it (task 6.4c).
fn paints_band(header: &GuiListHeaderFrame) -> bool {
    let titled = match &header.heading {
        GuiListHeadingFrame::Title(title) => !title.is_empty(),
        GuiListHeadingFrame::Mark { .. } => true,
    };
    titled
        || header.sort.is_some()
        || header.layout.is_some()
        || header.view_switch.is_some()
        || !header.choices.is_empty()
        || header.filter.is_some()
        || header.refresh.paints()
}

/// The heading's slot (design D6): a Service mark, or Home's text title.
fn heading_slot(heading: &GuiListHeadingFrame) -> BarSlot {
    match heading {
        GuiListHeadingFrame::Mark { mark, name } => {
            let mark = service_mark(*mark);
            let name = name.clone().unwrap_or_else(|| mark.label().to_owned());
            BarSlot::Mark(BarMark::named(mark, name))
        }
        GuiListHeadingFrame::Title(title) => BarSlot::Text(
            BarText::ink(title.clone(), BarInk::Heading).attrs(vec![Attribute::new(
                "data-library-list-title",
                "",
                None,
                false,
            )]),
        ),
    }
}

/// The window's mark for a frame's Service mark (design D6).
fn service_mark(mark: GuiServiceMarkFrame) -> ServiceMark {
    match mark {
        GuiServiceMarkFrame::Home => ServiceMark::Home,
        GuiServiceMarkFrame::Emby => ServiceMark::Emby,
        GuiServiceMarkFrame::Audiobookshelf => ServiceMark::Audiobookshelf,
        GuiServiceMarkFrame::Subsonic => ServiceMark::Subsonic,
        GuiServiceMarkFrame::Rss => ServiceMark::Rss,
        GuiServiceMarkFrame::Feed(platform) => ServiceMark::Feed(platform),
    }
}

/// The trailing control group (design D6): the refresh control, the List layout
/// switch, the dropdowns in the frame's order, and the sort control.
fn trail_slots(
    header: &GuiListHeaderFrame,
    state: &ListState,
    id: &GuiListId,
    states: &ListStates,
    send: Callback<GuiListAct>,
) -> Vec<BarSlot> {
    let mut trail = Vec::new();
    if header.refresh.paints() {
        trail.push(BarSlot::Icon(BarIcon {
            glyph: ControlGlyph::Refresh,
            label: "Refresh".to_owned(),
            tooltip: "Refresh".to_owned(),
            look: IconButtonLook::Header,
            tone: IconButtonTone::Look,
            // The refresh glyph spins while the destination's refresh is in
            // flight (gui-list-header-buttons design D7): the frame carries the
            // fact, and the section build fills it.
            spin: header.refresh.in_flight(),
            disabled: false,
            onpress: Some(Callback::new(move |()| {
                send.call(GuiListAct::Header(GuiListHeaderAct::Refresh));
            })),
            onsecondary: None,
            attrs: vec![Attribute::new("data-library-refresh", "", None, false)],
        }));
    }
    if let Some(switch) = header.view_switch.as_ref() {
        trail.push(view_switch_control(switch, send));
    }
    if let Some(layout) = header.layout {
        trail.push(layout_control(layout, send));
    }
    for choice in &header.choices {
        trail.push(BarSlot::Menu(BarMenu::new(choice_dropdown(
            choice, state, id, states, send,
        ))));
    }
    if let Some(sort) = header.sort.as_ref() {
        trail.push(sort_control(sort, send));
    }
    trail
}

/// One dropdown (design D6, D7): the frame's entries as MENU data, with the
/// list's own open fact and filter text, and a press that sends the chosen
/// entry's key. The frame carries the mark its entries paint and, on a selector
/// that narrows, the filter row above them. The WORKSPACE level's header band
/// paints the same dropdowns for its body frame's choices.
fn choice_dropdown(
    choice: &GuiChoiceFrame,
    state: &ListState,
    id: &GuiListId,
    states: &ListStates,
    send: Callback<GuiListAct>,
) -> LibraryDropdownProps {
    let open = state.choice.as_ref() == Some(&choice.id);
    let toggle_states = states.clone();
    let toggle_id = id.clone();
    let choice_id = choice.id.clone();
    let on_toggle = Callback::new(move |()| {
        toggle_states.toggle_choice(&toggle_id, &choice_id);
    });
    let select_states = states.clone();
    let select_id = id.clone();
    let select_choice = choice.id.clone();
    let select_mark = choice.mark;
    let on_select = Callback::new(move |key: String| {
        send.call(GuiListAct::Choose(
            select_choice.clone(),
            GuiChoiceKey::new(key),
        ));
        // A radio closes the popover on its pick: one entry is marked and the
        // pick is done. A checkbox keeps it open, so the selection checks and
        // unchecks several collections in one pass (design D6).
        if select_mark == GuiChoiceMarkFrame::Radio {
            select_states.set_choice(&select_id, None);
        }
    });
    let filter_states = states.clone();
    let filter_id = id.clone();
    let filter = open.then(|| {
        choice.filter.as_ref().map(|row| MenuFilter {
            value: state.choice_filter.clone(),
            placeholder: Some(row.placeholder.clone()),
            on_input: Callback::new(move |text: String| {
                filter_states.set_choice_filter(&filter_id, text);
            }),
            attrs: vec![Attribute::new(
                "data-library-choice-filter",
                "",
                None,
                false,
            )],
        })
    });
    LibraryDropdownProps {
        label: choice.label.clone(),
        open,
        entries: choice_entries(choice, &state.choice_filter),
        aria_label: "List filter",
        trigger_attr: "data-library-choice-trigger",
        menu_attr: "data-library-choice-menu",
        filter: filter.flatten(),
        on_toggle,
        on_select,
        on_inside_press: Callback::new(|()| {}),
        align_end: true,
    }
}

/// The rows an open dropdown paints (design D6): one entry per choice whose
/// label the filter row's text keeps, marked as the frame's checked fact and
/// mark kind say.
fn choice_entries(choice: &GuiChoiceFrame, filter: &str) -> Vec<MenuEntry> {
    choice
        .entries
        .iter()
        .filter(|entry| filter_match(&entry.label, filter))
        .map(
            |GuiChoiceEntryFrame {
                 key,
                 label,
                 checked,
             }| MenuEntry {
                label: label.clone(),
                key: Some(key.as_str().to_owned()),
                mark: Some(match choice.mark {
                    GuiChoiceMarkFrame::Checkbox => MenuMark::Checkbox(*checked),
                    GuiChoiceMarkFrame::Radio => MenuMark::Radio(*checked),
                }),
                mark_attrs: Vec::new(),
                flags: chosen_flags(*checked),
                attrs: vec![Attribute::new(
                    "data-library-choice-row",
                    key.as_str(),
                    None,
                    false,
                )],
                ..MenuEntry::default()
            },
        )
        .collect()
}

/// The List layout switch's three choices, in the order the requirement names
/// them (design D7): the layout, its accessible name, and its hook's value.
const LAYOUT_CHOICES: [(GuiListLayout, &str, &str); 3] = [
    (GuiListLayout::Compact, "Compact list", "compact"),
    (GuiListLayout::Large, "Large list", "large"),
    (GuiListLayout::Thumbnails, "Thumbnails", "thumbnails"),
];

/// The List layout switch (design D7): one segmented control of three icon
/// buttons, directly after the refresh control. Its glyph is the layout's own
/// mark, its label is that mark's accessible name, and the frame's layout is
/// the one current choice. A press sends the layout it chose, so the core
/// stores it for the destination; the switch binds no key.
fn layout_control(layout: GuiListLayout, send: Callback<GuiListAct>) -> BarSlot {
    let choices = LAYOUT_CHOICES
        .iter()
        .map(|&(choice, name, hook)| BarTab {
            label: name.to_owned(),
            current: choice == layout,
            glyph: Some(ControlGlyph::ListLayout(choice)),
            lead: None,
            attrs: vec![Attribute::new(
                "data-library-layout-choice",
                hook,
                None,
                false,
            )],
            onpress: Callback::new(move |()| {
                send.call(GuiListAct::Layout(choice));
            }),
        })
        .collect();
    BarSlot::Segment(BarSegmentProps {
        label: "List layout".to_owned(),
        choices,
        attrs: vec![Attribute::new(
            "data-library-layout-switch",
            "",
            None,
            false,
        )],
    })
}

/// The view switch (change `movies-grouped-tree-view` design D3): one
/// segmented control over the frame's own options, directly after the refresh
/// control. A press sends the option's key as a `Choose` on the switch's id, so
/// the control names no destination.
fn view_switch_control(switch: &GuiHeaderSwitchFrame, send: Callback<GuiListAct>) -> BarSlot {
    let choices = switch
        .options
        .iter()
        .map(|option| {
            let id = switch.id.clone();
            let key = option.key.clone();
            BarTab {
                label: option.label.clone(),
                current: option.active,
                glyph: None,
                lead: None,
                attrs: vec![
                    Attribute::new("data-library-view-choice", key.as_str(), None, false),
                    Attribute::new("aria-label", option.label.clone(), None, false),
                ],
                onpress: Callback::new(move |()| {
                    send.call(GuiListAct::Choose(id.clone(), key.clone()));
                }),
            }
        })
        .collect();
    BarSlot::Segment(BarSegmentProps {
        label: switch.label.clone(),
        choices,
        attrs: vec![Attribute::new("data-library-view-switch", "", None, false)],
    })
}

/// The sort control (design D6, D7): one segmented control over the frame's own
/// choices, closing the trailing group. A press sends the chosen sort.
fn sort_control(sort: &GuiListSortFrame, send: Callback<GuiListAct>) -> BarSlot {
    let active = sort.active;
    let choices = sort
        .choices
        .iter()
        .copied()
        .map(|choice| BarTab {
            label: choice.label().to_owned(),
            current: choice == active,
            glyph: None,
            lead: None,
            attrs: vec![
                Attribute::new("data-library-sort-choice", choice.label(), None, false),
                Attribute::new(
                    "aria-label",
                    format!("Sort by {}", choice.label()),
                    None,
                    false,
                ),
            ],
            onpress: Callback::new(move |()| {
                send.call(GuiListAct::Header(GuiListHeaderAct::Sort(choice)));
            }),
        })
        .collect();
    BarSlot::Segment(BarSegmentProps {
        label: "Sort".to_owned(),
        choices,
        attrs: vec![Attribute::new("data-library-sort-control", "", None, false)],
    })
}

/// The `/` filter field (design D4, D11): the frame's own placeholder and
/// accessible name, the list's own text, its open fact, and its writes, as BAR
/// BASE's field slot on the heading line.
fn filter_slot(
    filter: &GuiListFilterFrame,
    state: &ListState,
    states: &ListStates,
    id: &GuiListId,
    send: Callback<GuiListAct>,
) -> BarSlot {
    let searching = filter.search;
    // The query the catalog answers now, which a commit compares against so a
    // blur the reader never asked for searches nothing twice.
    let answered = filter.value.clone();
    let input_states = states.clone();
    let input_id = id.clone();
    let clear_send = send;
    let cleared = answered.is_some();
    let on_input = Callback::new(move |value: String| {
        input_states.set_filter(&input_id, value.clone());
        // An emptied search box asks the catalog for the feed it searched away.
        if searching && cleared && value.trim().is_empty() {
            clear_send.call(GuiListAct::Search(None));
        }
    });
    let focus_states = states.clone();
    let focus_id = id.clone();
    let accept_states = states.clone();
    let accept_id = id.clone();
    let accept_text_states = states.clone();
    let accept_text_id = id.clone();
    let accept = Callback::new(move |()| {
        accept_states.accept_filter(&accept_id);
        if !searching {
            return;
        }
        let text = accept_text_states.state(&accept_text_id).filter;
        if answered.as_deref() != Some(text.as_str()) {
            send.call(GuiListAct::Search(Some(text)));
        }
    });
    BarSlot::Field(BarField {
        look: FieldLook::Filter,
        value: state.filter.clone(),
        label: filter.label.clone(),
        placeholder: Some(filter.placeholder.clone()),
        open: state.filter_open,
        clear: Some("Clear filter".to_owned()),
        attrs: filter_attrs(),
        input_attrs: vec![Attribute::new("data-library-filter", "", None, false)],
        on_input,
        on_focus: Callback::new(move |()| focus_states.open_filter(&focus_id)),
        on_commit: accept,
        on_cancel: on_cancel(states, id, searching.then_some(send)),
    })
}

/// The field's Esc: the filter closes and its text goes with it. A search field
/// asks the catalog for the feed it searched away, so a dismissed search leaves
/// the browse where it sat.
fn on_cancel(
    states: &ListStates,
    id: &GuiListId,
    search: Option<Callback<GuiListAct>>,
) -> Callback<()> {
    let cancel_states = states.clone();
    let cancel_id = id.clone();
    let answered = search.is_some() && !states.state(id).filter.is_empty();
    Callback::new(move |()| {
        cancel_states.close_filter(&cancel_id);
        if let Some(send) = search
            && answered
        {
            send.call(GuiListAct::Search(None));
        }
    })
}

#[cfg(test)]
mod tests;
