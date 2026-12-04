//! Public contracts of the snapclient launch vocabulary: the host id rule,
//! the exact command line, and the supervisor's pure decision table.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use rstest::rstest;

use mbv_snapcast::{
    ChildStatus, CommandLine, Decision, Launcher, PlayHereSetting, Supervisor, Trigger,
    command_line, decide, host_id_from,
};

#[rstest]
fn host_id_carries_mbv_prefix() {
    assert_eq!(host_id_from("streambox"), "mbv-streambox");
}

#[rstest]
fn host_id_trims_the_hostname() {
    assert_eq!(host_id_from("streambox\n"), "mbv-streambox");
}

#[rstest]
fn command_line_is_the_exact_snapclient_invocation() {
    let command = command_line("mbv-streambox", "192.168.1.5:1704");
    assert_eq!(
        command,
        CommandLine {
            program: "snapclient".to_string(),
            args: vec![
                "--hostID".to_string(),
                "mbv-streambox".to_string(),
                "--player".to_string(),
                "pulse".to_string(),
                "--logsink".to_string(),
                "stderr".to_string(),
                "tcp://192.168.1.5:1704".to_string(),
            ],
        }
    );
}

fn setting(on: bool, address: &str) -> PlayHereSetting {
    PlayHereSetting {
        on,
        address: address.to_string(),
    }
}

fn status(running: bool, running_address: &str, gave_up: bool) -> ChildStatus {
    ChildStatus {
        running,
        running_address: running_address.to_string(),
        gave_up,
    }
}

#[rstest]
// Play-here turns on with no child running: start one.
#[case::setting_on_starts(
    setting(true, "host:1704"),
    status(false, "", false),
    Trigger::SettingChanged,
    Decision::Start
)]
// Play-here turns off while a child runs: stop it.
#[case::setting_off_stops(
    setting(false, "host:1704"),
    status(true, "host:1704", false),
    Trigger::SettingChanged,
    Decision::Stop
)]
// Play-here off with no child running holds.
#[case::setting_off_holds(
    setting(false, "host:1704"),
    status(false, "", false),
    Trigger::SettingChanged,
    Decision::Hold
)]
// The endpoint changes while a child runs: restart it.
#[case::address_change_restarts(
    setting(true, "other:1704"),
    status(true, "host:1704", false),
    Trigger::SettingChanged,
    Decision::Restart
)]
// The same setting re-applied to a running child holds.
#[case::same_address_holds(
    setting(true, "host:1704"),
    status(true, "host:1704", false),
    Trigger::SettingChanged,
    Decision::Hold
)]
// The child exits while play-here is on: start it again.
#[case::exit_while_on_restarts(
    setting(true, "host:1704"),
    status(false, "", false),
    Trigger::ChildExited,
    Decision::Start
)]
// The child exits while play-here is off: nothing left to do.
#[case::exit_while_off_holds(
    setting(false, "host:1704"),
    status(false, "", false),
    Trigger::ChildExited,
    Decision::Hold
)]
// A missing program is never retried.
#[case::not_found_gives_up(
    setting(true, "host:1704"),
    status(false, "", false),
    Trigger::SpawnNotFound,
    Decision::GiveUp
)]
// After a give-up, child events hold until the setting changes.
#[case::gave_up_holds_on_exit(
    setting(true, "host:1704"),
    status(false, "", true),
    Trigger::ChildExited,
    Decision::Hold
)]
// A setting change after a give-up starts again.
#[case::setting_change_clears_give_up(
    setting(true, "host:1704"),
    status(false, "", true),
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
}

/// A launcher fake shared with the supervisor: it records spawns and stops
/// and can be scripted to report the program as missing or not runnable.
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
}

impl Launcher for FakeLauncher {
    fn spawn(&mut self, _command: &CommandLine) -> io::Result<()> {
        self.record.borrow_mut().spawns += 1;
        if self.record.borrow().missing {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no snapclient"));
        }
        if self.record.borrow().denied {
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
    let mut supervisor = Supervisor::new(launcher.clone(), setting(true, "host:1704"));

    assert!(supervisor.gave_up());
    assert_eq!(launcher.spawns(), 1);

    supervisor.child_exited();
    assert_eq!(launcher.spawns(), 1);

    supervisor.apply_setting(setting(true, "host:1704"));
    assert_eq!(launcher.spawns(), 2);
    assert!(supervisor.gave_up());
}

#[rstest]
fn running_child_stops_once_when_play_here_turns_off() {
    let launcher = FakeLauncher::new();
    let mut supervisor = Supervisor::new(launcher.clone(), setting(true, "host:1704"));
    assert_eq!(launcher.spawns(), 1);

    supervisor.apply_setting(setting(false, "host:1704"));
    assert_eq!(launcher.stops(), 1);

    supervisor.child_exited();
    assert_eq!(launcher.spawns(), 1);
    assert_eq!(launcher.stops(), 1);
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
    let mut supervisor = Supervisor::new(launcher.clone(), setting(true, "host:1704"));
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
    let mut supervisor = Supervisor::new(launcher.clone(), setting(true, "host:1704"));
    assert!(supervisor.gave_up());

    supervisor.apply_setting(setting(false, "host:1704"));
    assert!(!supervisor.gave_up());

    supervisor.apply_setting(setting(true, "host:1704"));
    assert_eq!(launcher.spawns(), 2);
    assert!(supervisor.gave_up());
}
