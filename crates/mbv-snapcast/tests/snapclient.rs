//! Public contracts of the snapclient launch vocabulary: the host id rule,
//! the exact command line, and the supervisor's pure decision table.

use std::cell::RefCell;
use std::io;
use std::path::PathBuf;
use std::rc::Rc;

use rstest::rstest;

use mbv_snapcast::{
    ChildStatus, ClientCert, CommandLine, Decision, Launcher, Mixer, PlayHereSetting, Player,
    SnapclientOptions, Supervisor, TlsOptions, Trigger, command_line, decide, host_id,
    host_id_from,
};

#[rstest]
fn host_id_carries_mbv_prefix() {
    assert_eq!(host_id_from("streambox"), "mbv-streambox");
}

#[rstest]
fn host_id_trims_the_hostname() {
    assert_eq!(host_id_from("streambox\n"), "mbv-streambox");
}

fn options(player: Player) -> SnapclientOptions {
    SnapclientOptions {
        player,
        mixer: None,
        soundcard: None,
        latency_ms: None,
        tls: None,
    }
}

/// The exact argument list the base invocation produces for `player`, with
/// `extra` — one launch option's arguments — before the trailing stream URL.
fn expected_args(player: Player, extra: &[&str]) -> Vec<String> {
    let mut args = vec![
        "--hostID".to_string(),
        "mbv-streambox".to_string(),
        "--player".to_string(),
        player.as_str().to_string(),
        "--logsink".to_string(),
        "stderr".to_string(),
    ];
    args.extend(extra.iter().map(|arg| (*arg).to_string()));
    args.push("tcp://192.168.1.5:1704".to_string());
    args
}

#[rstest]
// No option set: the command line names the default player and carries no
// launch option beyond it.
#[case::pulse_defaults(options(Player::Pulse), &[])]
// The chosen player always reaches the command line, so a Pulse setup and an
// ALSA setup differ in `--player` alone while no ALSA option is set.
#[case::alsa_player_only(options(Player::Alsa), &[])]
// The mixer applies to both players: it configures how snapclient sets the
// volume, not which backend opens the device.
#[case::mixer_under_pulse(
    SnapclientOptions { mixer: Some(Mixer::Hardware), ..options(Player::Pulse) },
    &["--mixer", "hardware"]
)]
#[case::soundcard_under_alsa(
    SnapclientOptions {
        soundcard: Some("alsa_output.pci-0000_00_1f.3".to_string()),
        ..options(Player::Alsa)
    },
    &["--soundcard", "alsa_output.pci-0000_00_1f.3"]
)]
#[case::latency_under_alsa(
    SnapclientOptions { latency_ms: Some(200), ..options(Player::Alsa) },
    &["--latency", "200"]
)]
#[case::every_option_under_alsa(
    SnapclientOptions {
        player: Player::Alsa,
        mixer: Some(Mixer::Software),
        soundcard: Some("dmix".to_string()),
        latency_ms: Some(150),
        tls: None,
    },
    &["--mixer", "software", "--soundcard", "dmix", "--latency", "150"]
)]
// The pulse player ignores both ALSA options, so a saved soundcard and latency
// pass no argument while the player is pulse.
#[case::pulse_ignores_the_alsa_options(
    SnapclientOptions {
        soundcard: Some("alsa_output.speakers".to_string()),
        latency_ms: Some(200),
        ..options(Player::Pulse)
    },
    &[]
)]
// An empty sound card names no device, so it passes no `--soundcard` even
// under the player that applies one.
#[case::empty_soundcard_under_alsa(
    SnapclientOptions { soundcard: Some(String::new()), ..options(Player::Alsa) },
    &[]
)]
fn command_line_names_the_player_and_only_the_options_its_player_applies(
    #[case] options: SnapclientOptions,
    #[case] extra: &[&str],
) {
    let command = command_line("mbv-streambox", "192.168.1.5:1704", &options);
    assert_eq!(command.program, "snapclient");
    assert_eq!(command.args, expected_args(options.player, extra));
}

