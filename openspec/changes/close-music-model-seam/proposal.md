# Proposal

## Why

ADR 0047 says that the shared Music flow reads Service-neutral rows, and that a new Music Service adds a mapping and its dispatch arms. The seam is not closed yet. A play target still carries `EmbyItem` values, 12 GUI branches test for one Service and silently give a third Service the other Service's path, and the album-only shape is stored under bare library ids. `add-filesystem-service` adds the third Music Service, so the seam must close before it.

The code read for this change also found two defects in the same code:

- **Two Services with an equal library id share one shape.** The album-only set holds bare ids. An album-only Subsonic folder `1` also changes the shape of an Emby library `1`, and a Subsonic setup replacement removes the shape of that Emby library.
- **An aggregate acts only on its first member.** In an aggregate of two Subsonic folders, an album of the second folder plays and enqueues as an item of the first folder, on the route of the first folder. A press on that album does not show it in the Hero, and its menu is empty. The menu of an album of a second Emby member is also empty.

## What Changes

- **A closed `MusicService` type.** `mbv-music-model` gets `MusicService { Emby, Subsonic }`. `MusicKey`, `MusicLibraryRef`, `MusicDestination`, and the Music find target name it in place of `ServiceKind`. All the "Audiobookshelf has no Music" arms go away. The dispatch stays a concrete, exhaustive `match`. There is no provider trait and no `MusicSource` trait (ADR 0018, ADR 0047).
- **No silent fall-through.** The 12 GUI branches that compare the Music Service with `==` or `!=` become exhaustive matches, so a third Service is a compile error at each one.
- **A Service-neutral `MusicTarget`.** The `Tracks` variant and its `Vec<EmbyItem>` go away. A target names albums, one track of an album, or one track of an artist page, by id only. Each Service resolves every variant, so no "unsupported target" arm stays. The Emby track sequences and the autoload rule move from the GUI into the Emby arm of the core.
- **The album-only shape is Service-qualified.** The set holds `MusicLibraryRef` values. This fixes the first defect.
- **An aggregate acts on every member's albums.** Show, menu, play, and enqueue find the member that holds the album. This fixes the second defect.
- **One home for the Music rules in the core.** The Music shape rules move from `app/dispatch/music.rs` to `app/music/shape.rs`. The Subsonic folder and artist lookups move from `app/state/shell_reads/browse.rs` to `app/music/subsonic.rs`. The duplicate getter `subsonic_folder_index` is deleted.
- **`GlobalSearchHit::menu_item` stays.** The assessment is in design D7: a Search sidebar hit is not on the Music seam.

No saved file, ctrl message, or configuration key changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `music-library-model`: a music target holds no Service item; the shape of a library is Service-qualified; a new requirement states that an aggregate destination acts on the albums of every member.

## Impact

- **Crates**: `mbv-music-model`, `mbv-client-core`, `mbv-ui-model` (Hero producers), `mbv-gui`, and the tests of `mbv-subsonic` that build a Music library reference.
- **Public API of the core**: `MusicTarget` changes its variants. `set_library_music_album_only` and `clear_library_music_album_only` take a `&MusicLibraryRef`. `subsonic_folder_index` and `play_artist_tracks_in_library` go away.
- **Dependencies**: none added, none upgraded.
- **Docs**: ADR 0047, `CONTEXT.md` (*Music row*, *Music library reference*, new term *Music Service*), and `docs/architecture/gui-client.md`.
- **Other changes in progress**:
  - `add-filesystem-service` adds one `MusicService` variant and fills the arms that the compiler names. Its text names `ServiceKind::Filesystem` for the Music library reference, so this change corrects that text (design D8).
  - `colocate-service-runtimes` owns the move of `SubsonicMusicCache` and of the `App.subsonic_music` field. This change does not move them.
