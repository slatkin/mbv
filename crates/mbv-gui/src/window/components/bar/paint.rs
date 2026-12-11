//! The bar's slots (`gui-component-architecture` design D1, D2, D10): one data
//! value per part a band paints, and the paint that turns each into the window's
//! controls and leaf parts. A slot is data — a label, a glyph, a token, a
//! callback — so no consumer hands the base its own markup.
//!
//! A slot paints through the level that owns its shape: an icon through CONTROL
//! BASE's [`IconButton`], a pill through its [`Pill`], a dropdown through the
//! shared Library dropdown presentation, the Queue header's switcher through
//! MENU's chooser look, and the two stateful bar controls through their own
//! components. The level's internals stay private: only the data types are
//! `pub`.

use dioxus_native::prelude::*;

use crate::bridge::frame::theme::GuiRole;
use crate::window::components::bar::BarSlot;
use crate::window::components::bar::tabs::{BarSegment, BarTabs};
use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint};
use crate::window::components::control::icon_button::{IconButton, IconButtonLook, IconButtonTone};
use crate::window::components::control::pill::{Pill, PillKind, PillTone};
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::components::library_search_control::LibrarySearchControl;
use crate::window::components::queue_target_control::QueueTargetControl;
use crate::window::components::speaker_control::SpeakerControl;
use crate::window::icons::Search;
use crate::window::service_mark::{ServiceMark, ServiceMarkIcon};
use crate::window::theme::{EfToken, canvas_var, ef_var, role_var};
use crate::window::truncate::{TextStyle, Truncate};

impl BarSlot {
    /// The slot's paint.
    pub(super) fn paint(self) -> Element {
        match self {
            Self::Text(text) => text.paint(),
            Self::Icon(icon) => icon.paint(),
            Self::Tipped(tipped) => tipped.paint(),
            Self::Glyph(glyph) => glyph.paint(),
            Self::Pill(pill) => pill.paint(),
            Self::Hint(hint) => hint.paint(),
            Self::Mark(mark) => mark.paint(),
            Self::Tabs(tabs) => rsx! { BarTabs { ..tabs } },
            Self::Segment(segment) => rsx! { BarSegment { ..segment } },
            Self::Menu(menu) => menu.paint(),
            Self::Switcher(switcher) => switcher.paint(),
            Self::Filter(filter) => filter.paint(),
            Self::Field(field) => field.paint(),
            Self::Search => rsx! { LibrarySearchControl {} },
            Self::PlaybackTarget => rsx! { QueueTargetControl {} },
            Self::Speaker => rsx! { SpeakerControl {} },
            Self::Group(group) => group.paint(),
        }
    }
}

/// The ink a text slot paints: the band's own, or one of the window's text
/// tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BarInk {
    /// The band's ink.
    #[default]
    Inherit,
    /// The muted role: a status line's location and section.
    Muted,
    /// The secondary title's hue: the Queue's source.
    Secondary,
    /// The source hue: a key hint.
    Source,
    /// The time hue: a duration or a total.
    Time,
    /// The heading hue: a list's title.
    Heading,
    /// The strong text role.
    Strong,
}

impl BarInk {
    /// The colour the ink paints, `None` for the band's own.
    fn css(self) -> Option<String> {
        match self {
            Self::Inherit => None,
            Self::Muted => Some(canvas_var("muted")),
            Self::Secondary => Some(canvas_var("type-secondary")),
            Self::Source => Some(canvas_var("source")),
            Self::Time => Some(canvas_var("type-time")),
            Self::Heading => Some(canvas_var("heading")),
            Self::Strong => Some(role_var(GuiRole::TextStrong)),
        }
    }
}

/// A run of text in a band.
#[derive(Debug, Clone, PartialEq)]
pub struct BarText {
    /// The text.
    pub text: String,
    /// The ink the run paints; the band's own by default.
    pub ink: BarInk,
    /// The role that carries the run's state, when one does: the Queue footer's
    /// dirty mark paints its own role.
    pub role: Option<GuiRole>,
    /// Whether the run paints in the window's mono face.
    pub mono: bool,
    /// Whether the run paints at the strong weight.
    pub bold: bool,
    /// The measure of a run the band cuts, `None` for a run that paints whole.
    /// A run with a measure paints through [`Truncate`], so the text its box
    /// cuts ends in `…`; its `attrs` then carry no class, because the component
    /// appends the clipping class.
    pub truncate: Option<TextStyle>,
    /// The run's own attributes: its markers.
    pub attrs: Vec<Attribute>,
}

