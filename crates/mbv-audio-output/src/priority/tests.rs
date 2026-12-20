use super::*;
use rstest::rstest;

fn sink(name: &str, bluetooth_address: Option<&str>) -> OutputDevice {
    OutputDevice {
        name: name.to_string(),
        description: name.to_string(),
        bluetooth_address: bluetooth_address.map(str::to_string),
    }
}

fn bluetooth(address: &str) -> PriorityDevice {
    PriorityDevice::Bluetooth {
        address: address.to_string(),
        label: "Headset".to_string(),
    }
}

fn ranked(name: &str) -> PriorityDevice {
    PriorityDevice::Sink {
        name: name.to_string(),
        label: name.to_string(),
    }
}

#[rstest]
#[case("bluez_output.F4_2B_7D_11_33_6D.1", Some("F4:2B:7D:11:33:6D"))]
#[case("bluez_output.F4_2B_7D_11_33_6D.10", Some("F4:2B:7D:11:33:6D"))]
#[case("alsa_output.pci-0000_00_1f.3.analog-stereo", None)]
fn bluetooth_address_comes_from_the_node_name(#[case] name: &str, #[case] expected: Option<&str>) {
    assert_eq!(bluetooth_address(name).as_deref(), expected);
}

#[rstest]
#[case(
    vec![ranked("speakers"), ranked("headset")],
    vec![sink("headset", None), sink("speakers", None)],
    Some("speakers")
)]
#[case(
    vec![ranked("speakers"), ranked("headset")],
    vec![sink("headset", None)],
    Some("headset")
)]
#[case(
    vec![bluetooth("f4:2b:7d:11:33:6d")],
    vec![sink(
        "bluez_output.F4_2B_7D_11_33_6D.1",
        Some("F4:2B:7D:11:33:6D")
    )],
    Some("bluez_output.F4_2B_7D_11_33_6D.1")
)]
#[case(vec![ranked("speakers")], vec![sink("headset", None)], None)]
fn pick_returns_the_highest_ranked_present_sink(
    #[case] ranking: Vec<PriorityDevice>,
    #[case] sinks: Vec<OutputDevice>,
    #[case] expected: Option<&str>,
) {
    assert_eq!(pick(&ranking, &sinks), expected);
}