/// TLS options with the CA file `ca_file` and no client pair.
fn tls_with_ca(ca_file: Option<&str>) -> TlsOptions {
    TlsOptions {
        ca_file: ca_file.map(PathBuf::from),
        client_cert: None,
    }
}

/// TLS options with no CA file and a client pair.
fn tls_with_client_pair() -> TlsOptions {
    TlsOptions {
        ca_file: None,
        client_cert: Some(ClientCert {
            cert_file: PathBuf::from("/etc/snapcast/client.crt"),
            key_file: PathBuf::from("/etc/snapcast/client.key"),
        }),
    }
}

/// Contract (change `add-snapcast-wss`, design D8): a TLS stream is
/// `wss://`, always with `--server-cert` — snapclient verifies nothing
/// without it — in its `=<ca>` form for a CA file, plus the client pair's
/// flags; `--key-password` never appears.
#[rstest]
#[case::default_certificates(tls_with_ca(None), &["--server-cert"])]
#[case::ca_file(
    tls_with_ca(Some("/etc/snapcast/ca.pem")),
    &["--server-cert=/etc/snapcast/ca.pem"]
)]
#[case::client_pair(
    tls_with_client_pair(),
    &[
        "--server-cert",
        "--cert",
        "/etc/snapcast/client.crt",
        "--cert-key",
        "/etc/snapcast/client.key",
    ]
)]
fn a_tls_stream_is_wss_with_the_certificate_flags(#[case] tls: TlsOptions, #[case] extra: &[&str]) {
    let options = SnapclientOptions {
        tls: Some(tls),
        ..options(Player::Pulse)
    };
    let command = command_line("mbv-streambox", "192.168.1.5:1788", &options);
    let mut expected = expected_args(Player::Pulse, extra);
    expected.pop();
    expected.push("wss://192.168.1.5:1788".to_string());
    assert_eq!(command.args, expected);
}

fn play_here(on: bool, address: &str) -> PlayHereSetting {
    PlayHereSetting {
        on,
        address: address.to_string(),
        player: Player::Pulse,
        mixer: None,
        soundcard: None,
        latency_ms: None,
        tls: None,
    }
}

fn status(running_setting: Option<PlayHereSetting>, gave_up: bool) -> ChildStatus {
    ChildStatus {
        running_setting,
        gave_up,
    }
}

