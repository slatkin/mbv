//! The `[output_priority]` table (change `output-priority`, design D5): the
//! saved ranking of this machine's output devices, and the save that writes it
//! beside every other table.

use std::path::PathBuf;

use mbv_config::{OutputPriority, PriorityDevice, parse_config, save_output_priority_at};
use rstest::rstest;

/// A unique scratch directory that removes itself on drop. No test here reads
/// a real config directory.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "mbv-output-priority-{tag}-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn config(&self) -> PathBuf {
        self.0.join("config.toml")
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Contract: `[output_priority]` is the saved ranking of this machine's output
/// devices, and its array order is the rank. An entry that names both or
/// neither of `bluetooth` and `sink` is dropped, and an absent table is an
/// empty ranking.
#[rstest]
#[case::absent_table("", vec![])]
#[case::entries_keep_their_rank_order(
    "[output_priority]\ndevices = [\n  { bluetooth = \"38:18:4C:06:A8:BD\", label = \"WH-1000XM3\" },\n  { sink = \"alsa_output.usb-FiiO_BTA30_PRO-00.playback.0.0\", label = \"FiiO BTA30 PRO\" },\n]\n",
    vec![
        PriorityDevice::Bluetooth {
            address: "38:18:4C:06:A8:BD".to_string(),
            label: "WH-1000XM3".to_string(),
        },
        PriorityDevice::Sink {
            name: "alsa_output.usb-FiiO_BTA30_PRO-00.playback.0.0".to_string(),
            label: "FiiO BTA30 PRO".to_string(),
        },
    ]
)]
#[case::an_entry_with_both_keys_is_dropped(
    "[output_priority]\ndevices = [\n  { bluetooth = \"38:18:4C:06:A8:BD\", sink = \"alsa_output.both\", label = \"Both\" },\n  { sink = \"alsa_output.kept\", label = \"Kept\" },\n]\n",
    vec![PriorityDevice::Sink {
        name: "alsa_output.kept".to_string(),
        label: "Kept".to_string(),
    }]
)]
#[case::an_entry_with_neither_key_is_dropped(
    "[output_priority]\ndevices = [\n  { label = \"Neither\" },\n  { bluetooth = \"38:18:4C:06:A8:BD\", label = \"WH-1000XM3\" },\n]\n",
    vec![PriorityDevice::Bluetooth {
        address: "38:18:4C:06:A8:BD".to_string(),
        label: "WH-1000XM3".to_string(),
    }]
)]
fn the_output_priority_table_parses_as_a_ranking(
    #[case] body: &str,
    #[case] expected: Vec<PriorityDevice>,
) {
    let cfg = parse_config(body).unwrap();
    assert_eq!(cfg.output_priority.devices, expected);
}

/// Contract: the ranking has its own save, which holds the shared config lock
/// across its read-modify-write, so it keeps every other table already in the
/// file.
#[test]
fn a_priority_save_keeps_an_existing_snapcast_table() {
    let scratch = ScratchDir::new("keeps-snapcast");
    let path = scratch.config();
    std::fs::write(&path, "[snapcast]\nhost = \"snap.example\"\n").unwrap();
    let priority = OutputPriority {
        devices: vec![PriorityDevice::Sink {
            name: "alsa_output.usb-FiiO_BTA30_PRO-00.playback.0.0".to_string(),
            label: "FiiO BTA30 PRO".to_string(),
        }],
    };

    save_output_priority_at(&path, &priority).unwrap();

    let saved = parse_config(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved.output_priority, priority);
    let setup = saved.snapcast_setup.expect("the [snapcast] table is kept");
    assert_eq!(setup.host, "snap.example");
}
