//! `machine_id_from` digests the machine-id text.

use std::fs;

use mbv_filesystem::machine_id_from;

use crate::filesystem::scratch;

#[test]
fn the_id_is_stable_and_not_the_raw_text() {
    let root = scratch::dir("the_id_is_stable_and_not_the_raw_text");
    let machine_id = root.join("machine-id");
    let copy = root.join("machine-id-copy");
    let text = "0123456789abcdef0123456789abcdef";
    fs::write(&machine_id, text).expect("write the machine-id");
    fs::write(&copy, text).expect("write a second copy");

    let id = machine_id_from(&machine_id);

    assert_eq!(id, machine_id_from(&copy));
    assert_ne!(id.as_str(), text);
}
