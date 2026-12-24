# subsonic-service Specification

## Purpose

Defines the Subsonic Service: how it is set up and validated, how it authenticates, how its state and lifecycle follow the other Remote Services, and the small set of folder-view requests mbv sends to a Subsonic server.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [Subsonic Service](../../../CONTEXT.md#subsonic-service)
- [Remote Service](../../../CONTEXT.md#remote-service)
- [Service state](../../../CONTEXT.md#service-state)
- [Service setup](../../../CONTEXT.md#service-setup)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Service replacement](../../../CONTEXT.md#service-replacement)
- [Service removal](../../../CONTEXT.md#service-removal)
- [Service-owned state](../../../CONTEXT.md#service-owned-state)
- [Setup generation](../../../CONTEXT.md#setup-generation)
- [service-enablement](../service-enablement/spec.md)
- [service-management](../service-management/spec.md)
- [service-independent-startup](../service-independent-startup/spec.md)
- [subsonic-music-library](../subsonic-music-library/spec.md)
- [43 Every path to Ready runs the one post-Ready step](../../../docs/invariants/43-every-path-to-ready-runs-the-one-post-ready-step.md)

## Requirements

### Requirement: Subsonic is a singleton Remote Service
mbv SHALL treat Subsonic as one singleton Remote Service beside Emby and Audiobookshelf, with its own Service state, setup generation, and Service-owned state. Its state SHALL be one of Not configured, Disabled, Connecting, Ready, Needs authentication, or Unavailable. Its failure SHALL NOT delay or change another Service.

#### Scenario: Subsonic is unreachable at start
- **WHEN** Subsonic is configured and its server does not answer at start
- **THEN** the window opens, every other Service starts on its own, and Subsonic shows Unavailable with its stored credential kept

#### Scenario: No Subsonic setup exists
- **WHEN** no Subsonic setup is stored
- **THEN** Subsonic is Not configured and mbv sends no request to any Subsonic server

### Requirement: Subsonic has an enabled flag
Subsonic SHALL have an enabled flag persisted as `subsonic` in the `[services]` table. An absent table or key SHALL mean enabled. A disabled Subsonic SHALL NOT be started, SHALL send no request to a Subsonic server, SHALL show Disabled, and SHALL keep its setup and credential. The Enable toggle SHALL take effect at once: disabling stops the Subsonic runtime, and enabling starts it from the saved setup. An enabled, configured Subsonic SHALL count as a configured Remote Service for the rule that opens the Settings screen at start.

#### Scenario: Disabled Subsonic at start
- **GIVEN** Subsonic has a saved setup and its enabled flag is false
- **WHEN** the Client starts
- **THEN** no Subsonic request is sent and Subsonic shows Disabled

#### Scenario: Subsonic is the only Service
- **GIVEN** the only configured Service is an enabled Subsonic and Feeds has no subscriptions
- **WHEN** the GUI Client starts
- **THEN** the Settings screen does not open at Sources

### Requirement: Setup validates before commit
mbv SHALL accept a server URL, a username, and a password, and SHALL commit the setup only after a `ping` request authenticated with those values returns status `ok` and a Subsonic API version of 1.13.0 or later. A rejected, unreachable, or too-old candidate SHALL leave the previous setup, credential, and Service-owned state unchanged.

#### Scenario: A valid candidate commits
- **WHEN** the user submits a URL, username, and password that the server accepts
- **THEN** the setup and the credential are stored and Subsonic becomes Ready

#### Scenario: The server rejects the credential
- **WHEN** the server answers the validation request with a wrong-credentials error
- **THEN** the setup is not committed and the form shows that the credential was rejected

#### Scenario: The server speaks an older API
- **WHEN** the server reports an API version older than 1.13.0
- **THEN** the setup is not committed and the form shows that the server version is unsupported

### Requirement: The password is the Service credential and never travels
mbv SHALL store the Subsonic password only in the Subsonic Service secret file with mode `0600`. Every request SHALL carry the username, a token, and a salt, where the token is the MD5 hash of the password followed by the salt, and the salt is new for each request. The password SHALL NOT appear in `config.toml`, a request URL, a log line, a ctrl message, a queue item, or a frame sent to the window.

#### Scenario: A request is built
- **WHEN** mbv sends any Subsonic request
- **THEN** the request carries a token and a salt and does not carry the password

#### Scenario: A setup fails
- **WHEN** a Subsonic setup fails
- **THEN** the frame carries the error and the server URL, and no password

### Requirement: Subsonic follows the singleton Service lifecycle
mbv SHALL repair, replace, and remove Subsonic through the Remote Service lifecycle. A committed setup SHALL carry a persisted revision, initially 1 and raised once for each successful setup, repair, or replacement, and SHALL list the Music folders through the step a launch runs. Replacement and removal SHALL clear state owned by the previous setup and keep other Services' state. Removal SHALL drop only the server URL, username, and revision, and SHALL keep the user's `[subsonic.music]` settings.

#### Scenario: Repair keeps owned state
- **WHEN** the user submits a new password for the configured server
- **THEN** the credential is replaced and Subsonic-owned state, such as queued Subsonic items, is kept

#### Scenario: Removal keeps the Music settings
- **WHEN** the user removes Subsonic and then commits a setup
- **THEN** the Music libraries use the `[subsonic.music]` levels and aggregation the configuration already held

#### Scenario: Replacement clears owned state
- **WHEN** the user commits a different server
- **THEN** every Subsonic queue item and Music cache of the previous setup is removed and other Services are unchanged

#### Scenario: A commit lists the Music folders
- **WHEN** a Subsonic setup commits
- **THEN** mbv lists the server's Music folders and the Music libraries appear with no restart

#### Scenario: A late completion is ignored
- **WHEN** a setup or startup request completes after a newer setup attempt began
- **THEN** its result is dropped and the Service state is unchanged

### Requirement: mbv reads the folder view and one album's tags
mbv SHALL use only these Subsonic requests: `ping`, `getMusicFolders`, `getIndexes`, `getMusicDirectory`, `getAlbum`, `search2`, `getCoverArt`, `stream`, and `scrobble`. It SHALL read `getAlbum` only for the tags of a folder a listing it already read named, never to browse or search. It SHALL NOT call a tag-based (ID3) browse or search request (such as `search3`), and SHALL NOT require an OpenSubsonic extension: a field an extension adds SHALL be optional, with the plain Subsonic tag naming the same fact as its fallback. It SHALL NOT change the server's library, and the only user data it writes is the `scrobble` report.

#### Scenario: A Music library opens
- **WHEN** a Subsonic Music library lists its groups and albums
- **THEN** it lists them with `getMusicFolders`, `getIndexes`, and `getMusicDirectory`, and reads `getAlbum` only for an album's own tags

#### Scenario: Global Search queries Subsonic
- **WHEN** Global Search queries a Ready Subsonic Service
- **THEN** it uses folder-mode `search2` scoped to listed music folders and does not call `search3`

#### Scenario: A server advertises extensions
- **WHEN** the server advertises OpenSubsonic extensions
- **THEN** mbv requests none of them, and the extension field it reads falls back to the plain Subsonic tag when the server sends it empty

### Requirement: Every request is bounded and failures are classified
Every Subsonic request SHALL be bounded in time and in response size, and a request that exceeds either bound SHALL count as a failure. A failure SHALL be one of unreachable, credential rejected, server error with its Subsonic error code, or malformed response. A credential rejection SHALL set Needs authentication, and any other failure SHALL set or keep Unavailable.

#### Scenario: A request exceeds its time bound
- **WHEN** the server does not finish a request within its bound
- **THEN** the request fails as unreachable and the Service does not hang

#### Scenario: The server answers with a Subsonic error
- **WHEN** a response carries `status` `failed` and an error code
- **THEN** the failure keeps that code and the server's message for the log and the user-facing error
