## MODIFIED Requirements

### Requirement: Daemon owners load Audiobookshelf owner context from their own storage
A Local daemon SHALL load its owner-scoped Audiobookshelf setup, API key, setup generation, and stable device identity from its own storage without transporting credentials through ctrl. Packaged `mbvd` SHALL NOT load Audiobookshelf setup or API key from storage; it builds its Audiobookshelf owner context from an Audiobookshelf Queue credential. Constructing the owner context SHALL NOT authenticate; a daemon SHALL start and remain Service-independent even when the configured server is unavailable or the setup is absent.

#### Scenario: Owner has a configured Audiobookshelf setup
- **WHEN** a Local daemon starts with a persisted Audiobookshelf setup and credential
- **THEN** it SHALL construct an Audiobookshelf owner context holding setup, API key, generation, and stable device identity
- **THEN** it SHALL NOT authenticate at construction

#### Scenario: Packaged mbvd starts with stored Audiobookshelf setup on disk
- **WHEN** packaged `mbvd` starts on a host that holds an Audiobookshelf setup and secret from an earlier version
- **THEN** it SHALL hold no Audiobookshelf owner context until a queue edit brings an Audiobookshelf Queue credential

#### Scenario: Owner has no Audiobookshelf setup
- **WHEN** a daemon owner starts without an Audiobookshelf setup
- **THEN** it SHALL hold no Audiobookshelf owner context
- **THEN** every unrelated Service and core daemon behavior SHALL remain available

#### Scenario: Credentials stay out of ctrl
- **WHEN** a daemon owner loads, reconciles, or receives Audiobookshelf owner context
- **THEN** the API key and any Authorization value SHALL NOT appear in ctrl messages the owner sends, queue state, or logs

#### Scenario: Device identity is stable
- **WHEN** an owner constructs Audiobookshelf owner context
- **THEN** it SHALL load the same stable, non-secret device identifier used by every Audiobookshelf playback session request
