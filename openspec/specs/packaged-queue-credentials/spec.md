# packaged-queue-credentials Specification

## Purpose

Defines how packaged `mbvd` receives the Service credentials it plays with from
the attached Client, holds them in memory for its queue only, and uses them for
admission, source preparation, and Service reporting.

## Related

- [ADR 0048: Packaged mbvd Takes Service Credentials From Its Queue](../../../docs/adr/0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
- [ADR 0049: Packaged mbvd Keeps Its Own Emby Setup](../../../docs/adr/0049-packaged-mbvd-keeps-its-own-emby-setup.md)
- [Service](../../../CONTEXT.md#service)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Queue credential](../../../CONTEXT.md#queue-credential)
- [Attach](../../../CONTEXT.md#attach)
- [Playback run](../../../CONTEXT.md#playback-run)
- [Subsonic Service](../../../CONTEXT.md#subsonic-service)
- [Client](../../../CONTEXT.md#client)
- [mbvd](../../../CONTEXT.md#mbvd)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [packaged-daemon-service-runtime](../packaged-daemon-service-runtime/spec.md)
- [unified-playback-queue](../unified-playback-queue/spec.md)
- [39 Queue credentials stay in packaged memory](../../../docs/invariants/39-queue-credentials-stay-in-packaged-memory.md)

## Requirements

### Requirement: Packaged mbvd takes Service credentials only from its queue
Packaged `mbvd` SHALL get every Audiobookshelf and Subsonic credential it uses from Queue credentials that a Client sends with a queue edit. It SHALL NOT read an Audiobookshelf or Subsonic setup or secret from its configuration or state storage, and SHALL NOT write a Queue credential to any file. Emby is outside this rule: packaged `mbvd` reads its Emby setup and secret from its own storage.

#### Scenario: Old secret files exist on the host
- **WHEN** packaged `mbvd` starts and its state directory holds Audiobookshelf or Subsonic secret files from an earlier version
- **THEN** it SHALL start with no Audiobookshelf or Subsonic credential and SHALL NOT read those files
- **THEN** it SHALL leave those files unchanged

#### Scenario: Failed run on a host with an old secret file
- **WHEN** a playback run on packaged `mbvd` fails and its state directory holds an Audiobookshelf or Subsonic Service secret file from an earlier version
- **THEN** the owner SHALL NOT read that file or apply its key; the held Queue credential's key SHALL remain in effect

#### Scenario: Queue enrichment uses the held credential
- **WHEN** the queue holds an Audiobookshelf credential and packaged `mbvd` refreshes progress for its slots
- **THEN** the refresh SHALL use the held Queue credential's API key and SHALL NOT read a Service secret file

#### Scenario: Queue holds a Subsonic credential at shutdown
- **WHEN** packaged `mbvd` stops while its queue holds a Subsonic credential
- **THEN** no file SHALL contain that credential after the stop

### Requirement: A queue holds at most one credential for each Service kind
Packaged `mbvd` SHALL hold Queue credentials for its current queue only, with at most one credential for each of Audiobookshelf and Subsonic. A credential SHALL carry its server and account identity with its secret.

#### Scenario: Queue mixes three Services
- **WHEN** a Client replaces the queue with Emby, Subsonic, and Audiobookshelf items and attaches one credential for each of Subsonic and Audiobookshelf
- **THEN** the queue SHALL hold two Queue credentials, one for each of those kinds
- **THEN** the Emby items SHALL be admitted from the stored Emby setup

### Requirement: A queue replacement installs its own credentials
A queue replacement SHALL install the Queue credentials it carries and SHALL drop every credential the previous queue held, also for kinds the replacement carries no credential for.

#### Scenario: Replacement from a different account
- **WHEN** the queue holds a Subsonic credential for one account and a Client replaces the queue with Subsonic items and a credential for a different account
- **THEN** the replacement SHALL succeed and the queue SHALL hold only the new Subsonic credential

#### Scenario: A Client plays an idle queue
- **WHEN** the packaged owner is idle with Subsonic items in its queue and a Client plays one of them, which replaces the queue with the same items
- **THEN** the replacement SHALL carry the Subsonic credential and playback SHALL start

#### Scenario: Replacement with Feed items only
- **WHEN** the queue holds a Subsonic credential and a Client replaces the queue with Feed items only
- **THEN** the queue SHALL hold no Queue credential

### Requirement: An add with the same account refreshes the credential
When a queue edit that adds items carries a credential for a kind the queue already holds, and the server and account match, packaged `mbvd` SHALL replace the held secret with the new one and apply the edit.

#### Scenario: Client sends a refreshed Subsonic token
- **WHEN** the queue holds a Subsonic credential and a Client appends Subsonic items with a credential for the same server and user but a different token and salt
- **THEN** the append SHALL succeed and later Subsonic requests SHALL use the new token and salt

### Requirement: An add with a different account is rejected
When a queue edit that adds items carries a credential for a kind the queue already holds, and the server or account differs, packaged `mbvd` SHALL reject the whole edit with a reason that names the Service kind and the account the queue holds. The queue and its credentials SHALL NOT change.

#### Scenario: Second Client uses another Subsonic server
- **WHEN** the queue holds a Subsonic credential for one server and a Client appends Subsonic items with a credential for a different server
- **THEN** the append SHALL be rejected with a reason that names Subsonic and the server the queue uses
- **THEN** the queue and its credentials SHALL stay unchanged

### Requirement: An add can use a credential the queue already holds
Packaged `mbvd` SHALL accept a queue edit that adds items of a kind the queue already holds a credential for, also when the edit carries no credential for that kind, and SHALL use the held credential for the added items.

#### Scenario: Append without a credential to a queue that has one
- **WHEN** the queue holds a Subsonic credential and a Client appends Subsonic items without a Subsonic credential
- **THEN** the append SHALL succeed and the added items SHALL play with the held credential

### Requirement: A Service item without a credential is rejected with its reason
When a queue edit adds an item whose Service kind has no credential, neither held by the queue nor carried by the edit, packaged `mbvd` SHALL reject the edit with a reason that names that Service kind. It SHALL NOT drop the item silently and SHALL NOT report only a general rejection.

#### Scenario: Older Client sends Subsonic items without credentials
- **WHEN** a Client that did not negotiate the Queue credential capability replaces the queue with Subsonic items
- **THEN** the replacement SHALL be rejected with a reason that names Subsonic
- **THEN** the queue SHALL stay unchanged

### Requirement: A credential is dropped with the last slot of its kind
When the last slot of Audiobookshelf or Subsonic leaves the queue by removal, clear, or consumption, packaged `mbvd` SHALL drop that kind's Queue credential and stop that kind's Service runtime. Emby slots leaving the queue SHALL NOT stop the Emby runtime.

#### Scenario: Last Subsonic slot is removed
- **WHEN** the queue holds Subsonic and Feed slots and a Client removes the last Subsonic slot
- **THEN** packaged `mbvd` SHALL drop the Subsonic credential and its Subsonic runtime

#### Scenario: Last Emby slot is removed
- **WHEN** packaged `mbvd` has a stored Emby setup, the queue holds Emby and Feed slots, and a Client removes the last Emby slot
- **THEN** packaged `mbvd` SHALL stay an Emby device

### Requirement: Service runtimes follow Queue credentials
Packaged `mbvd` SHALL run an Audiobookshelf or Subsonic runtime (lookup, source preparation, and progress and playback reporting) only while its queue holds that kind's credential. Installing or replacing a credential SHALL start a new runtime generation, so work from an earlier credential cannot change the new runtime.

#### Scenario: First Audiobookshelf credential arrives
- **WHEN** packaged `mbvd` holds no Audiobookshelf credential and a queue edit installs one
- **THEN** packaged `mbvd` SHALL hold Audiobookshelf owner context

#### Scenario: Credential replaced during playback
- **WHEN** a replacement installs a Subsonic credential for a different server while a Subsonic item plays
- **THEN** completions from the earlier credential's work SHALL NOT change the new runtime or the new queue

### Requirement: A rejected Service credential is reported clearly
When Audiobookshelf or Subsonic rejects a Queue credential during playback or reporting, packaged `mbvd` SHALL report that the credential for that kind is no longer valid. It SHALL keep the queue and SHALL make that kind's items unplayable until a queue edit brings a valid credential.

#### Scenario: GUI signs out of Subsonic during playback
- **WHEN** Subsonic rejects the credential packaged `mbvd` holds while a Subsonic item is active
- **THEN** packaged `mbvd` SHALL report that the Subsonic credential is no longer valid
- **THEN** the queue SHALL keep its slots

### Requirement: Queue credentials never leave packaged mbvd
A Queue credential SHALL NOT appear in queue state, queue broadcasts, the hello, persisted state, logs, rejection reasons, or error text. A ctrl command that fails to parse SHALL be logged and rejected without the values of its payload.

#### Scenario: A second Client attaches
- **WHEN** a Client attaches to packaged `mbvd` while its queue holds Queue credentials
- **THEN** no message the Client receives SHALL contain a Queue credential

#### Scenario: Malformed credential payload
- **WHEN** a Client sends a queue edit whose credential field fails to parse
- **THEN** the log line and the rejection reason SHALL contain no value from the payload

### Requirement: The Client never sends a password
A Client SHALL send only the secret each Service accepts per request: the Audiobookshelf API key, and for Subsonic one token and salt pair derived from the password. The Client SHALL NOT send a Service password and SHALL NOT send an Emby credential.

#### Scenario: Client plays Subsonic on packaged mbvd
- **WHEN** a Client attaches a Subsonic credential to a queue edit
- **THEN** the credential SHALL hold the username, a token, and its salt, and SHALL NOT hold the password

#### Scenario: Client plays Emby on packaged mbvd
- **WHEN** a Client adds Emby items to packaged `mbvd`
- **THEN** the edit SHALL carry no Emby credential
