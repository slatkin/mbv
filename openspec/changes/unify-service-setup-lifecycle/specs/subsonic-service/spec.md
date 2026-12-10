# Spec Delta

## MODIFIED Requirements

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
