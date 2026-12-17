# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Flat episode views load from the paged show list and per-show episode fan-out`
  TO: `### Requirement: Podcast tree groups load from the paged show list and lazy per-show episode fetches`

## MODIFIED Requirements

### Requirement: Podcast tree groups load from the paged show list and lazy per-show episode fetches

mbv SHALL fill a Podcasts library from Audiobookshelf's 2.36 podcast reads: the bounded page fetch of the library's items, which returns the library's podcast shows and each show's downloaded episode count (`numEpisodes`), and the per-show expanded-item fetch, which returns that show's downloaded episodes. Episodes SHALL be requested lazily for the open tree group only: when all groups are closed, no per-show episode fetch SHALL start; opening a show group SHALL request only that show; opening Incoming SHALL request every non-empty subscribed show with a bounded number of requests in flight and append episodes as they arrive. Each show SHALL be fetched at most once per session and retained until a refresh or a retry after failure; there SHALL be no episode cap. Episode identity SHALL remain the Audiobookshelf Service kind plus `libraryItemId` and `episodeId`, and every result SHALL be reconciled with the Service setup generation that initiated it. A publish date SHALL be normalised to unix seconds at the wire boundary; a missing or unreadable date SHALL be excluded from Incoming while staying last under its show group.

#### Scenario: All groups closed issues no per-show episode fetch

- **WHEN** a Podcasts library loads with all tree groups closed
- **THEN** mbv SHALL load the paged show catalog with per-show episode counts
- **AND** no per-show expanded-item episode fetch SHALL start

#### Scenario: A state pill fills progressively

- **WHEN** the user opens Incoming
- **THEN** mbv SHALL request every non-empty subscribed show's episodes with bounded concurrency
- **AND** each show's qualifying episodes within the active window SHALL appear under Incoming as they arrive, without a visible reload of already-listed rows

#### Scenario: A show pill costs one request

- **WHEN** the user opens a show group whose episodes have not been fetched
- **THEN** mbv SHALL request that show's episodes only

#### Scenario: Reopening a show after a failed fetch retries

- **WHEN** a show's episode fetch previously failed and the user opens that show group again
- **THEN** mbv SHALL clear the show's failure mark and request its episodes again rather than treating it as permanently empty

#### Scenario: Returning to a fetched view

- **WHEN** the user reopens a show group or Incoming whose required shows were already fetched in this session
- **THEN** the group SHALL render from the retained episodes without re-requesting them

#### Scenario: Selection survives arrivals

- **WHEN** episodes arrive while an episode is selected
- **THEN** the selected episode keeps its Hero and selection identity when its row remains present

#### Scenario: Refresh follows tab activation and the refresh key

- **WHEN** the user triggers Refresh while a show group or Incoming is open
- **THEN** the show catalog and only the open group's required shows SHALL be re-requested in place
- **WHEN** the user triggers Refresh while all groups are closed
- **THEN** only the show catalog SHALL be re-requested and no per-show episode fetch SHALL start

#### Scenario: Stale result after Service replacement

- **WHEN** a show-list page or episode fetch initiated for the previous Audiobookshelf server arrives after Service replacement
- **THEN** mbv SHALL ignore it without changing the current views, selection, or Service state

#### Scenario: Refresh removes the selected episode

- **WHEN** the episode list refreshes and the selected episode identity is no longer present
- **THEN** the Hero clears its stale pick until the user selects another episode
