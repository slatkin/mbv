//! The scroll shell's scroll mirror in a headless document: the hooks the
//! shell mounts (the mounted handle, the scroller's measured resize, the
//! mirror) over a plain scroller, driven through Blitz's own poll and layout
//! passes. No window opens, and nothing reaches the core.

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::reveal::measured_height_resize;
use super::use_scroll_mirror;
use crate::window::components::list_drag::resolve::ListBox;

/// The offset the list's scroll store holds when the scroller mounts.
const HELD_OFFSET: f32 = 300.0;

/// Poll and layout passes enough for the mount, the first layout, and the
/// effects and tasks they wake to settle.
const PASSES: usize = 6;

/// A scroller 100 px high over 1000 px of content, wired as the shell wires
/// its scroller, whose list's scroll store holds [`HELD_OFFSET`].
fn mirror_host() -> Element {
    let mut mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let viewport = use_signal(ListBox::default);
    let laid_out = use_signal(|| 0_u64);
    let resize = measured_height_resize(
        mounted,
        viewport,
        Callback::new(|_: (f32, f32)| {}),
        laid_out,
    );
    use_scroll_mirror(mounted, HELD_OFFSET, laid_out());
    rsx! {
        div {
            "data-scroller": "",
            style: "height: 100px; overflow-y: auto;",
            onmounted: move |event: Event<MountedData>| mounted.set(Some(event)),
            onresize: resize,
            div { style: "height: 1000px;" }
        }
    }
}

/// The host's document after the mount and its first layouts: each pass runs
/// the vdom's queued work before it lays out, as the window's frame loop does.
fn settled() -> DioxusDocument {
    let config = DocumentConfig {
        viewport: Some(Viewport::new(400, 400, 1.0, ColorScheme::Light)),
        ..DocumentConfig::default()
    };
    let mut doc = DioxusDocument::new(VirtualDom::new(mirror_host), config);
    doc.initial_build();
    for _ in 0..PASSES {
        doc.poll(None);
        doc.resolve_and_settle(0.0, None);
    }
    doc
}

/// The scroller's native scroll offset.
fn scroller_offset(doc: &DioxusDocument) -> f64 {
    let dom = doc.inner();
    let scroller = dom
        .query_selector("[data-scroller]")
        .expect("the selector is valid")
        .expect("the scroller is in the document");
    dom.get_node(scroller)
        .expect("the scroller node exists")
        .scroll_offset()
        .y
}

/// Regression (Settings -> Back left the Home and Queue lists blank at the
/// top until a wheel tick): a list that mounts again takes the offset its
/// scroll store held. The mount's mirror write lands before the scroller's
/// first layout, so Blitz clamps it to 0; the mirror must write it again once
/// the scroller has its box.
#[test]
fn a_remounted_scroller_takes_the_held_offset() {
    let doc = settled();
    assert_eq!(scroller_offset(&doc), f64::from(HELD_OFFSET));
}