impl BarText {
    /// The run at `text`, in every other way the band's own.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ink: BarInk::Inherit,
            role: None,
            mono: false,
            bold: false,
            truncate: None,
            attrs: Vec::new(),
        }
    }

    /// The run at `ink`.
    #[must_use]
    pub fn ink(text: impl Into<String>, ink: BarInk) -> Self {
        Self {
            ink,
            ..Self::new(text)
        }
    }

    /// The run in `role`'s hue.
    #[must_use]
    pub fn role(text: impl Into<String>, role: GuiRole) -> Self {
        Self {
            role: Some(role),
            ..Self::new(text)
        }
    }

    /// The run with its own attributes.
    #[must_use]
    pub fn attrs(self, attrs: Vec<Attribute>) -> Self {
        Self { attrs, ..self }
    }

    /// The run the band cuts at `style`, ending in `…`.
    #[must_use]
    pub fn truncate(self, style: TextStyle) -> Self {
        Self {
            truncate: Some(style),
            ..self
        }
    }

    fn paint(self) -> Element {
        let mut style = String::new();
        if let Some(ink) = self
            .role
            .map_or_else(|| self.ink.css(), |role| Some(role_var(role)))
        {
            style.push_str("color: ");
            style.push_str(&ink);
            style.push_str("; ");
        }
        if self.mono {
            style.push_str("font-family: var(--font-mono); ");
        }
        if self.bold {
            style.push_str("font-weight: 700; ");
        }
        if let Some(measure) = self.truncate {
            return rsx! {
                Truncate { text: self.text, css: style, style: measure, attrs: self.attrs }
            };
        }
        rsx! {
            span { style: "{style}", ..self.attrs, "{self.text}" }
        }
    }
}

/// An icon control in a band.
#[derive(Debug, Clone, PartialEq)]
pub struct BarIcon {
    /// The control's glyph.
    pub glyph: ControlGlyph,
    /// The control's accessible name.
    pub label: String,
    /// The control's tooltip, where the band paints one.
    pub title: Option<String>,
    /// The control's look.
    pub look: IconButtonLook,
    /// The control's glyph ink.
    pub tone: IconButtonTone,
    /// Whether the control is disabled.
    pub disabled: bool,
    /// Whether the glyph spins: a refresh in flight.
    pub spin: bool,
    /// A press on the control.
    pub onpress: Option<Callback<()>>,
    /// The control's own attributes: its markers.
    pub attrs: Vec<Attribute>,
}

impl BarIcon {
    /// The control at `glyph` and `label`, in every other way the band's own.
    #[must_use]
    pub fn new(glyph: ControlGlyph, label: impl Into<String>) -> Self {
        Self {
            glyph,
            label: label.into(),
            title: None,
            look: IconButtonLook::Header,
            tone: IconButtonTone::Look,
            disabled: false,
            spin: false,
            onpress: None,
            attrs: Vec::new(),
        }
    }

    /// The control at `look`.
    #[must_use]
    pub fn look(self, look: IconButtonLook) -> Self {
        Self { look, ..self }
    }

    /// The control in `tone`.
    #[must_use]
    pub fn tone(self, tone: IconButtonTone) -> Self {
        Self { tone, ..self }
    }

    /// The control with a tooltip.
    #[must_use]
    pub fn title(self, title: impl Into<String>) -> Self {
        Self {
            title: Some(title.into()),
            ..self
        }
    }

    /// The control with its own attributes.
    #[must_use]
    pub fn attrs(self, attrs: Vec<Attribute>) -> Self {
        Self { attrs, ..self }
    }

    fn paint(self) -> Element {
        rsx! {
            IconButton {
                glyph: self.glyph,
                label: self.label,
                title: self.title,
                look: self.look,
                tone: self.tone,
                spin: self.spin,
                disabled: self.disabled,
                onpress: self.onpress,
                attrs: self.attrs,
            }
        }
    }
}

/// A decoration glyph in a band: an icon that takes no press.
#[derive(Debug, Clone, PartialEq)]
pub struct BarGlyph {
    /// The glyph.
    pub glyph: ControlGlyph,
    /// The glyph's box in CSS pixels.
    pub size: u16,
    /// The glyph's stroke in the 24-unit view box.
    pub stroke: f32,
    /// The role that carries the glyph's state: the Queue footer's autosave and
    /// dirty marks paint their own hue.
    pub role: Option<GuiRole>,
    /// The glyph's own attributes: its markers and its clipping class.
    pub attrs: Vec<Attribute>,
}

