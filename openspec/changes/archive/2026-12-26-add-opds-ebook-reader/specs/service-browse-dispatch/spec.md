# Spec Delta: service-browse-dispatch

## ADDED Requirements

### Requirement: The OPDS Books catalog is a browse destination
The OPDS Service SHALL expose one Books browse destination of its own kind, resolved explicitly before any destination-specific behavior runs. Its tab position SHALL follow every Subsonic destination and precede Feeds, and SHALL be unique. Refresh on it SHALL reload the active OPDS feed in place. It SHALL hold concrete OPDS catalog state separate from every playback Service, SHALL NOT construct queue items or submit playback commands, and SHALL NOT open an Emby context menu.

#### Scenario: OPDS Books destination is positioned between Subsonic and Feeds
- **GIVEN** Subsonic, OPDS, and Feeds are all enabled and ready
- **WHEN** mbv builds its presented Library destinations
- **THEN** the Books destination appears after every Subsonic library and before Feeds

#### Scenario: Stale Books destination normalizes cleanly when OPDS is removed or disabled
- **GIVEN** the last active destination saved at launch was OPDS Books
- **WHEN** OPDS is disabled or removed before the next launch
- **THEN** the active destination normalizes to Home without error
