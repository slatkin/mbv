# Spec Delta

## MODIFIED Requirements

### Requirement: The folder shape comes from the Subsonic levels setting
A Subsonic Music library SHALL read `levels` from `[subsonic.music]`. `["album"]` SHALL make the folder's own children the albums of one implicit group. `["group", "album"]` SHALL make the folder's children the groups and each group's children the albums. An absent value SHALL mean `["album"]`. Any other value SHALL log one warning and mean `["album"]`.

#### Scenario: Album-only shape
- **WHEN** `levels` is absent
- **THEN** the folder's children are albums and the Music tree shows no collection row

#### Scenario: Group shape
- **WHEN** `levels` is `["group", "album"]`
- **THEN** the folder's children are the groups, each group is one collection row of the Music tree, and each group's children are its albums

#### Scenario: Unsupported shape
- **WHEN** `levels` is `["artist", "album"]`
- **THEN** mbv logs one warning and uses `["album"]`
