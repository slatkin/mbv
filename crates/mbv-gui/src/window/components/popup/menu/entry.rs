//! One menu entry (`gui-component-architecture` design D1, D2, D10): the label,
//! the leading mark, the leading icon, the trailing marks, the shortcut, the tag,
//! the rename draft, the tone, and the states a menu row paints. The entry is
//! data; MENU paints it, and no consumer hands its own markup to a menu (design
//! D2).
//!
//! The entry's look is its menu's look: `assets/app.css` sets the entry tokens'
//! values at the `data-menu` root, and the row's inline style names none of
//! them. The marks are the window's own: the checkbox paints through CONTROL
//! BASE, and the radio, the check, the playing mark, the current dot, and a brand
//! mark paint through the shared leaf parts.

use dioxus_native::prelude::*;

use crate::bridge::frame::overlay::GuiRowMenuEntry;
use crate::window::brand_icons::{TargetBrand, TargetBrandIcon};
use crate::window::components::control::checkbox::Checkbox;
use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint};
use crate::window::components::popup::menu::MenuLook;
use crate::window::icons::{AudioLines, Check, ChevronsRight};
use crate::window::layout::region_set::MarkHandler;
use crate::window::truncate::{TextStyle, Truncate};

/// The leading mark a menu entry paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuMark {
    /// A checkbox in the menu look's control look: the row menu's toggle entry
    /// and the Library dropdown's collection row.
    Checkbox(bool),
    /// A single-choice ring: the Library dropdown's view, tab, and season rows.
    Radio(bool),
    /// The played green check slot a chooser paints on every row: the check
    /// itself paints only on a shown (or an active) entry.
    Check(bool),
}

/// A trailing mark a menu entry paints, after its label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuTrail {
    /// The accent check a chosen entry paints at its trailing edge (the track
    /// popover).
    Check,
    /// The playing mark, in its aqua (the Queue chooser).
    Playing,
    /// The current queue's dot, in its green (the Queue chooser).
    Current,
    /// A playback target's brand mark (the Queue chooser's peer entry).
    Brand(TargetBrand),
}

/// A leading icon a menu entry paints, after its mark: a playback target's mark,
/// and the Refresh row's glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuIcon {
    /// The glyph the window's icons paint.
    pub glyph: ControlGlyph,
    /// The glyph's box in CSS pixels, an svg attribute rather than a token, as
    /// CONTROL BASE's glyphs carry theirs.
    pub size: u16,
}

impl MenuIcon {
    /// The icon at `glyph` and `size`.
    #[must_use]
    pub const fn new(glyph: ControlGlyph, size: u16) -> Self {
        Self { glyph, size }
    }
}

/// An entry's tone: the ordinary ink, or the canvas's destructive ink under a
/// divider, which only the row menu paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuTone {
    /// The ordinary entry.
    #[default]
    Normal,
    /// The destructive entry: the destructive ink under a divider.
    Destructive,
}

/// The rename draft a menu entry paints instead of its label: the text the
/// consumer's draft holds and whether all of it is selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuDraft {
    /// The draft's text.
    pub text: String,
    /// Whether the whole text is selected: it paints highlighted and carries no
    /// caret.
    pub selected: bool,
}

/// One fact a menu entry carries beyond its content and look: the cursor, the
/// held choice, a busy action, an extra gap, a measured label, and a submenu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuFlag {
    /// The core's cursor rests on the entry.
    Current,
    /// The entry is the choice the setting holds.
    Chosen,
    /// The entry's action is in flight: it paints dimmed.
    Busy,
    /// The entry takes the look's extra space below it (the Library collection
    /// dropdown's All row).
    SpaceBelow,
    /// The label is measured and cut (`Truncate`) rather than painted as plain
    /// text.
    Truncate,
    /// The entry opens a submenu: it paints a trailing chevron.
    Submenu,
}