impl BarGlyph {
    /// The glyph at `size` and `stroke`, in the band's ink.
    #[must_use]
    pub fn new(glyph: ControlGlyph, size: u16, stroke: f32) -> Self {
        Self {
            glyph,
            size,
            stroke,
            role: None,
            attrs: Vec::new(),
        }
    }

    /// The glyph in `role`'s hue.
    #[must_use]
    pub fn role(self, role: GuiRole) -> Self {
        Self {
            role: Some(role),
            ..self
        }
    }

    /// The glyph with its own attributes.
    #[must_use]
    pub fn attrs(self, attrs: Vec<Attribute>) -> Self {
        Self { attrs, ..self }
    }

    fn paint(self) -> Element {
        let style = self
            .role
            .map_or_else(String::new, |role| format!("color: {};", role_var(role)));
        let paint = GlyphPaint {
            size: self.size,
            stroke: self.stroke,
        };
        let glyph = self.glyph.paint(paint, "");
        rsx! {
            span { "data-control-glyph": "", style: "{style}", ..self.attrs, {glyph} }
        }
    }
}

/// A pill in a band: an action, a nav trigger, a state badge, or a bare word.
#[derive(Debug, Clone, PartialEq)]
pub struct BarPill {
    /// The pill's visible label.
    pub label: String,
    /// The pill's kind.
    pub kind: PillKind,
    /// The pill's tone.
    pub tone: PillTone,
    /// The pill's leading glyph.
    pub glyph: Option<ControlGlyph>,
    /// The pill's trailing glyph.
    pub trail: Option<ControlGlyph>,
    /// The pill's count chip.
    pub count: Option<String>,
    /// Whether the badge kind paints its leading dot.
    pub dot: bool,
    /// Whether the pill acts without a Rust press handler.
    pub acts: bool,
    /// A press on the pill.
    pub press: Option<Callback<()>>,
    /// The pill's own attributes: its markers.
    pub attrs: Vec<Attribute>,
}

impl BarPill {
    /// The pill at `label` and `kind`, in every other way the band's own.
    #[must_use]
    pub fn new(label: impl Into<String>, kind: PillKind) -> Self {
        Self {
            label: label.into(),
            kind,
            tone: PillTone::Neutral,
            glyph: None,
            trail: None,
            count: None,
            dot: false,
            acts: false,
            press: None,
            attrs: Vec::new(),
        }
    }

    /// The pill in `tone`.
    #[must_use]
    pub fn tone(self, tone: PillTone) -> Self {
        Self { tone, ..self }
    }

    /// The pill with its own attributes.
    #[must_use]
    pub fn attrs(self, attrs: Vec<Attribute>) -> Self {
        Self { attrs, ..self }
    }

    fn paint(self) -> Element {
        rsx! {
            Pill {
                label: self.label,
                kind: self.kind,
                tone: self.tone,
                glyph: self.glyph,
                trail: self.trail,
                count: self.count,
                dot: self.dot,
                acts: self.acts,
                press: self.press,
                attrs: self.attrs,
            }
        }
    }
}

/// A key hint in a status band: the key in the source hue and its label.
#[derive(Debug, Clone, PartialEq)]
pub struct BarHint {
    /// The key, as the status bar writes it.
    pub key: &'static str,
    /// What the key does.
    pub label: &'static str,
    /// The hint's own attributes: its markers.
    pub attrs: Vec<Attribute>,
}

impl BarHint {
    /// The hint for `key`.
    #[must_use]
    pub fn new(key: &'static str, label: &'static str) -> Self {
        Self {
            key,
            label,
            attrs: Vec::new(),
        }
    }

    /// The hint with its own attributes.
    #[must_use]
    pub fn attrs(self, attrs: Vec<Attribute>) -> Self {
        Self { attrs, ..self }
    }

    fn paint(self) -> Element {
        rsx! {
            span { ..self.attrs,
                span { style: "color: var(--canvas-source);", "{self.key}" }
                " {self.label}"
            }
        }
    }
}

/// A Service destination's mark in a band.
#[derive(Debug, Clone, PartialEq)]
pub struct BarMark {
    /// The mark.
    pub mark: ServiceMark,
    /// The name painted beside the mark (user request 2026-12-08): the
    /// destination's library name, or the mark's own Service name.
    pub name: String,
}

