//! The leaf adapters' mapping contracts: each act a surface owns resolves to
//! the `Msg` the matching TUI pointer path emits, over the target the window
//! painted.

use super::{PaintedChoices, PlaybackLeaf, QueueLeaf, TransportAvailability};
use crate::bridge::intent::GuiPointerGesture;
use crate::bridge::layout::{QueuePlaybackTargetId, QueueTargetId, RegionTarget, SpeakerTargetId};
use mbv_queue::NamedQueueId;
use mbv_ui_msg::{Msg, PlaybackRequest, ShellRequest};
use rstest::rstest;

/// Which surface leaf a case routes through.
#[derive(Clone, Copy, Debug)]
enum Leaf {
    Queue,
    Playback,
}

/// The `Msg` `leaf` emits for `gesture` on `target`: every transport control is
/// available and the choice lists hold nothing.
fn emitted(leaf: Leaf, target: &RegionTarget, gesture: GuiPointerGesture) -> Option<Msg> {
    let painted = PaintedChoices::default();
    match leaf {
        Leaf::Queue => QueueLeaf::act(target, gesture),
        Leaf::Playback => {
            let availability = TransportAvailability {
                stop: true,
                previous: true,
                next: true,
            };
            PlaybackLeaf::new(availability, &painted).act(target, gesture)
        }
    }
}

/// Contract (design D8): the leaf that owns a painted target emits the `Msg`
/// the matching TUI pointer path emits — the target the component painted
/// selects the arm, and the leaf keeps no hit map.
#[rstest]
#[case::queue_filter(
    Leaf::Queue,
    RegionTarget::Queue(QueueTargetId::Filter),
    GuiPointerGesture::Press,
    Msg::Playback(PlaybackRequest::ActivateQueueFilter)
)]
#[case::queue_chooser_entry(
    Leaf::Queue,
    RegionTarget::Queue(QueueTargetId::QueueChooserEntry(7)),
    GuiPointerGesture::Press,
    Msg::Playback(PlaybackRequest::QueueChooserEntry(Some(NamedQueueId::from_raw(7))))
)]
#[case::queue_chooser_entry_rename(
    Leaf::Queue,
    RegionTarget::Queue(QueueTargetId::QueueChooserEntryRename(7)),
    GuiPointerGesture::Press,
    Msg::Playback(PlaybackRequest::RenameQueue(NamedQueueId::from_raw(7)))
)]
#[case::queue_chooser_entry_close(
    Leaf::Queue,
    RegionTarget::Queue(QueueTargetId::QueueChooserEntryClose(7)),
    GuiPointerGesture::Press,
    Msg::Playback(PlaybackRequest::CloseQueue(NamedQueueId::from_raw(7)))
)]
#[case::queue_video_in_window(
    Leaf::Queue,
    RegionTarget::Queue(QueueTargetId::ToggleVideoInWindow),
    GuiPointerGesture::Press,
    Msg::Playback(PlaybackRequest::ToggleVideoInWindow)
)]
#[case::queue_menu_entry(
    Leaf::Queue,
    RegionTarget::Queue(QueueTargetId::RowMenuEntry(2)),
    GuiPointerGesture::Press,
    Msg::Shell(Box::new(ShellRequest::ContextMenuSelect(2)))
)]
#[case::playback_play_pause(
    Leaf::Playback,
    RegionTarget::QueuePlayback(QueuePlaybackTargetId::PlayPause),
    GuiPointerGesture::Press,
    Msg::Playback(PlaybackRequest::TogglePlayPause)
)]
#[case::playback_seekbar(
    Leaf::Playback,
    RegionTarget::QueuePlayback(QueuePlaybackTargetId::Seekbar),
    GuiPointerGesture::Seek(0.25),
    Msg::Playback(PlaybackRequest::SeekTo(0.25))
)]
#[case::speaker_control(
    Leaf::Playback,
    RegionTarget::Speaker(SpeakerTargetId::Control),
    GuiPointerGesture::Press,
    Msg::Playback(PlaybackRequest::ToggleSpeakerDropdown)
)]
#[case::speaker_mute(
    Leaf::Playback,
    RegionTarget::Speaker(SpeakerTargetId::Mute),
    GuiPointerGesture::Press,
    Msg::Playback(PlaybackRequest::ToggleMute)
)]
#[case::speaker_system_default(
    Leaf::Playback,
    RegionTarget::Speaker(SpeakerTargetId::SystemDefault),
    GuiPointerGesture::Press,
    Msg::Playback(PlaybackRequest::ChooseAudioOutput(None))
)]
#[case::speaker_device_by_name(
    Leaf::Playback,
    RegionTarget::Speaker(SpeakerTargetId::Device("bluez_output.headset".to_owned())),
    GuiPointerGesture::Press,
    Msg::Playback(PlaybackRequest::ChooseAudioOutput(Some(
        "bluez_output.headset".to_owned()
    )))
)]
#[case::speaker_volume_slide(
    Leaf::Playback,
    RegionTarget::Speaker(SpeakerTargetId::Volume),
    GuiPointerGesture::Slide(70),
    Msg::Playback(PlaybackRequest::SetPlayerVolume(70))
)]
fn a_painted_target_emits_its_leafs_msg(
    #[case] leaf: Leaf,
    #[case] target: RegionTarget,
    #[case] gesture: GuiPointerGesture,
    #[case] expected: Msg,
) {
    assert_eq!(emitted(leaf, &target, gesture), Some(expected));
}

/// Contract (design D5): a press on the Stop target emits `PlaybackRequest::Stop`
/// only while the transport reports Stop available.
#[rstest]
#[case::available(true, Some(Msg::Playback(PlaybackRequest::Stop)))]
#[case::unavailable(false, None)]
fn a_stop_press_emits_stop_only_while_available(
    #[case] available: bool,
    #[case] expected: Option<Msg>,
) {
    let painted = PaintedChoices::default();
    let availability = TransportAvailability {
        stop: available,
        previous: true,
        next: true,
    };
    let mut leaf = PlaybackLeaf::new(availability, &painted);
    assert_eq!(
        leaf.act(
            &RegionTarget::QueuePlayback(QueuePlaybackTargetId::Stop),
            GuiPointerGesture::Press,
        ),
        expected
    );
}

/// A left press on the player menu's auto-hide entry runs the entry
/// through the select request, whose App-side effect applies the same
/// execution the menu's Enter applies and closes the menu with it
/// (gui-player-overlay-menu).
#[test]
fn a_press_on_the_player_menu_entry_selects_it() {
    let painted = PaintedChoices::default();
    let mut leaf = PlaybackLeaf::new(
        TransportAvailability {
            stop: false,
            previous: false,
            next: false,
        },
        &painted,
    );
    assert_eq!(
        leaf.act(
            &RegionTarget::QueuePlayback(QueuePlaybackTargetId::PlayerMenuEntry),
            GuiPointerGesture::Press,
        ),
        Some(Msg::Playback(PlaybackRequest::PlayerMenuSelect))
    );
}

/// Contract (design D8): a double-click on a painted queue target activates
/// nothing — the QUEUE list sends a row's activation as a `GuiListIntent`.
#[test]
fn a_double_click_on_a_painted_queue_target_activates_nothing() {
    assert_eq!(
        QueueLeaf::act(
            &RegionTarget::Queue(QueueTargetId::Filter),
            GuiPointerGesture::DoubleClick,
        ),
        None
    );
}
