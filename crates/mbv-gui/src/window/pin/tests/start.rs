//! The startup pin decisions (design D10). The recording host stands in for the
//! panel host, so a requested start runs without a compositor.

use std::num::NonZeroU16;

use mbv_config::{GuiPanelWidths, PanelAccentColor, PanelConfig, PanelSide};

use super::super::host::{Edge, Gutters, PanelOptions, Reserve};
use super::super::start::{PinStart, initial_pin_state, open_startup_pin, startup_options};
use super::super::state::{PinState, PinnedView};
use super::{Call, RecordingHost};
use crate::window::app::views::MiniView;

/// A right-docked panel that reserves its width and draws an accent ring.
fn panel() -> PanelConfig {
    PanelConfig {
        side: PanelSide::Right,
        reserve: true,
        gutter_top: 4,
        gutter_bottom: 6,
        gutter_left: 8,
        gutter_right: 10,
        accent: true,
        accent_color: PanelAccentColor([0x10, 0x20, 0x30]),
        accent_width: NonZeroU16::new(3).unwrap_or(NonZeroU16::MIN),
    }
}

fn saved_widths() -> GuiPanelWidths {
    GuiPanelWidths {
        queue: Some(560),
        ..GuiPanelWidths::default()
    }
}

fn pinned_start() -> PinStart {
    PinStart::new(panel(), saved_widths(), true)
}

fn expected_options() -> PanelOptions {
    PanelOptions {
        edge: Edge::Right,
        size_px: 560,
        reserve: Reserve::Push,
        focus_ring: Some((0x10, 0x20, 0x30, 3)),
        gutters: Gutters {
            top: 4,
            bottom: 6,
            left: 8,
            right: 10,
        },
        tween_ms: 200,
    }
}

#[test]
fn a_saved_pin_starts_at_the_stored_queue_width_with_the_panel_facts() {
    assert_eq!(startup_options(&pinned_start()), Some(expected_options()));
}

#[test]
fn an_accepted_startup_pin_marks_accepted_and_starts_queue_pinned() {
    let host = RecordingHost::default();
    let start = pinned_start();

    let opened = open_startup_pin(&start, &host);

    assert!(opened);
    assert!(start.accepted());
    assert_eq!(host.calls(), [Call::Open(expected_options())]);
    assert_eq!(
        initial_pin_state(&start),
        PinState::Pinned {
            view: PinnedView::Queue,
            pick: MiniView::Queue,
        }
    );
}

#[test]
fn a_refused_startup_pin_leaves_the_start_unpinned() {
    let host = RecordingHost::default();
    host.refuse_next("the output has no room");
    let start = pinned_start();

    let opened = open_startup_pin(&start, &host);

    assert!(!opened);
    assert!(!start.accepted());
    assert_eq!(host.calls(), [Call::Open(expected_options())]);
    assert_eq!(initial_pin_state(&start), PinState::Unpinned);
}

#[test]
fn a_saved_unpinned_start_makes_no_host_call() {
    let host = RecordingHost::default();
    let start = PinStart::new(panel(), saved_widths(), false);

    let opened = open_startup_pin(&start, &host);

    assert!(!opened);
    assert_eq!(host.calls(), [] as [Call; 0]);
    assert_eq!(initial_pin_state(&start), PinState::Unpinned);
}