impl BarMark {
    /// The mark beside its own Service name.
    #[must_use]
    pub fn new(mark: ServiceMark) -> Self {
        Self::named(mark, mark.label().to_owned())
    }

    /// The mark beside `name`.
    #[must_use]
    pub fn named(mark: ServiceMark, name: impl Into<String>) -> Self {
        Self {
            mark,
            name: name.into(),
        }
    }

    /// The mark, then its name in the Settings title's heading look (user
    /// request 2026-12-06): mono, 14 px, weight 400, 0.14em tracking, upper
    /// case.
    fn paint(self) -> Element {
        let label = self.name;
        rsx! {
            span {
                class: "inline-flex items-center",
                style: "gap: 12px;",
                ServiceMarkIcon { mark: self.mark }
                span {
                    class: "font-mono",
                    style: "font-size: 14px; font-weight: 400; letter-spacing: 0.14em; text-transform: uppercase; color: var(--canvas-heading);",
                    "data-library-list-mark-name": "",
                    "{label}"
                }
            }
        }
    }
}

/// The gap a nested group's slots keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BarGap {
    /// The tightest run: 6 px.
    #[default]
    Xs,
    /// 8 px.
    Sm,
    /// 12 px.
    Md,
    /// 16 px.
    Lg,
}

impl BarGap {
    /// The gap's `data-bar-gap` value.
    const fn name(self) -> &'static str {
        match self {
            Self::Xs => "xs",
            Self::Sm => "sm",
            Self::Md => "md",
            Self::Lg => "lg",
        }
    }
}

/// A nested run of slots in a band: a status band's left group, a footer's
/// dirty mark, a footer's times.
#[derive(Debug, Clone, PartialEq)]
pub struct BarGroup {
    /// The slots, in paint order.
    pub slots: Vec<BarSlot>,
    /// The gap the slots keep.
    pub gap: BarGap,
    /// The group's own attributes: its markers.
    pub attrs: Vec<Attribute>,
}

impl BarGroup {
    /// The group at `gap`.
    #[must_use]
    pub fn new(slots: Vec<BarSlot>, gap: BarGap) -> Self {
        Self {
            slots,
            gap,
            attrs: Vec::new(),
        }
    }

    /// The group with its own attributes.
    #[must_use]
    pub fn attrs(self, attrs: Vec<Attribute>) -> Self {
        Self { attrs, ..self }
    }

    fn paint(self) -> Element {
        let gap = self.gap.name();
        let slots = self.slots;
        rsx! {
            div { "data-bar-group": "", "data-bar-gap": gap, ..self.attrs,
                for slot in slots {
                    {slot.paint()}
                }
            }
        }
    }
}

/// The Queue header's filter control: the magnifier at rest, and the entry with
/// its text and block caret while the filter holds the keyboard or narrows the
/// rows. Both forms send the control's act (design D8, task 10.4), so neither
/// reports a region.
#[derive(Debug, Clone, PartialEq)]
pub struct BarFilter {
    /// The filter's text.
    pub text: String,
    /// Whether the entry holds the keyboard.
    pub active: bool,
    /// A press on the control, whichever form it paints.
    pub press: Option<Callback<()>>,
    /// The control's own attributes: its markers.
    pub attrs: Vec<Attribute>,
}

impl BarFilter {
    /// The filter at `text`.
    #[must_use]
    pub fn new(text: impl Into<String>, active: bool, press: Option<Callback<()>>) -> Self {
        Self {
            text: text.into(),
            active,
            press,
            attrs: Vec::new(),
        }
    }

