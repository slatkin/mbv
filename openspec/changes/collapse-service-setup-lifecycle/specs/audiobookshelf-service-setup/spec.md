# Spec Delta

## MODIFIED Requirements

### Requirement: Audiobookshelf connection can be tested from Services settings
The Audiobookshelf page's Test SHALL call `/api/me` with the typed server URL and API key and SHALL show the result as a toast. An empty API key SHALL test the saved key while the server URL is unchanged. A Test SHALL change no saved setup, API key, runtime identity, or Service state, whatever its result.

#### Scenario: Audiobookshelf connection test succeeds
- **WHEN** the user tests the typed values and `/api/me` accepts them
- **THEN** mbv SHALL report that the setup is valid
- **THEN** it SHALL leave the working setup and API key unchanged

#### Scenario: Audiobookshelf connection test cannot reach the server
- **WHEN** the test request fails because the typed server is unavailable
- **THEN** mbv SHALL report a connectivity failure and preserve the setup and API key

#### Scenario: Audiobookshelf connection test rejects the key
- **WHEN** the test request explicitly rejects the API key
- **THEN** mbv SHALL report an authentication failure
- **THEN** it SHALL leave the saved setup, the saved API key, and the Service state unchanged
