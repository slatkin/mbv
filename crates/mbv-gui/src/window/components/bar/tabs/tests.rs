//! Headless tests of the tab strip's measure (`add-miniview-navigation-rail`
//! design D2): a destination tab's lead icon is part of its width, so the
//! strip's overflow window counts it. The measure is pure; only the tabs'
//! callbacks need a mounted scope.

use std::sync::mpsc::{Sender, channel};

use dioxus_native::prelude::*;

use super::{BarTab, tab_widths, tab_window};
use crate::gui_core::GuiLibraryIcon;
use crate::window::components::control::glyph::ControlGlyph;

/// One destination tab labelled `label`, carrying `lead`.
fn tab(label: &str, lead: Option<ControlGlyph>) -> BarTab {
    BarTab {
        label: label.to_owned(),
        current: false,
        glyph: None,
        lead,
        onpress: Callback::new(|()| {}),
        attrs: Vec::new(),
    }
}

/// The two tabs the measure is read over, with and without their lead glyph.
fn tabs(lead: Option<ControlGlyph>) -> [BarTab; 2] {
    [tab("Music", lead), tab("Movies", lead)]
}

/// The ends of the window a strip as wide as two bare tabs gives the bare tabs
/// and the same tabs carrying their lead glyph: `(bare, lead)`. The tabs are
/// built in a mounted scope, which `Callback::new` needs.
fn window_ends() -> (usize, usize) {
    let (sender, receiver) = channel::<(usize, usize)>();
    let mut vdom = VirtualDom::new_with_props(
        |sender: Sender<(usize, usize)>| {
            let bare = tab_widths(&tabs(None));
            let lead = tab_widths(&tabs(Some(ControlGlyph::Library(GuiLibraryIcon::Music))));
            let avail = bare.iter().sum::<f32>();
            let ends = (
                tab_window(&bare, 0, avail).end,
                tab_window(&lead, 0, avail).end,
            );
            let _ = sender.send(ends);
            rsx! {}
        },
        sender,
    );
    vdom.rebuild_in_place();
    receiver.try_recv().expect("the windows reach the test")
}

/// Contract (design D2 of `add-miniview-navigation-rail`; spec *The rail and
/// the tab bar show the same icon*): a tab measures its lead glyph and the gap
/// before its label wider, so a strip as wide as two bare tabs holds both of
/// them and only the first of the two that carry their icon.
#[test]
fn the_tab_window_counts_each_tabs_lead_glyph() {
    let (bare, lead) = window_ends();
    assert_eq!(bare, 2, "the window hid a bare tab it had room for");
    assert_eq!(lead, 1, "the window did not count the lead glyph");
}