/// One menu entry: the data a menu row paints. Every field but the label has a
/// default, so a plain entry is `MenuEntry { label, ..MenuEntry::default() }`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MenuEntry {
    /// The entry's visible label.
    pub label: String,
    /// The entry's identity for the look's own marker: the Queue chooser's
    /// queue id or `peer`, and a playback target's index. A look that names its
    /// rows some other way leaves it empty.
    pub key: Option<String>,
    /// The entry's index in the owner's own order, which the press and the row
    /// marker name in place of the paint order (the Library item menu). `None`
    /// paints and reports the paint order.
    pub index: Option<usize>,
    /// The leading mark, if the entry paints one.
    pub mark: Option<MenuMark>,
    /// The attributes the leading mark's box carries: a consumer's mark hook.
    pub mark_attrs: Vec<Attribute>,
    /// The leading icon, after the mark.
    pub icon: Option<MenuIcon>,
    /// The trailing marks, in paint order.
    pub trails: Vec<MenuTrail>,
    /// The trailing mono text: a key hint, or a chooser entry's count.
    pub shortcut: Option<String>,
    /// The small muted tag the entry paints after its label (the track
    /// popover's `forced`).
    pub tag: Option<String>,
    /// The rename draft the entry paints in place of its label.
    pub draft: Option<MenuDraft>,
    /// The entry's tone.
    pub tone: MenuTone,
    /// The entry's facts: its cursor, its held choice, a busy action, its extra
    /// gap, its measured label, and its submenu.
    pub flags: Vec<MenuFlag>,
    /// The consumer's own attributes on the row: its hooks.
    pub attrs: Vec<Attribute>,
}

impl MenuEntry {
    /// Whether the entry carries `flag`.
    fn has(&self, flag: MenuFlag) -> bool {
        self.flags.contains(&flag)
    }
}

/// The flags a chosen entry carries: the chosen fact, or none. A dropdown's
/// selected row and the track popover's chosen track paint through it.
#[must_use]
pub fn chosen_flags(chosen: bool) -> Vec<MenuFlag> {
    if chosen {
        vec![MenuFlag::Chosen]
    } else {
        Vec::new()
    }
}

impl From<&GuiRowMenuEntry> for MenuEntry {
    fn from(entry: &GuiRowMenuEntry) -> Self {
        Self {
            label: entry.label.clone(),
            index: entry.index,
            mark: entry.checked.map(MenuMark::Checkbox),
            shortcut: entry.key_hint.clone(),
            tone: if entry.destructive {
                MenuTone::Destructive
            } else {
                MenuTone::Normal
            },
            ..Self::default()
        }
    }
}

/// The role the row paints, by look and mark: the plain menu item, the row
/// menu's toggle, the dropdown's single or multiple choice, and no role at all
/// in the track popover.
fn row_role(look: MenuLook, mark: Option<MenuMark>) -> Option<&'static str> {
    match (look, mark) {
        (MenuLook::Popover, _) => None,
        (MenuLook::Dropdown, Some(MenuMark::Radio(_))) => Some("menuitemradio"),
        (MenuLook::Dropdown, _) | (MenuLook::RowActions, Some(MenuMark::Checkbox(_))) => {
            Some("menuitemcheckbox")
        }
        _ => Some("menuitem"),
    }
}

/// The checked fact the row reports, when it reports one at all.
fn row_checked(look: MenuLook, mark: Option<MenuMark>) -> Option<bool> {
    match (look, mark) {
        (MenuLook::RowActions | MenuLook::Dropdown, Some(MenuMark::Checkbox(checked))) => {
            Some(checked)
        }
        (MenuLook::Dropdown, Some(MenuMark::Radio(checked))) => Some(checked),
        _ => None,
    }
}

/// The label's measure: `Truncate` takes the numbers rather than CSS, so the box
/// names the same face the entry tokens do. Only the row menu and the popover
/// cut their labels, and both paint them at 13 px and 400.
fn label_text() -> TextStyle {
    TextStyle::sans(13.0, 400.0)
}