    fn paint(self) -> Element {
        let press = self.press;
        let mut attrs = vec![Attribute::new("data-filter", "", None, false)];
        attrs.extend(self.attrs);
        if self.active || !self.text.is_empty() {
            let empty = self.text.is_empty();
            let text = if empty {
                "Filter".to_owned()
            } else {
                self.text
            };
            let text_color = if empty {
                ef_var(EfToken::Grey2)
            } else {
                ef_var(EfToken::Fg)
            };
            let glyph_color = ef_var(EfToken::Grey2).to_owned();
            let caret_color = ef_var(EfToken::Fg);
            rsx! {
                span {
                    "data-bar-filter": "",
                    title: "Filter (/)",
                    // The act is the press's (design D8) and stops at the
                    // control, so the window's root press forward never reads
                    // it as an outside press on the filter's own overlay. Only
                    // a primary press acts: a secondary press bubbles, so the
                    // surface behind the filter resolves its context gesture.
                    onpointerdown: move |event: PointerEvent| {
                        if !matches!(
                            event.data.trigger_button(),
                            Some(dioxus_html::input_data::MouseButton::Primary)
                        ) {
                            return;
                        }
                        event.stop_propagation();
                        if let Some(press) = press {
                            press.call(());
                        }
                    },
                    ..attrs,
                    span {
                        "data-control-glyph": "",
                        style: "color: {glyph_color};",
                        Search { size: 14, stroke_width: 1.6 }
                    }
                    span { style: "color: {text_color};", "{text}" }
                    if self.active {
                        span {
                            class: "inline-block w-px shrink-0",
                            style: "height: 14px; background: {caret_color};",
                            "data-caret": "",
                        }
                    }
                }
            }
        } else {
            let control = BarIcon {
                glyph: ControlGlyph::Search,
                label: "Filter queue".to_owned(),
                title: Some("Filter (/)".to_owned()),
                look: IconButtonLook::QueueHeader,
                tone: IconButtonTone::Look,
                disabled: false,
                spin: false,
                onpress: press,
                attrs,
            };
            control.paint()
        }
    }
}

/// A field a band paints inline: FIELD BASE's look over the consumer's text,
/// its open fact, and its writes. The Library list's `/` filter is the one
/// field a band carries, on the heading line beside the list's title (user
/// request 2026-12-11); a field's own look, hooks, and keys stay its own, and
/// the band only places it.
#[derive(Debug, Clone, PartialEq)]
pub struct BarField {
    /// The field's look.
    pub look: FieldLook,
    /// The field's text.
    pub value: String,
    /// The field's accessible name.
    pub label: String,
    /// The hint an empty field paints.
    pub placeholder: Option<String>,
    /// Whether the field holds the keyboard.
    pub open: bool,
    /// The clear control's accessible name, where the field paints one.
    pub clear: Option<String>,
    /// The field's own attributes: its hooks.
    pub attrs: Vec<Attribute>,
    /// The input's own attributes: its hooks.
    pub input_attrs: Vec<Attribute>,
    /// A keystroke: the field's new text.
    pub on_input: Callback<String>,
    /// The field took the keyboard.
    pub on_focus: Callback<()>,
    /// The keyboard left the field, or Enter was pressed.
    pub on_commit: Callback<()>,
    /// Esc was pressed while the field held the keyboard.
    pub on_cancel: Callback<()>,
}

impl BarField {
    fn paint(self) -> Element {
        let commit = self.on_commit;
        rsx! {
            Field {
                value: self.value,
                look: self.look,
                aria_label: self.label,
                placeholder: self.placeholder,
                open: Some(self.open),
                clear: self.clear,
                on_input: self.on_input,
                on_focus: self.on_focus,
                on_blur: Some(commit),
                on_commit: Some(commit),
                on_cancel: Some(self.on_cancel),
                attrs: self.attrs,
                input_attrs: self.input_attrs,
            }
        }
    }
}

/// An icon control under a hover tooltip (user request 2026-12-05): the host
/// span paints the tooltip bubble after the stylesheet's 300 ms hover delay, and
/// takes a secondary press, which the icon button itself leaves to the surface
/// behind it. A disabled icon takes neither press (control/style.rs:70), so its
/// right-click never reaches the handler.
#[derive(Debug, Clone, PartialEq)]
pub struct BarTipped {
    /// The icon control.
    pub icon: BarIcon,
    /// The tooltip's text.
    pub tip: String,
    /// A secondary (right-button) press on the control.
    pub onsecondary: Option<Callback<()>>,
}

impl BarTipped {
    fn paint(self) -> Element {
        let onsecondary = self.onsecondary.filter(|_| !self.icon.disabled);
        let tip = self.tip;
        let icon = self.icon.paint();
        rsx! {
            span {
                "data-tip-host": "",
                onpointerdown: move |event: PointerEvent| {
                    if !matches!(
                        event.data.trigger_button(),
                        Some(dioxus_html::input_data::MouseButton::Secondary)
                    ) {
                        return;
                    }
                    event.stop_propagation();
                    if let Some(press) = onsecondary {
                        press.call(());
                    }
                },
                {icon}
                span { "data-tip": "", "{tip}" }
            }
        }
    }
}
