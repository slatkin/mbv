//! The cross-panel contracts `QueuePlaybackPanel.test.ts` deferred until this
//! panel existed: the chooser rows' brand marks, and the expanded artboard's
//! stage attributes (the stage's lead comes from `gui-art-player-overlay` D4;
//! the auto-hide control lives in the player menu, gui-player-overlay-menu).

use blitz_dom::LocalName;
use dioxus_native::prelude::*;

use super::harness::*;
use crate::art::GuiArtRef;
use crate::bridge::frame::playback::GuiPlayerControls;

/// Contract (`QueuePlaybackPanel.test.ts`, main cafcbc239): a chooser row
/// paints the brand mark of its target kind.
#[test]
fn a_chooser_row_paints_the_brand_mark_of_its_target_kind() {
    let mut fixture = built_sized(panel_tree_app);
    let mut sections = fixture.sections.clone();
    fixture.in_runtime(move || {
        sections.playback.set(playing());
        sections.overlay.set(Some(chooser()));
    });

    assert_eq!(
        fixture
            .all("[data-chooser-entry='0'] [data-brand='emby']")
            .len(),
        1
    );
    assert_eq!(
        fixture
            .all("[data-chooser-entry='1'] [data-brand='cast']")
            .len(),
        1
    );
}

/// Contract (`gui-art-player-overlay` D2, task 4.1): the stage carries
/// `data-auto-hide` and `data-playing` only while those facts hold — each is
/// an empty-valued attribute, never `"false"`, because the stylesheet's hover
/// rules test presence — and the no-image column, which paints no stage,
/// carries neither.
#[test]
fn the_stage_carries_the_auto_hide_and_playing_attributes_only_while_they_hold() {
    let mut fixture = built_sized(panel_tree_app);
    let anchor = anchor();
    let mut playhead = fixture.playhead.clone();
    let mut sections = fixture.sections.clone();
    let mut playing_frame = playing();
    playing_frame.controls = GuiPlayerControls {
        auto_hide: true,
        can_start: false,
    };
    fixture.in_runtime(move || {
        sections.playback.set(playing_frame);
        playhead.stamp(anchor);
    });

    let stage = "[data-target='visualSlot']";
    assert_eq!(
        fixture.attr_of(stage, LocalName::from("data-auto-hide")),
        Some(String::new()),
        "the stage carries the auto-hide attribute with no value"
    );
    assert_eq!(
        fixture.attr_of(stage, LocalName::from("data-playing")),
        Some(String::new()),
        "the playing transport carries the playing attribute with no value"
    );

    let mut sections = fixture.sections.clone();
    let mut placeholder = playing();
    placeholder.artwork = Some(GuiArtRef::Placeholder {
        src: "mbv-art://localhost/card/k".to_owned(),
    });
    placeholder.controls = GuiPlayerControls {
        auto_hide: true,
        can_start: false,
    };
    fixture.in_runtime(move || sections.playback.set(placeholder));

    assert!(!fixture.presents("[data-target='visualSlot']"));
    assert!(!fixture.presents("[data-auto-hide]"));
    assert!(!fixture.presents("[data-playing]"));
}
