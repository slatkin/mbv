# Tasks

## 1. One post-Ready step (design D1)

- [ ] 1.1 Subsonic: split the startup worker into the `ping` and a shared folder-list step; make `commit_subsonic_setup`, `replace_subsonic_confirmed`, and the startup completion all reach Ready through one post-Ready method (this replaces `list_subsonic_music_folders`). Verify: the existing `a_committed_setup_starts_the_music_folder_listing` test still passes, and one test shows a replacement runs the same step.
- [ ] 1.2 Audiobookshelf: move the socket start and the library load that `replace_audiobookshelf_confirmed`, the first-setup commit, and the startup completion each do into one post-Ready method, and call it from all three. Verify: one core test shows a first-setup commit starts the socket under the committed generation.
- [ ] 1.3 Emby: list what the startup completion and the commit and replacement paths (`dispatch/session/emby_service.rs`) do after Ready, put the union in one post-Ready method, and call it from each path so that nothing runs twice. Verify: one core test shows a commit runs the step once; `make test PKG=mbv-client-core` passes.
- [ ] 1.4 Add an invariant under `docs/invariants/` that says every path to Ready runs the Service's one post-Ready step (the `765cf710f` bug as its case), and link it from the `service-management` spec's `## Related` at archive. Verify: `make docs-links` passes.

## 2. The core form: values, progress, and toasts (design D3, D5)

- [ ] 2.1 Add one value-normalizing function for setup values (trim URL and username, drop the URL's trailing `/`, never trim the secret; a whitespace-only secret counts as empty in `forms::check_required`) and call it from each Service's Save and Test. Verify: a test shows Test and Save of a password that ends in a space send the same value.
- [ ] 2.2 Replace the core setup form's `error` and `success` strings with `running: Option<String>`, set it at Save and Test start, and clear it when the attempt ends. Send each Save and Test success and failure to the existing toast system, and paint no result in the form. Carry `running` in `GuiSettingsSetup`. Verify: a core test shows a running Save reports its progress text, and one shows a failed Test raises a toast and leaves no result in the form.
- [ ] 2.3 Carry the committed setup `revision` (0 when none) in `GuiSettingsSetup` for Emby, Audiobookshelf, and Subsonic, and make the Emby commit raise `EmbySetup.revision` through `next_revision` as the other two commits do, because `EmbySetup::new` writes 1 every time. Verify: a projection test shows the revision in the frame, and a core test shows an Emby repair raises it.

## 3. The bridge commands (design D2)

- [ ] 3.1 Replace `EmbySetup`, `AudiobookshelfSetup`, `SubsonicSetup`, their three `*Test` commands, and the Snapcast setup and test commands with `SetupSave { service, fields }` and `SetupTest { service, fields }`, and dispatch them by `GuiSetupService` in `gui_core/gui_settings/`. Save sends the changed parts (design D2): connection fields through validation, settings fields after the commit or at once when only they changed. Verify: the existing `gui_core/tests/gui_settings*.rs` tests pass after you move them to the new commands.

## 4. The window form (design D2, D4, D7, D8)

- [ ] 4.1 Replace the three draft types and the Snapcast form's draft with one `SetupDraft { fields, seeded_from }` per `SetupCard`, and one `edit`, `dirty`, `submit`, and `test` over the field rules. Remove every setup form's `cancel`. Submit no longer clears the secret. Verify: the existing `window/settings/tests/services.rs` tests pass after you move them to the new form.
- [ ] 4.2 Reseed the draft when the shown frame's `(configured, revision)` differs from `seeded_from`. Verify: one window test shows a failed Save keeps the typed secret and a raised revision clears it.
- [ ] 4.3 Change the footer facts: Save is enabled when the draft is dirty and no attempt runs, with no Test needed; Test is enabled when the required check would pass and no attempt runs; Clear becomes Remove, enabled when a setup is saved, and it does not touch the draft; Cancel goes. Verify: one `SetupFacts` test case for Test with no saved setup.
- [ ] 4.4 Make Esc in a setup field only blur it, stop `settings_escape` from reverting a dirty setup draft, and reseed every setup draft when the Settings screen opens. Verify: one window test shows Esc keeps the typed values.

## 5. The page paint (design D5, D6, D7)

- [ ] 5.1 Remove `SAVED_CREDENTIAL_MASK`, `secret_shown`, and `secret_typed`; a secret field over a saved credential paints an empty value with the saved-credential placeholder. Verify: a painted-structure test shows the empty value and the placeholder.
- [ ] 5.2 Add the show/hide control to the FIELD BASE for secret fields (Lucide `eye` / `eye-off`, window state for each field, reset on reseed) as a content-cursor entry after its field. Run `make gui-css` if you add classes. Verify: a painted-structure test shows the input `type` changes when the control is activated.
- [ ] 5.3 Paint the `running` progress text in the shared setup well in the muted ink, with no alert role, for all four setup forms. Remove the form's error and success lines. Verify: a painted-structure test shows a running Save paints no alert.
- [ ] 5.4 Paint Remove at the footer's leading edge, apart from Test and Save, paint no Cancel, and walk the cursor entries in the painted order. Verify: the settings-screen footer test shows the new order and label.

## 6. Subsonic Library layout (design D9)

- [ ] 6.1 Add the core intent that the Subsonic Save calls for a changed layout: set `config.subsonic_music.levels`, save it through a section-scoped `[subsonic.music]` save that runs with no saved setup (a new `ConfigSection` variant; never `save_config_settings`, which writes no music table without a setup), clear the Subsonic Music listings and artist levels (not the images), and run the Subsonic post-Ready step only when a setup is saved. Verify: a core test shows the config holds the new levels and the listings were cleared, and one shows a Save with no saved setup writes `levels` and leaves the Service state unchanged.
- [ ] 6.2 Add the layout pick as a settings field of the Subsonic draft (shared pick builder), the read-only value on the disabled page, and the GUI Library store's drop of the Subsonic destination rows. A pick changes only the draft. Verify: a painted-structure test shows the pick with the saved layout, and a window test shows a pick makes the draft dirty and sends nothing.

## 7. The Snapclient settings in the Snapcast form (design D10)

- [ ] 7.1 Remove `PendingSnapcastPreference`, `pending_snapcast_preference`, `PREFERENCE_SETTLE`, `pending_snapcast_preference_at`, `apply_pending_snapcast_preference`, and the `snapcast_set_snapclient_*` setters. Add one core method that the Snapcast Save calls with the changed Snapclient values, which calls `save_snapcast_preferences` once and signals the Owner once. Make `snapcast_set_play_here` call `save_snapcast_preferences` itself. Verify: a core test shows one Save of a host and a mixer makes one durable save and one Owner signal, and one shows Play here saves at once.
- [ ] 7.2 Make the Snapclient host, port, soundcard, and latency fields and the player and mixer picks settings fields of the Snapcast draft, so a keystroke or a pick changes only the draft, and make Enter in a Snapcast field save the form. Verify: a window test shows a mixer pick makes the draft dirty and sends nothing.

## 8. Integration

- [ ] 8.1 Run `make format`, `make checks`, `make test`, and `make docs-links`, and fix every failure. Update `docs/architecture/gui-client.md` where it describes the setup forms. Verify: all gates pass.

## Workflow follow-up

- Sync the delta specs and archive the change only when the user approves the merge.
