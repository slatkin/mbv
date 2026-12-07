# Spec Delta

## ADDED Requirements

### Requirement: mbvd connect installs Subsonic locally
`mbvd --connect subsonic` SHALL run on the packaged-daemon host under the daemon runtime identity and SHALL install, repair, or replace that owner's singleton Subsonic Service. It SHALL prompt locally for the server URL, the username, and the password, validate them with `ping`, and commit only after validation succeeds. A non-interactive invocation, or one combined with a daemon, export, or quit selector, SHALL exit `2` without changing persisted or active Subsonic state.

#### Scenario: Administrator starts Subsonic setup
- **WHEN** the administrator runs `mbvd --connect subsonic` from an interactive terminal
- **THEN** the command prompts locally for the server URL, the username, and the password

#### Scenario: Candidate is rejected or unreachable
- **WHEN** validation of the candidate fails
- **THEN** the command reports a classified failure, persists nothing, and keeps an existing working setup unchanged

#### Scenario: Different server replaces the setup
- **WHEN** a validated candidate names a different server
- **THEN** the command clears the state that the previous Subsonic setup owns before it commits, and keeps the state of other Services

### Requirement: mbvd disconnect removes Subsonic without confirmation
`mbvd --disconnect subsonic` SHALL remove the packaged owner's Subsonic setup, password, and Subsonic-owned state with no confirmation prompt, and SHALL report that the durable credential was removed. An unsupported or non-interactive invocation SHALL exit `2` without changing state.

#### Scenario: Administrator disconnects Subsonic
- **WHEN** the administrator runs `mbvd --disconnect subsonic`
- **THEN** the setup, the password, and the Subsonic queue items are removed with no prompt

#### Scenario: No Subsonic setup exists
- **WHEN** the command runs while no Subsonic setup is installed
- **THEN** it reports the absent state without an error for the missing files

### Requirement: Subsonic administration reconciles a running owner
After a durable Subsonic commit or removal, the administrative command SHALL ask a running packaged daemon to reread its own Subsonic storage by sending `CtrlCmd::ApplyServiceSetup { kind: ServiceKind::Subsonic, revision }` over the daemon's local Unix ctrl socket only. A durable commit SHALL be kept if live reconciliation fails, and the command SHALL then report that a restart is required.

#### Scenario: Running owner applies the commit
- **WHEN** a running packaged daemon acknowledges the committed revision
- **THEN** the command reports that the setup is active and no restart is needed

#### Scenario: Live reconciliation is unavailable
- **WHEN** setup commits but the running owner cannot acknowledge rereading it
- **THEN** the durable setup is kept and the command reports that a restart is required
