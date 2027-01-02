//! HERO BASE's actions row (design D5, D7, D8): one CONTROL BASE pill per
//! frame action, in the frame's paint order, followed by the picked item's
//! More actions control while the frame carries menu entries. The row takes
//! the neutral actions, the menu, the list the Hero paints for, and the
//! level's intent sink — never rsx — so a destination cannot paint a second
//! action pill of its own (invariant 38 rule 4).
//!
//! Every press goes back as one [`GuiHeroAct`]: an action press names its own
//! [`GuiHeroActionId`], so the core resolves the action the user pressed, and
//! a menu press forwards the entry's shared-builder index verbatim.

use dioxus_native::prelude::*;

use crate::bridge::frame::hero::{GuiHeroActionFrame, GuiHeroActionId, GuiHeroMenuEntryFrame};
use crate::bridge::frame::list::GuiListId;
use crate::bridge::intent::GuiHeroAct;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::pill::{Pill, PillTone};
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuTone};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::icons::Ellipsis;
use crate::window::list_states::ListStates;

/// The action's look (design D10): the core's stable action ids name the
/// mechanic, and the level names the pill's tone and glyph for each — the
/// accent Play, and the raised Shuffle and Enqueue beside it. An id the level
/// does not look up keeps the raised pill with no glyph.
fn action_look(id: &GuiHeroActionId) -> (PillTone, Option<ControlGlyph>) {
    match id.as_str() {
        "play" => (PillTone::Accent, Some(ControlGlyph::Play)),
        "shuffle" => (PillTone::Raised, Some(ControlGlyph::Shuffle)),
        "enqueue" => (PillTone::Raised, Some(ControlGlyph::Plus)),
        _ => (PillTone::Raised, None),
    }
}

/// The actions row (design D5, D7): one CONTROL BASE pill per frame action, in
/// the frame's paint order, followed by the picked item's More actions control
/// while the frame carries menu entries.
pub(in crate::window::components::hero) fn actions_row(
    actions: &[GuiHeroActionFrame],
    menu: &[GuiHeroMenuEntryFrame],
    list: &GuiListId,
    send: Callback<GuiHeroAct>,
) -> Element {
    rsx! {
        for action in actions.iter() {
            { action_pill(action, send) }
        }
        { more_actions(menu, list, send) }
    }
}

/// The More actions control and its menu (design D8): the band's ellipsis
/// control, painted while the frame carries menu entries, whose press opens
/// the one MENU the entries paint. A press runs the entry the core built —
/// the index the entry carries is the core's shared-builder order, forwarded
/// verbatim — and closes the menu. The open fact is the window's list map's
/// (design D11), keyed by the list the Hero paints for.
fn more_actions(
    menu: &[GuiHeroMenuEntryFrame],
    list: &GuiListId,
    send: Callback<GuiHeroAct>,
) -> Element {
    let states = consume_context::<ListStates>();
    let open = states.hero_menu_open(list);
    let toggle_states = states.clone();
    let toggle_id = list.clone();
    let on_toggle = Callback::new(move |()| {
        let open = toggle_states.hero_menu_open(&toggle_id);
        toggle_states.set_hero_menu(&toggle_id, !open);
    });
    let select_send = send;
    let select_states = states;
    let select_id = list.clone();
    let on_select = Callback::new(move |index: usize| {
        select_states.set_hero_menu(&select_id, false);
        select_send.call(GuiHeroAct::MenuEntry(index));
    });
    rsx! {
        if !menu.is_empty() {
            button {
                "type": "button",
                class: "flex items-center justify-center",
                style: "width: 44px; height: 44px; background: none; border: 0; color: var(--canvas-muted); cursor: pointer;",
                "aria-label": "More actions",
                "aria-expanded": "{open}",
                "data-tooltip": "More actions",
                "data-hero-more": "",
                onclick: move |_| on_toggle.call(()),
                Ellipsis { size: 16 }
            }
        }
        if open && !menu.is_empty() {
            Menu {
                look: MenuLook::RowActions,
                placement: PopupPlacement {
                    top: Some("52px".to_owned()),
                    right: Some("0".to_owned()),
                    ..PopupPlacement::default()
                },
                entries: menu_entries(menu),
                on_select: Some(on_select),
                label: None,
            }
        }
    }
}

/// The menu's entries in the MENU's entry shape: the label, the key hint, and
/// the entry's own shared-builder index, which a press reports verbatim. A
/// destructive entry paints the canvas's destructive tone under a divider
/// (change `filesystem-item-rename-delete`, task 4.2).
fn menu_entries(menu: &[GuiHeroMenuEntryFrame]) -> Vec<MenuEntry> {
    menu.iter()
        .map(|entry| MenuEntry {
            label: entry.label.clone(),
            shortcut: entry.key_hint.clone(),
            index: Some(entry.index),
            tone: if entry.destructive {
                MenuTone::Destructive
            } else {
                MenuTone::Normal
            },
            ..MenuEntry::default()
        })
        .collect()
}

/// One action's press (design D7): the action's own id goes back as
/// `GuiHeroAct::Action`, so the core resolves the action the user pressed.
pub(in crate::window::components::hero) fn action_press(
    action: &GuiHeroActionFrame,
    send: Callback<GuiHeroAct>,
) -> Callback<()> {
    let id = action.id.clone();
    Callback::new(move |()| {
        send.call(GuiHeroAct::Action(id.clone()));
    })
}

/// One action's pill (design D5, D7; change `add-opds-ebook-reader`, design D4):
/// the label the frame carries, in the look the id's mechanic takes, whose press
/// sends the action's own id. The Book Hero's format pills mark the one its Read
/// action opens, and a disabled action paints dimmed and sends nothing.
fn action_pill(action: &GuiHeroActionFrame, send: Callback<GuiHeroAct>) -> Element {
    let (tone, glyph) = action_look(&action.id);
    let tone = if action.active {
        PillTone::Accent
    } else {
        tone
    };
    let press = (!action.disabled).then(|| action_press(action, send));
    let mut attrs = vec![Attribute::new(
        "data-hero-action",
        action.label.clone(),
        None,
        false,
    )];
    if action.active {
        attrs.push(Attribute::new("data-hero-action-active", "", None, false));
    }
    if action.disabled {
        attrs.push(Attribute::new("data-hero-action-disabled", "", None, false));
    }
    rsx! {
        Pill {
            label: action.label.clone(),
            tone,
            glyph,
            press,
            attrs,
        }
    }
}