/// The leading mark's paint, in the control's checkbox look for the menu's own
/// look.
fn mark_element(look: MenuLook, mark: MenuMark, mark_attrs: &[Attribute]) -> Element {
    // The spread lands after every named attribute, so the mark's own value
    // stays a literal: a seeded `data-menu-mark` would overwrite it.
    let attrs = mark_attrs.to_vec();
    match mark {
        MenuMark::Checkbox(checked) => rsx! {
            Checkbox {
                checked,
                look: look.checkbox(),
                attrs,
            }
        },
        MenuMark::Radio(checked) => rsx! {
            span { "data-menu-mark": "radio", "data-menu-mark-checked": checked.to_string(), ..attrs,
                span { "data-menu-mark-dot": "", }
            }
        },
        // The slot paints on every row, so the labels line up, and only a
        // shown entry leans the check inside it.
        MenuMark::Check(shown) => rsx! {
            span { "data-menu-mark": "check", ..attrs,
                if shown {
                    Check {
                        size: 14,
                        stroke_width: 2.0,
                        color: "var(--menu-entry-mark-ink)".to_owned(),
                    }
                }
            }
        },
    }
}

/// The painted hint: the canvas draws `⏎` where the core's hint chord is the
/// `Enter` key name. The map is paint-only, so the core's `direct_select` keeps
/// matching the raw `Enter` string and menu key routing follows the configured
/// bindings unchanged (design DR7).
fn paint_hint(hint: &str) -> &str {
    if hint == "Enter" { "⏎" } else { hint }
}

/// A trailing mark's paint.
fn trail_element(trail: MenuTrail) -> Element {
    match trail {
        MenuTrail::Check => rsx! {
            span { "data-menu-trail": "check",
                Check {
                    size: 14,
                    stroke_width: 2.5,
                    color: "var(--menu-entry-trail-check-ink)".to_owned(),
                }
            }
        },
        MenuTrail::Playing => rsx! {
            span {
                "data-menu-trail": "playing",
                title: "Playing",
                AudioLines {
                    size: 14,
                    color: "var(--menu-entry-trail-playing-ink)".to_owned(),
                }
            }
        },
        MenuTrail::Current => rsx! {
            span {
                "data-menu-trail": "current",
                title: "Current queue",
                style: "width: var(--menu-entry-trail-current-size); height: var(--menu-entry-trail-current-size); border-radius: 9999px; background: var(--menu-entry-trail-current-fill);",
            }
        },
        MenuTrail::Brand(brand) => rsx! {
            span { "data-menu-trail": "brand", TargetBrandIcon { brand, size: 16 } }
        },
    }
}

/// The label block: the draft's text, the measured label, or the plain label,
/// with the tag after it and the caret after an unselected draft.
fn label_block(entry: &MenuEntry) -> Element {
    rsx! {
        span {
            "data-menu-label": "",
            if let Some(draft) = entry.draft.as_ref() {
                span { "data-menu-label-text": "", "data-menu-draft": "", "{draft.text}" }
                if !draft.selected {
                    span { "data-menu-caret": "", }
                }
            } else if entry.has(MenuFlag::Truncate) {
                Truncate {
                    text: entry.label.clone(),
                    class: "min-w-0 flex-1".to_owned(),
                    style: label_text(),
                }
            } else {
                span { "data-menu-label-text": "", "{entry.label}" }
            }
            if let Some(tag) = entry.tag.as_ref() {
                span { "data-menu-tag": "", "{tag}" }
            }
        }
    }
}

