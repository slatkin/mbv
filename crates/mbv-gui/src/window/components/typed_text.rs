//! Typed text (add-gui-settings-screen design D14, the port of
//! `TypedText`): colour carries the data type, so a line that joins
//! values of several types is built as typed segments where it is built and
//! painted here, never split in the window. Each kind names one
//! `--canvas-type-*` token; the caller keeps the weight, the size, and the
//! role of the line, and a plain segment inherits them.
//!
//! A list repeats the same types down its rows, so the caller sets `repeat`
//! and a time or a date paints at the repeat opacity. A row that is selected
//! or current keeps its own ink at full strength, so it paints without
//! `repeat`, and every segment reads the primary text, because no data-type
//! hue keeps 4.5:1 on the selection's fill (design D3 of `gui-ui-refresh`).
//!
//! (Ported with task 5.5, which the Queue panel's right column needed.)

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiMetaKindFrame, GuiMetaSegmentFrame};
use crate::window::theme::{EfToken, ef_var};

/// The props of one typed line (the `TypedText` props, in order).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct TypedTextProps {
    /// The line's typed runs, in display order.
    pub segments: Vec<GuiMetaSegmentFrame>,
    /// Whether the line repeats down a list: a time or a date then paints at
    /// the repeat opacity.
    #[props(default)]
    pub repeat: bool,
    /// Whether the line sits on a selected row: every segment then paints the
    /// primary text, and no segment takes the repeat opacity.
    #[props(default)]
    pub selected: bool,
}

/// The token each kind paints; a plain run inherits the line's own colour.
fn token(kind: GuiMetaKindFrame) -> &'static str {
    match kind {
        GuiMetaKindFrame::Plain => "inherit",
        GuiMetaKindFrame::Time => "var(--canvas-type-time)",
        GuiMetaKindFrame::Date => "var(--canvas-type-date)",
        GuiMetaKindFrame::Count => "var(--canvas-type-count)",
        GuiMetaKindFrame::Label => "var(--canvas-type-label)",
        GuiMetaKindFrame::Secondary => "var(--canvas-type-secondary)",
        GuiMetaKindFrame::Role => "var(--canvas-type-role)",
    }
}

/// The wire name a kind paints in `data-meta-kind`, as the kind's camelCase
/// wire name.
pub(in crate::window::components) fn kind_name(kind: GuiMetaKindFrame) -> &'static str {
    match kind {
        GuiMetaKindFrame::Plain => "plain",
        GuiMetaKindFrame::Time => "time",
        GuiMetaKindFrame::Date => "date",
        GuiMetaKindFrame::Count => "count",
        GuiMetaKindFrame::Label => "label",
        GuiMetaKindFrame::Secondary => "secondary",
        GuiMetaKindFrame::Role => "role",
    }
}

/// Whether one segment paints at the repeat opacity: only a repeated time or
/// date fades (design D14).
fn repeats(repeat: bool, kind: GuiMetaKindFrame) -> bool {
    repeat && matches!(kind, GuiMetaKindFrame::Time | GuiMetaKindFrame::Date)
}

/// The style one segment paints at: its kind's token colour and, on a repeated
/// line, a time's or a date's repeat opacity (design D14). On a selected row
/// every kind paints the primary text instead, because no data-type hue keeps
/// 4.5:1 on the selection's fill, and no segment fades (design D3 of
/// `gui-ui-refresh`). A cell that cuts its value with `Truncate` builds the same
/// string, so a cut value keeps the ink the whole line would paint.
pub(in crate::window::components) fn segment_style(
    segment: &GuiMetaSegmentFrame,
    repeat: bool,
    selected: bool,
) -> String {
    let kind = segment.kind;
    let colour = if selected_ink(selected, kind) {
        ef_var(EfToken::Fg)
    } else {
        token(kind)
    };
    let mut style = format!("color: {colour};");
    if repeats(repeat, kind) && !selected {
        style.push_str(" opacity: var(--canvas-type-repeat-opacity);");
    }
    style
}

/// Whether a selected row takes a segment's hue away: every kind but a plain
/// run, which inherits the line's own colour and so reads the row's ink anyway.
fn selected_ink(selected: bool, kind: GuiMetaKindFrame) -> bool {
    selected && kind != GuiMetaKindFrame::Plain
}

/// One typed line: one `span` per segment, each painted in its kind's token
/// colour and, on a repeated line, a time or date at the repeat opacity.
#[component]
pub fn TypedText(props: TypedTextProps) -> Element {
    let repeat = props.repeat;
    let selected = props.selected;
    rsx! {
        for (index, segment) in props.segments.iter().enumerate() {
            {
                let kind = segment.kind;
                let style = segment_style(segment, repeat, selected);
                rsx! {
                    span {
                        key: "{index}",
                        "data-meta-kind": "{kind_name(kind)}",
                        style: "{style}",
                        "{segment.text}"
                    }
                }
            }
        }
    }
}
