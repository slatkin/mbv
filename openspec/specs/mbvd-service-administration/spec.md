# mbvd-service-administration Specification

## Purpose
Defines owner-local administration for installing or replacing singleton Remote Services used by packaged `mbvd`, beginning with Emby setup.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Remote Service](../../../CONTEXT.md#remote-service)
- [Subsonic Service](../../../CONTEXT.md#subsonic-service)
- [Service setup](../../../CONTEXT.md#service-setup)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Service replacement](../../../CONTEXT.md#service-replacement)
- [Service-owned state](../../../CONTEXT.md#service-owned-state)
- [Setup generation](../../../CONTEXT.md#setup-generation)
- [packaged-daemon-service-runtime](../packaged-daemon-service-runtime/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)

## Requirements

### Requirement: mbvd connect installs a Service locally
`mbvd --connect <service>` SHALL run on the packaged-daemon host under the daemon runtime identity and SHALL install or replace that owner's singleton Remote Service. It SHALL NOT act as an `mbv` client login or send Service credentials through ctrl.

#### Scenario: Administrator starts Emby setup
- **WHEN** the administrator runs `mbvd --connect emby`
- **THEN** the command SHALL prompt locally for Emby server URL, username, and password
- **THEN** it SHALL NOT require interactive `mbv` to run under the packaged-daemon identity

#### Scenario: Unsupported Service is requested
- **WHEN** `mbvd --connect` receives a Service name not implemented by that binary
- **THEN** it SHALL exit without changing any persisted or active Service state
- **THEN** it SHALL identify the supported Service names

### Requirement: mbvd connect is an interactive exclusive action
The supported invocation SHALL be exactly `mbvd --connect emby`. It SHALL require an interactive terminal for local prompts and SHALL reject unknown, missing, or additional action selectors rather than combining connection administration with daemon serving, export, or quit behavior. It SHALL not read credentials from environment variables, command-line arguments, or files in this change.

The command SHALL exit `0` for a committed setup that is active live or will load on next startup, `1` for validation, persistence, cleanup, or local-lock failure, `2` for usage, unsupported Service, or non-interactive-terminal failure, and `3` when commit succeeded but live reconciliation requires restart.

#### Scenario: Standard interactive invocation
- **WHEN** an administrator runs exactly `mbvd --connect emby` from an interactive terminal
- **THEN** the command SHALL prompt locally for candidate values before validating them

#### Scenario: Non-interactive invocation
- **WHEN** standard input or output is not an interactive terminal
- **THEN** the command SHALL exit `2` without changing persisted or active Service state

#### Scenario: Conflicting action selectors
- **WHEN** `--connect emby` is combined with daemon, export, or quit action selectors
- **THEN** the command SHALL exit `2` without changing persisted or active Service state

### Requirement: Connect diagnostics do not disclose Service credentials
The command SHALL never print, log, serialize, or retain a candidate password or Emby token. It SHALL not include raw Remote Service response bodies in diagnostics. A normalized server URL MAY identify the target in a success or classified failure diagnostic; entered username and returned user ID SHALL not be emitted.

#### Scenario: Authentication fails with a verbose remote response
- **WHEN** Emby returns an authentication failure containing request or credential material
- **THEN** the command SHALL emit only a classified authentication failure
- **THEN** no password, token, username, user ID, or raw response body SHALL be emitted

### Requirement: Candidate setup validates before commit
The Emby connect command SHALL authenticate the complete candidate against Emby, obtain and validate the resulting token and remote identity, and only then commit setup. The entered username and password SHALL remain transient; only required setup identity and the resulting long-lived Emby token SHALL be persisted.

#### Scenario: Candidate validates
- **WHEN** Emby accepts the server URL, username, and password and returns a usable token and identity
- **THEN** the command SHALL atomically commit the owner-local Emby setup and Service credential
- **THEN** it SHALL NOT persist the entered password

#### Scenario: Candidate is rejected or unreachable
- **WHEN** candidate authentication cannot complete successfully
- **THEN** the command SHALL report the failure
- **THEN** it SHALL preserve the previous persisted and active Emby setup unchanged

#### Scenario: Durable commit fails
- **WHEN** a validated candidate cannot be durably committed
- **THEN** the command SHALL restore or preserve the previous persisted setup and credential
- **THEN** it SHALL NOT ask a running owner to adopt the uncommitted candidate

### Requirement: Repair and replacement use the same command
Re-running `mbvd --connect emby` SHALL be the supported setup, authentication-repair, and server-replacement path. Same-server repair SHALL mean equality of normalized `EmbySetup.server_url`, using `EmbySetup::new` normalization (trim whitespace and one trailing slash); user ID changes alone SHALL NOT select replacement. Same-server repair SHALL preserve Emby-owned state. A validated different-server replacement SHALL invalidate previous-server Emby items and persisted state before the running owner may use the replacement, while preserving non-Emby state.

#### Scenario: Existing server receives a new credential
- **WHEN** a validated candidate identifies the currently installed Emby server
- **THEN** the command SHALL replace the Emby credential without clearing Emby-owned queue or persisted item state

#### Scenario: Different Emby server validates
- **WHEN** a validated candidate identifies a different Emby server
- **THEN** the command SHALL clear state owned by the previous Emby Service without clearing Feed or other Service state
- **THEN** IDs from the previous server SHALL NOT be resolved or reported against the replacement server

#### Scenario: Different-server cleanup fails
- **WHEN** previous-server Emby state cannot be cleared safely
- **THEN** the replacement SHALL fail without committing or activating a mixed old-state/new-server result

### Requirement: Running owner reconciles from persisted state
After durable commit, the administrative command SHALL request that a running packaged daemon reread its own Service storage by sending `CtrlCmd::ApplyServiceSetup { kind: ServiceKind::Emby, revision }` over the packaged daemon's local Unix ctrl socket only. `revision` SHALL be the committed persisted `EmbySetup.revision: u64`; it SHALL not be an identity hash or an in-memory `SetupGeneration`. Credentials and candidate setup values SHALL NOT appear in the request.

The daemon SHALL reread its own setup and secret, compare the persisted revision exactly to the request revision, and return either `CtrlEvent::ServiceSetupApplied { kind, revision }` or `CtrlEvent::ServiceSetupRejected { kind, revision, reason }`. `reason` SHALL be exactly one of `UnsupportedService`, `RevisionMismatch`, `StorageUnavailable`, or `TransitionRejected`. A packaged daemon SHALL accept `ApplyServiceSetup` only over its own local Unix ctrl socket; a same-user Local daemon SHALL accept it only from its own attached local client, and every TCP ctrl transport SHALL reject it.

#### Scenario: Running owner applies the commit
- **WHEN** a running packaged daemon acknowledges the committed Emby setup revision
- **THEN** the command SHALL report that the setup is active without requiring restart
- **THEN** unrelated active playback SHALL continue unless different-server cleanup made the active item unplayable

#### Scenario: No running owner exists
- **WHEN** setup commits while packaged `mbvd` is stopped
- **THEN** the command SHALL report success
- **THEN** the next daemon startup SHALL load the committed setup

#### Scenario: Live reconciliation is unavailable or rejected
- **WHEN** setup commits but the running owner cannot acknowledge rereading it
- **THEN** the command SHALL preserve the durable setup
- **THEN** it SHALL report clearly that restart is required and SHALL NOT claim the setup is active

#### Scenario: Reconciliation revision differs from storage
- **WHEN** the packaged daemon receives `ApplyServiceSetup` with a revision other than the stored Emby setup revision
- **THEN** it SHALL return `ServiceSetupRejected` with `RevisionMismatch`
- **THEN** it SHALL keep the installed runtime unchanged

#### Scenario: Reconciliation cannot read owner storage
- **WHEN** the packaged daemon cannot load the committed setup or secret while processing `ApplyServiceSetup`
- **THEN** it SHALL return `ServiceSetupRejected` with `StorageUnavailable`
- **THEN** the command SHALL exit `3` and report restart required

#### Scenario: Reconciliation is attempted over an ineligible transport or role
- **WHEN** a TCP client, or a client of a different owner, submits `ApplyServiceSetup`
- **THEN** the receiver SHALL reject it without rereading Service storage or changing runtime state

### Requirement: Different-server replacement clears owner state before activation
For a different-server Emby replacement, the connect command under its owner-local administration lock SHALL snapshot and invoke `clear_emby_owned_state` before committing the new setup, token, and revision. The seam SHALL clear only the previous Emby Service's Bound and persisted queue items, library positions, routes, and caches. If clearing or setup/secret/revision persistence fails, it SHALL restore the complete snapshot and SHALL not request live adoption.

On acknowledged live adoption, the packaged daemon SHALL remove all old-server Emby items from its in-memory Bound queue before installing the replacement runtime. If the active item is an old-server Emby item, it SHALL stop the Player run and complete terminal lifecycle reporting within `EMBY_REPLACEMENT_FINALIZE_HARD_BOUND` of five seconds. It SHALL install the replacement runtime only after that finalization succeeds. If finalization fails or times out, it SHALL return `TransitionRejected`, leave the durable commit intact, and require restart. Non-Emby active playback SHALL continue.

#### Scenario: Active old-server Emby item is replaced
- **WHEN** a different-server Emby replacement commits while its old-server Emby item is active
- **THEN** live adoption SHALL stop and finalize that run before purging old-server Emby items
- **THEN** it SHALL install the replacement runtime only after finalization and purge succeed

#### Scenario: Active Feed item survives an Emby replacement
- **WHEN** a different-server Emby replacement commits while a Feed item is active
- **THEN** live adoption SHALL preserve the active Feed run
- **THEN** it SHALL purge only old-server Emby queue items before installing the replacement runtime

### Requirement: mbvd connect installs Audiobookshelf locally
`mbvd --connect abs` SHALL run on the packaged-daemon host under the daemon runtime identity and SHALL install or replace that owner's singleton Audiobookshelf Service. It SHALL prompt locally for the Audiobookshelf server URL and API key, validate them with `GET /api/me` using the API key as `Authorization: Bearer <api-key>`, and commit only after validation succeeds. It SHALL NOT offer a username/password flow and SHALL NOT send Service credentials through ctrl.

#### Scenario: Administrator starts Audiobookshelf setup
- **WHEN** the administrator runs `mbvd --connect abs` from an interactive terminal
- **THEN** the command SHALL prompt locally for server URL and API key
- **THEN** it SHALL NOT require interactive `mbv` to run under the packaged-daemon identity

#### Scenario: Non-interactive or conflicting invocation
- **WHEN** `mbvd --connect abs` runs without an interactive terminal, or is combined with daemon, export, or quit action selectors
- **THEN** the command SHALL exit `2` without changing persisted or active Audiobookshelf state

### Requirement: Audiobookshelf connect validates before commit
The `mbvd --connect abs` command SHALL validate the complete candidate through `GET /api/me` and commit setup and secret only after validation confirms the associated active user. A rejected or unreachable candidate SHALL preserve the previous working setup, credential, runtime identity, and Service-owned state. A validated candidate that cannot be durably committed SHALL restore or preserve the previous state.

#### Scenario: Candidate validates
- **WHEN** `GET /api/me` accepts the server URL and API key for an active user
- **THEN** the command SHALL commit the owner-local Audiobookshelf setup and Service credential
- **THEN** it SHALL NOT persist the API key anywhere other than the Audiobookshelf Service secret file

#### Scenario: Candidate is rejected or unreachable
- **WHEN** validation of a candidate fails
- **THEN** the command SHALL report a classified failure without persisting the candidate
- **THEN** an existing working setup SHALL remain unchanged

#### Scenario: Durable commit fails
- **WHEN** a validated candidate cannot be durably committed
- **THEN** the command SHALL restore or preserve the previous persisted setup and credential
- **THEN** it SHALL NOT ask a running owner to adopt the uncommitted candidate

### Requirement: Audiobookshelf connect repair and replacement use the same command
Re-running `mbvd --connect abs` SHALL be the supported Audiobookshelf setup, authentication-repair, and server-replacement path. Same-server repair SHALL preserve Audiobookshelf-owned state. A validated different-server replacement SHALL clear state owned by the previous setup before committing, while preserving non-Audiobookshelf state.

#### Scenario: Existing server receives a new credential
- **WHEN** a validated candidate identifies the installed Audiobookshelf server
- **THEN** the command SHALL replace the credential without clearing Audiobookshelf-owned state

#### Scenario: Different Audiobookshelf server validates
- **WHEN** a validated candidate identifies a different server
- **THEN** the command SHALL clear state owned by the previous Audiobookshelf Service before committing the replacement
- **THEN** non-Audiobookshelf state SHALL remain

### Requirement: mbvd disconnect abs removes Audiobookshelf without confirmation
`mbvd --disconnect abs` SHALL remove the packaged owner's Audiobookshelf setup, API key, and Audiobookshelf-owned state without a confirmation prompt. It SHALL report explicitly that the durable credential was removed. An unsupported or non-interactive invocation SHALL exit `2` without changing state.

#### Scenario: Administrator disconnects Audiobookshelf
- **WHEN** the administrator runs `mbvd --disconnect abs`
- **THEN** the command SHALL delete the setup, API key, and Audiobookshelf-owned state with no confirmation prompt
- **THEN** it SHALL report that the durable credential was removed

#### Scenario: No Audiobookshelf setup exists
- **WHEN** `mbvd --disconnect abs` runs while no Audiobookshelf setup is installed
- **THEN** the command SHALL report the absent state without erroring on missing files

### Requirement: Audiobookshelf administration reconciles a running owner
After durable Audiobookshelf commit or removal, the administrative command SHALL request that a running packaged daemon reread its own Audiobookshelf storage by sending `CtrlCmd::ApplyServiceSetup { kind: ServiceKind::Audiobookshelf, revision }` over the packaged daemon's local Unix ctrl socket only. A successful commit SHALL be preserved if live reconciliation fails, reporting restart required. If disconnect reconciliation fails, the command SHALL state that the running process may retain the deleted key in memory.

#### Scenario: Running owner applies the commit
- **WHEN** a running packaged daemon acknowledges the committed Audiobookshelf setup revision
- **THEN** the command SHALL report that the setup is active without requiring restart

#### Scenario: Live reconciliation is unavailable or rejected
- **WHEN** setup commits but the running owner cannot acknowledge rereading it
- **THEN** the command SHALL preserve the durable setup
- **THEN** it SHALL report clearly that restart is required and SHALL NOT claim the setup is active

#### Scenario: Disconnect cannot reconcile a running owner
- **WHEN** `mbvd --disconnect abs` durably removes the credential but the running owner cannot acknowledge rereading its storage
- **THEN** the command SHALL report that restart is required
- **THEN** it SHALL state that the running process may retain the deleted key in memory

#### Scenario: No running owner exists
- **WHEN** Audiobookshelf administration commits while packaged `mbvd` is stopped
- **THEN** the command SHALL report success
- **THEN** the next daemon startup SHALL load the committed state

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
