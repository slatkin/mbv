# Tasks

## 1. One post-Ready step (design D1)

- [x] 1.1 Subsonic: split the startup worker into the `ping` and a shared folder-list step; make `commit_subsonic_setup`, `replace_subsonic_confirmed`, and the startup completion all reach Ready through one post-Ready method (this replaces `list_subsonic_music_folders`). Verify: the existing `a_committed_setup_starts_the_music_folder_listing` test still passes, and one test shows a replacement runs the same step.
- [x] 1.2 Audiobookshelf: move the socket start and the library load that `replace_audiobookshelf_confirmed`, the first-setup commit, and the startup completion each do into one post-Ready method, and call it from all three. Verify: one core test shows a first-setup commit starts the socket under the committed generation.
- [x] 1.3 Emby: list what the startup completion and the commit and replacement paths (`dispatch/session/emby_service.rs`) do after Ready, put the union in one post-Ready method, and call it from each path so that nothing runs twice. Verify: one core test shows a commit runs the step once; `make test PKG=mbv-client-core` passes.
- [x] 1.4 Add an invariant under `docs/invariants/` that says every path to Ready runs the Service's one post-Ready step (the `765cf710f` bug as its case), and link it from the `service-management` spec's `## Related` at archive. Verify: `make docs-links` passes.

## 2. The core form: values, progress, toasts, and the saved count (design D3, D4, D5)

- [x] 2.1 Add one value-normalizing function for setup values (trim URL and username, drop the URL's trailing `/`, never trim the secret; a whitespace-only secret counts as empty in `forms::check_required`) and call it from each Service's Save and Test. Verify: a test shows Test and Save of a password that ends in a space send the same value.
- [x] 2.2 Replace the core setup form's `error` and `success` strings with `running: Option<String>`, set it at Save and Test start, and clear it when the attempt ends. Send each Save and Test success and failure to the existing toast system, and paint no result in the form. Carry `running` in `GuiSettingsSetup`. Verify: a core test shows a running Save reports its progress text, and one shows a failed Test raises a toast and leaves no result in the form.
- [x] 2.3 Add the `saved` count of design D4 to `GuiSettingsSetup` and `GuiSettingsSnapcast`, and raise it at each successful Save (first setup, repair, replacement) and each confirmed removal. Verify: a core test shows a confirmed Emby replacement raises it, and a Play here toggle does not.

## 3. The bridge commands (design D2)

- [x] 3.1 Replace `EmbySetup`, `AudiobookshelfSetup`, `SubsonicSetup`, their three `*Test` commands, and the Snapcast setup and test commands with `SetupSave { service, fields }` and `SetupTest { service, fields }`, add Snapcast to `GuiSetupService`, and dispatch by it in `gui_core/gui_settings/`. Verify: the existing `gui_core/tests/gui_settings*.rs` tests pass after you move them to the new commands.

## 4. The window form (design D2, D4, D7, D8)

- [x] 4.1 Replace the three draft types and the Snapcast form's core-held fields with one list of field values for each `SetupCard`. Submit sends every field and keeps the secret. Remove the dirty checks and every setup form's `cancel`. Verify: the existing `window/settings/tests/services.rs` tests pass after you move them to the new form.
- [x] 4.2 Fill a page's fields from the saved values when the page first shows, when the Settings screen opens, and when `saved` changes. Verify: one window test shows a failed Save keeps the typed secret and a raised `saved` clears it.
- [x] 4.3 Make Save and Test available while no attempt runs, and Enter in a setup field run Save. Rename Clear to Remove, show it when a setup is saved, and leave the fields as they are when it is pressed. Remove Cancel and the `CancelSetup` commands. Verify: one test shows Test runs with no saved setup.
- [x] 4.4 Make Esc in a setup field only leave it, and stop `settings_escape` from changing setup fields. Verify: one window test shows Esc keeps the typed values.

## 5. The page paint (design D5, D6, D7)

- [x] 5.1 Remove `SAVED_CREDENTIAL_MASK`, `secret_shown`, and `secret_typed`; a secret field over a saved credential paints an empty value with the saved-credential placeholder. Verify: a painted-structure test shows the empty value and the placeholder.
- [x] 5.2 Add the show/hide control to the FIELD BASE for secret fields (Lucide `eye` / `eye-off`, window state for each field, reset when the fields fill) as a content-cursor entry after its field. Run `make gui-css` if you add classes. Verify: a painted-structure test shows the input `type` changes when the control is activated.
- [x] 5.3 Paint the `running` progress text in the shared setup well in the muted ink, with no alert role, for all four setup forms. Remove the form's error and success lines. Verify: a painted-structure test shows a running Save paints no alert.
- [x] 5.4 Paint Remove at the footer's leading edge, apart from Test and Save, paint no Cancel, and walk the cursor entries in the painted order. Verify: the settings-screen footer test shows the new order and label.

## 6. Subsonic Library layout (design D9)

- [x] 6.1 Make a successful Subsonic Save write `config.subsonic_music.levels` after the setup, and, when the layout changed, clear the Subsonic Music listings and artist levels (not the images) before the post-Ready step. Verify: a core test shows a Save with a new layout writes it and clears the listings.
- [x] 6.2 Add the layout pick as a field of the Subsonic form (shared pick builder), the read-only value on the disabled page, and the GUI Library store's drop of the Subsonic destination rows. Verify: a painted-structure test shows the pick with the saved layout, and a window test shows a pick sends nothing.

## 7. The Snapclient settings in the Snapcast form (design D10)

- [ ] 7.1 Write the Snapclient values with the connection values in `apply_snapcast_setup_completion_inner`, keeping only `play_here` from the committed record. Remove the staging items and setters that design D10 names, and make `snapcast_set_play_here` save at once. Verify: a core test shows one Save of a host and a mixer makes one durable save and one Owner signal, and one shows Play here saves at once.
- [ ] 7.2 Make the Snapclient host, port, soundcard, and latency fields and the player and mixer picks fields of the Snapcast form, and refuse a port or latency that is not a valid number under its field. Verify: a window test shows a mixer pick sends nothing.

## 8. Integration

- [ ] 8.1 Run `make format`, `make checks`, `make test`, and `make docs-links`, and fix every failure. Update `docs/architecture/gui-client.md` where it describes the setup forms. Verify: all gates pass.

## Workflow follow-up

- Sync the delta specs and archive the change only when the user approves the merge.