#[rstest]
// Play-here turns on with no child running: start one.
#[case::setting_on_starts(
    play_here(true, "host:1704"),
    status(None, false),
    Trigger::SettingChanged,
    Decision::Start
)]
// Play-here turns off while a child runs: stop it.
#[case::setting_off_stops(
    play_here(false, "host:1704"),
    status(Some(play_here(true, "host:1704")), false),
    Trigger::SettingChanged,
    Decision::Stop
)]
// Play-here off with no child running holds.
#[case::setting_off_holds(
    play_here(false, "host:1704"),
    status(None, false),
    Trigger::SettingChanged,
    Decision::Hold
)]
// The endpoint changes while a child runs: restart it.
#[case::address_change_restarts(
    play_here(true, "other:1704"),
    status(Some(play_here(true, "host:1704")), false),
    Trigger::SettingChanged,
    Decision::Restart
)]
// The same setting re-applied to a running child holds.
#[case::same_address_holds(
    play_here(true, "host:1704"),
    status(Some(play_here(true, "host:1704")), false),
    Trigger::SettingChanged,
    Decision::Hold
)]
// The comparison covers the whole setting: an option-only change restarts
// the running child, not just an endpoint change.
#[case::mixer_change_restarts(
    PlayHereSetting { mixer: Some(Mixer::Hardware), ..play_here(true, "host:1704") },
    status(Some(play_here(true, "host:1704")), false),
    Trigger::SettingChanged,
    Decision::Restart
)]
#[case::soundcard_change_restarts(
    PlayHereSetting {
        soundcard: Some("alsa_output.speakers".to_string()),
        ..play_here(true, "host:1704")
    },
    status(Some(play_here(true, "host:1704")), false),
    Trigger::SettingChanged,
    Decision::Restart
)]
#[case::latency_change_restarts(
    PlayHereSetting { latency_ms: Some(100), ..play_here(true, "host:1704") },
    status(Some(play_here(true, "host:1704")), false),
    Trigger::SettingChanged,
    Decision::Restart
)]
// The whole setting includes the player: changing it alone restarts the child,
// because the running one was launched with the other backend.
#[case::player_change_restarts(
    PlayHereSetting { player: Player::Alsa, ..play_here(true, "host:1704") },
    status(Some(play_here(true, "host:1704")), false),
    Trigger::SettingChanged,
    Decision::Restart
)]
#[case::tls_change_restarts(
    PlayHereSetting { tls: Some(tls_with_ca(Some("/ca.pem"))), ..play_here(true, "host:1788") },
    status(Some(PlayHereSetting { tls: Some(tls_with_ca(None)), ..play_here(true, "host:1788") }), false),
    Trigger::SettingChanged,
    Decision::Restart
)]
// The child exits while play-here is on: start it again.
#[case::exit_while_on_restarts(
    play_here(true, "host:1704"),
    status(None, false),
    Trigger::ChildExited,
    Decision::Start
)]
// The child exits while play-here is off: nothing left to do.
#[case::exit_while_off_holds(
    play_here(false, "host:1704"),
    status(None, false),
    Trigger::ChildExited,
    Decision::Hold
)]
// A missing program is never retried.
#[case::not_found_gives_up(
    play_here(true, "host:1704"),
    status(None, false),
    Trigger::SpawnNotFound,
    Decision::GiveUp
)]
// After a give-up, child events hold until the setting changes.
#[case::gave_up_holds_on_exit(
    play_here(true, "host:1704"),
    status(None, true),
    Trigger::ChildExited,
    Decision::Hold
)]
// A setting change after a give-up starts again.
#[case::setting_change_clears_give_up(
    play_here(true, "host:1704"),
    status(None, true),
    Trigger::SettingChanged,
    Decision::Start
)]
fn decision_table(
    #[case] setting: PlayHereSetting,
    #[case] status: ChildStatus,
    #[case] trigger: Trigger,
    #[case] expected: Decision,
) {
    assert_eq!(decide(&setting, &status, trigger), expected);
}

struct FakeRecord {
    spawns: usize,
    stops: usize,
    missing: bool,
    denied: bool,
    last_command: Option<CommandLine>,
}

/// A launcher fake shared with the supervisor: it records spawns, stops, and
/// the last command line it was handed, and can be scripted to report the
/// program as missing or not runnable.
#[derive(Clone)]
struct FakeLauncher {
    record: Rc<RefCell<FakeRecord>>,
}

impl FakeLauncher {
    fn new() -> Self {
        Self {
            record: Rc::new(RefCell::new(FakeRecord {
                spawns: 0,
                stops: 0,
                missing: false,
                denied: false,
                last_command: None,
            })),
        }
    }

    fn script_missing(&self) {
        self.record.borrow_mut().missing = true;
    }

    fn script_denied(&self) {
        self.record.borrow_mut().denied = true;
    }

    fn spawns(&self) -> usize {
        self.record.borrow().spawns
    }

    fn stops(&self) -> usize {
        self.record.borrow().stops
    }

    fn last_command(&self) -> Option<CommandLine> {
        self.record.borrow().last_command.clone()
    }
}

impl Launcher for FakeLauncher {
    fn spawn(&mut self, command: &CommandLine) -> io::Result<()> {
        let mut record = self.record.borrow_mut();
        record.spawns += 1;
        record.last_command = Some(command.clone());
        if record.missing {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no snapclient"));
        }
        if record.denied {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "snapclient is not executable",
            ));
        }
        Ok(())
    }

    fn stop(&mut self) {
        self.record.borrow_mut().stops += 1;
    }
}