/// The row's own attributes: the look's marker, the facts the row carries, the
/// role and checked fact its mark gives it, and the consumer's hooks.
fn row_attrs(look: MenuLook, entry: &MenuEntry, position: usize, index: usize) -> Vec<Attribute> {
    // The look's own row marker: the row menu's and the popover's are the paint
    // order, and the chooser's is the entry's key. A dropdown names its rows
    // through the consumer's own attributes.
    let mut attrs = match look {
        MenuLook::RowActions => {
            vec![Attribute::new(
                "data-menu-entry",
                index.to_string(),
                None,
                false,
            )]
        }
        MenuLook::Chooser => vec![Attribute::new(
            "data-chooser-entry",
            entry.key.clone().unwrap_or_else(|| index.to_string()),
            None,
            false,
        )],
        MenuLook::Popover => {
            vec![Attribute::new(
                "data-popover-row",
                position.to_string(),
                None,
                false,
            )]
        }
        MenuLook::Dropdown => Vec::new(),
    };
    let flags = [
        (MenuFlag::Current, "data-menu-entry-current"),
        (MenuFlag::Chosen, "data-menu-entry-chosen"),
        (MenuFlag::Busy, "data-menu-entry-busy"),
        (MenuFlag::SpaceBelow, "data-menu-entry-space-below"),
    ];
    for (flag, name) in flags {
        if entry.has(flag) {
            attrs.push(Attribute::new(name, "", None, false));
        }
    }
    if entry.draft.is_some() {
        attrs.push(Attribute::new("data-menu-entry-draft", "", None, false));
    }
    if entry.tone == MenuTone::Destructive {
        attrs.push(Attribute::new(
            "data-menu-entry-tone",
            "destructive",
            None,
            false,
        ));
    }
    if let Some(role) = row_role(look, entry.mark) {
        attrs.push(Attribute::new("role", role, None, false));
    }
    if let Some(checked) = row_checked(look, entry.mark) {
        attrs.push(Attribute::new(
            "aria-checked",
            checked.to_string(),
            None,
            false,
        ));
    }
    attrs.extend(entry.attrs.iter().cloned());
    attrs
}

/// One menu row: the look's chrome, the leading mark and icon, the label block,
/// the shortcut, the trailing marks, and a submenu chevron. The row hands its
/// mount event to the mark its owner passed, and its press sends its own act
/// where the owner named a target, the entry's own index otherwise.
pub(in crate::window::components::popup) fn entry_row(
    look: MenuLook,
    entry: &MenuEntry,
    position: usize,
    mark: Option<MarkHandler>,
    act: Option<Callback<()>>,
    on_select: Option<Callback<usize>>,
) -> Element {
    let index = entry.index.unwrap_or(position);
    let attrs = row_attrs(look, entry, position, index);
    // A row that sends its press as an act reports no region (design D8): the
    // core's hit map would dispatch the same press a second time, so the mark
    // the owner built for the row is not attached.
    let mark = if act.is_some() { None } else { mark };
    // A row that names a target sends its act on the press and stops the press
    // at the row (design D8): the window's root press forward would otherwise
    // reach the core after the act and, because the row reports no region, read
    // it as an outside press on the overlay the row sits in. The act is the
    // row's only press path then, so the select callback never runs beside it.
    let has_act = act.is_some();
    let on_press = move |event: PointerEvent| {
        if let Some(act) = act {
            event.stop_propagation();
            act.call(());
        }
    };
    let select = move |_| {
        if has_act {
            return;
        }
        if let Some(on_select) = on_select {
            on_select.call(index);
        }
    };
    rsx! {
        button {
            "type": "button",
            "data-menu-row": "",
            onpointerdown: on_press,
            onclick: select,
            onmounted: move |event: Event<MountedData>| {
                if let Some(mark) = mark {
                    mark.call(event);
                }
            },
            ..attrs,
            if let Some(mark) = entry.mark {
                { mark_element(look, mark, &entry.mark_attrs) }
            }
            if let Some(icon) = entry.icon {
                {
                    // A busy entry's glyph spins, as the playback-target
                    // chooser's Refresh row spins while a discovery runs.
                    let class = if entry.has(MenuFlag::Busy) {
                        "animate-spin"
                    } else {
                        ""
                    };
                    rsx! {
                        span {
                            "data-menu-icon": "",
                            { icon.glyph.paint(GlyphPaint { size: icon.size, stroke: 2.0 }, class) }
                        }
                    }
                }
            }
            { label_block(entry) }
            if !entry.trails.is_empty() || entry.shortcut.is_some() {
                span {
                    "data-menu-trails": "",
                    for trail in entry.trails.iter().copied() {
                        { trail_element(trail) }
                    }
                    if let Some(shortcut) = entry.shortcut.as_ref() {
                        span { "data-menu-shortcut": "", "{paint_hint(shortcut)}" }
                    }
                }
            }
            if entry.has(MenuFlag::Submenu) {
                span { "data-menu-submenu": "", ChevronsRight { size: 12 } }
            }
        }
    }
}
