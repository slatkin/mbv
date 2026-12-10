# Tasks

## 1. One post-Ready step (design D1)

- [ ] 1.1 Subsonic: split the startup worker into the `ping` and a shared folder-list step; make `commit_subsonic_setup`, `replace_subsonic_confirmed`, and the startup completion all reach Ready through one post-Ready method (this replaces `list_subsonic_music_folders`). Verify: the existing `a_committed_setup_starts_the_music_folder_listing` test still passes, and one test shows a replacement runs the same step.
- [ ] 1.2 Audiobookshelf: move the socket start and the library load that `replace_audiobookshelf_confirmed`, the first-setup commit, and the startup completion each do into one post-Ready method, and call it from all three. Verify: one core test shows a first-setup commit starts the socket under the committed generation.
- [ ] 1.3 Emby: list what the startup completion and the commit and replacement paths (`dispatch/session/emby_service.rs`) do after Ready, put the union in one post-Ready method, and call it from each path so that nothing runs twice. Verify: one core test shows a commit runs the step once; `make test PKG=mbv-client-core` passes.
- [ ] 1.4 Add an invariant under `docs/invariants/` that says every path to Ready runs the Service's one post-Ready step (the `765cf710f` bug as its case), and link it from the `service-management` spec's `## Related` at archive. Verify: `make docs-links` passes.

## 2. The core form: values and status (design D3, D5)

- [ ] 2.1 Add one value-normalizing function for setup values (trim URL and username, drop the URL's trailing `/`, never trim the secret; a whitespace-only secret counts as empty in `forms::check_required`) and call it from each Service's Save and Test. Verify: a test shows Test and Save of a password that ends in a space send the same value.
- [ ] 2.2 Replace the core setup form's `error` and `success` strings with `SetupStatus { Idle, Running, Succeeded, Failed }`, set `Running` at Save and Test start, and keep the form with `Succeeded` at commit instead of setting it to `None`. Carry the status in `GuiSettingsSetup`. Verify: a core test shows a running Save reports `Running` and a commit reports `Succeeded`.
- [ ] 2.3 Carry the committed setup `revision` (0 when none) in `GuiSettingsSetup` for Emby, Audiobookshelf, and Subsonic. Verify: a projection test shows the revision in the frame.

## 3. The bridge commands (design D2)

- [ ] 3.1 Replace `EmbySetup`, `AudiobookshelfSetup`, `SubsonicSetup`, and their three `*Test` commands with `SetupSave { service, fields }` and `SetupTest { service, fields }`, and dispatch them by `GuiSetupService` in `gui_core/gui_settings/`. Verify: the existing `gui_core/tests/gui_settings*.rs` tests pass after you move them to the new commands.

## 4. The window form (design D2, D4, D7, D8)

- [ ] 4.1 Replace the three draft types with one `SetupDraft { fields, seeded_from }` per `SetupCard`, and one `edit`, `dirty`, `submit`, `cancel`, and `test` over the field rules. Submit no longer clears the secret. Verify: the existing `window/settings/tests/services.rs` tests pass after you move them to the new form.
- [ ] 4.2 Reseed the draft when the shown frame's `(configured, revision)` differs from `seeded_from`. Verify: one window test shows a failed Save keeps the typed secret and a raised revision clears it.
- [ ] 4.3 Change the footer facts: Test is enabled when the required check would pass and no attempt runs; Clear becomes Remove, enabled when a setup is saved, and it does not touch the draft. Verify: one `SetupFacts` test case for Test with no saved setup.
- [ ] 4.4 Make Esc in a setup field only blur it, and stop `settings_escape` from reverting a dirty setup draft. Verify: one window test shows Esc keeps the typed values.

## 5. The page paint (design D5, D6, D7)

- [ ] 5.1 Remove `SAVED_CREDENTIAL_MASK`, `secret_shown`, and `secret_typed`; a secret field over a saved credential paints an empty value with the saved-credential placeholder. Verify: a painted-structure test shows the empty value and the placeholder.
- [ ] 5.2 Add the show/hide control to the FIELD BASE for secret fields (Lucide `eye` / `eye-off`, window state for each field, reset on reseed) as a content-cursor entry after its field. Run `make gui-css` if you add classes. Verify: a painted-structure test shows the input `type` changes when the control is activated.
- [ ] 5.3 Paint `SetupStatus` in the shared setup well: `Running` muted, `Failed` destructive with the alert role, `Succeeded` accent. Use it for the Snapcast setup form too. Verify: a painted-structure test shows a running Save paints no alert.
- [ ] 5.4 Paint Remove at the footer's leading edge, apart from Save, Cancel, and Test, and walk the cursor entries in the painted order. Verify: the settings-screen footer test shows the new order and label.

## 6. Subsonic Library layout (design D9)

- [ ] 6.1 Add the core intent that sets `config.subsonic_music.levels`, saves it, clears the Subsonic Music listings and artist levels (not the images), and runs the Subsonic post-Ready step. Verify: a core test shows the config holds the new levels and the listings were cleared.
- [ ] 6.2 Add the `SubsonicLibraryLayout { album_only }` command, the pick row on the Subsonic page (shared pick builder), the read-only value on the disabled page, and the GUI Library store's drop of the Subsonic destination rows. Verify: a painted-structure test shows the pick with the saved layout, and a mapping test shows the command reaches the core intent.

## 7. Snapclient Save and Cancel (design D10)

- [ ] 7.1 Remove `PREFERENCE_SETTLE` and `pending_snapcast_preference_at`, and add `SnapcastSettingsCommand::SavePreferences` and `CancelPreferences`, which save or drop the staged values and signal the Owner once on a save. Verify: a core test shows staging saves nothing and `SavePreferences` saves once.
- [ ] 7.2 Paint Save and Cancel in the Snapclient preference well, make Enter in a typed field save, and keep the picks and Play here saving at once. Verify: a painted-structure test shows the two actions and their enabled facts.

## 8. Integration

- [ ] 8.1 Run `make format`, `make checks`, `make test`, and `make docs-links`, and fix every failure. Update `docs/architecture/gui-client.md` where it describes the setup forms. Verify: all gates pass.

## Workflow follow-up

- Sync the delta specs and archive the change only when the user approves the merge.