#[rstest]
fn missing_program_gives_up_until_the_setting_is_reapplied() {
    let launcher = FakeLauncher::new();
    launcher.script_missing();
    let mut supervisor = Supervisor::new(launcher.clone(), play_here(true, "host:1704"));

    assert!(supervisor.gave_up());
    assert_eq!(launcher.spawns(), 1);

    supervisor.child_exited();
    assert_eq!(launcher.spawns(), 1);

    supervisor.apply_setting(play_here(true, "host:1704"));
    assert_eq!(launcher.spawns(), 2);
    assert!(supervisor.gave_up());
}

#[rstest]
fn running_child_stops_once_when_play_here_turns_off() {
    let launcher = FakeLauncher::new();
    let mut supervisor = Supervisor::new(launcher.clone(), play_here(true, "host:1704"));
    assert_eq!(launcher.spawns(), 1);

    supervisor.apply_setting(play_here(false, "host:1704"));
    assert_eq!(launcher.stops(), 1);

    supervisor.child_exited();
    assert_eq!(launcher.spawns(), 1);
    assert_eq!(launcher.stops(), 1);
}

/// Contract: an option-only change reaches the running child — the supervisor
/// stops the child and starts a new one with the updated command line, the
/// same decision path an address change takes (design D3, spec "Option changes
/// restart the running child").
#[rstest]
fn option_change_restarts_the_running_child() {
    let launcher = FakeLauncher::new();
    let mut supervisor = Supervisor::new(launcher.clone(), play_here(true, "host:1704"));
    assert_eq!(launcher.spawns(), 1);

    supervisor.apply_setting(PlayHereSetting {
        mixer: Some(Mixer::Software),
        ..play_here(true, "host:1704")
    });

    assert_eq!(launcher.stops(), 1);
    assert_eq!(launcher.spawns(), 2);
    let expected = command_line(
        &host_id(),
        "host:1704",
        &SnapclientOptions {
            mixer: Some(Mixer::Software),
            ..options(Player::Pulse)
        },
    );
    assert_eq!(launcher.last_command(), Some(expected));
}

/// Contract: a non-NotFound first spawn failure does not latch the give-up
/// and the retry the supervisor thread injects after the backoff (the
/// `child_exited` observation) spawns again while the setting stays on —
/// unlike a missing program, which never retries (2026-12-03 PR 1091
/// review: a `PermissionDenied` first spawn used to park the supervisor
/// thread until the next setting change).
#[rstest]
fn non_not_found_first_spawn_failure_still_retries() {
    let launcher = FakeLauncher::new();
    launcher.script_denied();
    let mut supervisor = Supervisor::new(launcher.clone(), play_here(true, "host:1704"));
    assert_eq!(launcher.spawns(), 1);
    assert!(!supervisor.gave_up());

    supervisor.child_exited();
    assert_eq!(launcher.spawns(), 2);
    assert!(!supervisor.gave_up());
}

/// Contract: a give-up latch does not survive play-here turning off —
/// a missing program is irrelevant while nothing should run, so the
/// disabling act answers applied and turning play-here back on tries the
/// program again (a give-up that held across the off state made the
/// daemon answer `ProgramMissing` for the act of disabling itself).
#[rstest]
fn gave_up_clears_when_play_here_turns_off() {
    let launcher = FakeLauncher::new();
    launcher.script_missing();
    let mut supervisor = Supervisor::new(launcher.clone(), play_here(true, "host:1704"));
    assert!(supervisor.gave_up());

    supervisor.apply_setting(play_here(false, "host:1704"));
    assert!(!supervisor.gave_up());

    supervisor.apply_setting(play_here(true, "host:1704"));
    assert_eq!(launcher.spawns(), 2);
    assert!(supervisor.gave_up());
}
