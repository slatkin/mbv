# Spec Delta

## MODIFIED Requirements

### Requirement: mbv uses the folder view only
mbv SHALL use only these Subsonic requests: `ping`, `getMusicFolders`, `getIndexes`, `getMusicDirectory`, `search2`, `getCoverArt`, `stream`, and `scrobble`. It SHALL NOT call a tag-based (ID3) browse or search request (such as `search3`), and SHALL NOT use an OpenSubsonic extension. It SHALL NOT change the server's library, and the only user data it writes is the `scrobble` report.

#### Scenario: A Music library opens
- **WHEN** a Subsonic Music library lists its groups and albums
- **THEN** it uses `getMusicFolders`, `getIndexes`, and `getMusicDirectory` only

#### Scenario: Global Search queries Subsonic
- **WHEN** Global Search queries a Ready Subsonic Service
- **THEN** it uses folder-mode `search2` scoped to listed music folders and does not call `search3`

#### Scenario: A server advertises extensions
- **WHEN** the server advertises OpenSubsonic extensions
- **THEN** mbv does not request or use them
