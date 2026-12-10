# Design

## Context

See proposal.md for the reasons. The state the design starts from:

- **Two paths go to Ready.** A launch and the Enable toggle run `start_service_worker` (`dispatch/session/service_enable.rs`). Each worker checks the credential and then loads what the Service shows (Subsonic: `ping` and then `getMusicFolders`). A setup commit has its own path for each Service: `commit_subsonic_setup` and `replace_subsonic_confirmed` (`dispatch/subsonic/`), `replace_audiobookshelf_confirmed` (which starts the socket itself), and the Emby commit and replacement (`dispatch/session/emby_service.rs`). Commit `765cf710f` added `list_subsonic_music_folders` as a Subsonic-only repair.
- **Each Service has its own copy of the form.** In the window: `EmbySetupDraft`, `AudiobookshelfSetupDraft`, and `SubsonicSetupDraft`, each with its own `update_*`, `edit_*`, `*_dirty`, `submit_*`, `cancel_*`, and `clear_*` (`mbv-gui/src/window/settings/state/forms.rs`, `service_setup.rs`). In the bridge: six commands (`EmbySetup`, `EmbySetupTest`, and so on). In the core: one `fill_*`, `submit_*`, `test_*`, and `cancel_*` for each Service. The copies already differ: Test trims the password and Save does not (`dispatch/subsonic/form.rs`).
- **A stand-in value fills the secret field.** `SAVED_CREDENTIAL_MASK` is the input's value, and `secret_typed` strips it from each keystroke (`settings_service_pages.rs`).
- **Status lives in error strings.** The core sets `form.error = "Validating…"`, and the page paints `error` as a destructive alert.
- **The secret leaves the draft at send.** `submit_*_setup_form` clears the password right after it sends the command.
- **A commit drops the core form.** `commit_subsonic_setup` sets `subsonic_setup_form = None`, so the success has no line in the form, only a toast.
- **Only Audiobookshelf and Subsonic raise their setup revision at commit.** `next_audiobookshelf_revision` and `persist_subsonic_setup_and_secret` take `next_revision`'s answer (1 for a first setup, else one more). `EmbySetup::new` writes 1 every time and the Emby commit persists the setup as built, so an Emby repair leaves its revision at 1.
- **Snapclient typed fields save when the typing settles.** `stage_snapcast_preference` sets `pending_snapcast_preference_at = now + PREFERENCE_SETTLE`, and the maintenance tick saves.
- **No GUI control sets `[subsonic.music]` `levels`.**
- **The Snapclient picks also stage.** `snapcast_set_snapclient_{player,mixer}` and `snapcast_set_play_here` stage on the same timer as the typed fields.
- **Setup results show twice.** A commit already raises a success toast (`dispatch/subsonic/service_completion.rs`), and the form also paints its `error` and `success` strings.

## Goals / Non-Goals

**Goals:**

- One post-Ready step per Service that both the launch and each commit run.
- One form model for the Emby, Audiobookshelf, Subsonic, and Snapcast setup forms, from the window draft to the core submit.
- One Save for each form, no immediate save, and no Cancel button. Test is available before Save and never gates it.
- The usual password-field pattern, a neutral progress line, result toasts, Esc, and Remove, as the delta specs say.
- A Subsonic Library layout pick and the Snapclient settings as fields of their forms.

**Non-Goals:**

- Any check of whether a new URL names the same server. A URL change is always a replacement (user decision).
- Keeping any server-derived state over a replacement or removal. User settings are kept; the `[subsonic.music]` removal bug is already fixed on `main` (`612e83a85`).
- The Feeds add form. It keeps its current model.
- The Play here toggle. It is a playback control outside the Settings forms, so it still saves at once.
- A ctrl protocol change. The Owner already rereads a committed setup.

## Decisions

### D1. One post-Ready step for each Service

Each Remote Service gets one `App` method that does all the work after the credential is known to be good (Emby: the library and session loads that the startup completion does now; Audiobookshelf: the socket and the library load; Subsonic: `getMusicFolders` and then the level warm-up). The startup completion calls it after its credential check, and every commit path (first setup, repair, replacement) calls it after `commit_ready`, under the committed generation. The Subsonic startup worker splits into the `ping` and this shared folder load. `list_subsonic_music_folders` from `765cf710f` becomes this step.

*Alternative rejected:* run the full startup worker again after a commit. It checks the credential a second time and calls `begin_startup`, which raises the generation and shows Connecting over a Service that is already Ready.

### D2. One setup form in the window, keyed by Service

The window keeps one `SetupDraft { fields: Vec<String>, seeded_from: SetupSeed }` per `SetupCard` in one map, in place of the three draft types and the Snapcast form's draft. The field rules (`EMBY_SETUP_RULES`, `AUDIOBOOKSHELF_SETUP_RULES`, `SUBSONIC_SETUP_RULES`, and the Snapcast rules) give the field count, the order, which field is the secret, and which fields are settings (D9, D10) and not connection fields. A pick is a field whose value is the picked choice. One `dirty`, `submit`, `test`, and `edit` serve all four cards. There is no `cancel`. The bridge carries two commands, `SetupSave { service, fields }` and `SetupTest { service, fields }`, in place of the per-Service commands. The core dispatches them by `GuiSetupService` to each Service's validation.

Save sends the changed parts. When a connection field changed, or no setup is saved, the connection fields go through the Service's validation, and the changed settings fields save after the commit. When only settings fields changed and a setup is saved, the settings save at once with no validation. A failed validation saves nothing, and the draft keeps every value. Test reads only the connection fields.

*Alternative rejected:* a trait with one implementation per Service. The forms differ only in their field list, so data is enough, and three implementations would bring back the copies.

### D3. One value rule in the core

One core function normalizes the typed values for Save and Test: it trims the URL and the username and removes a trailing `/` from the URL. It never trims the secret. The required check counts a secret that holds only whitespace as empty. Both Save and Test call this function, so they cannot differ.

### D4. The window reseeds its draft from the saved setup's revision

The frame's `GuiSettingsSetup` carries the committed `revision` (0 when nothing is saved). The draft records the `(configured, revision)` it was seeded from. When the shown frame's pair differs, the window reseeds the draft from the saved values, and the secret becomes empty. Results:

- A successful Save raises the revision, so the draft reseeds and the secret clears. Every Service's commit must raise it: the Emby commit sets `EmbySetup.revision` from `next_revision`'s answer, as the Audiobookshelf and Subsonic commits do. `EmbySetup::new` writes 1 every time, so without this an Emby repair leaves `(configured, revision)` unchanged and keeps the typed password in the draft, with the form still dirty.
- A failed Save or any Test changes no revision, so the typed secret stays (spec: *A typed secret is kept until the attempt answers*).
- A confirmed removal makes `configured` false, so the fields go empty only after the confirmation (spec: *Remove asks before it changes the form*).

The submit no longer clears the secret at send. The secret still never comes back in a frame: only the window's own draft holds it.

### D5. Progress in the form, results as toasts

The core setup form replaces its `error` and `success` strings with `running: Option<String>`, the progress text ("Validating…", "Testing…") of the attempt that runs. The shared setup well paints it in the muted ink, never with the alert role. The success or failure of a Save or Test goes to the existing toast system (`ToastSeverity::Success` for a success, the severity the current failure paths use for a failure), and the form paints no result line. A commit may still drop the core form, because no result lives there. A required-field error still paints under its field (spec *A submit checks the required fields*); that is a refusal before a send, not a result.

### D6. The secret field

`SAVED_CREDENTIAL_MASK`, `secret_shown`, and `secret_typed` go. A secret field over a saved credential has an empty value and a placeholder that says that a credential is saved and that an empty field keeps it. The FIELD BASE gets a show/hide control for secret fields: a Lucide `eye` or `eye-off` icon button at the input's trailing edge. It switches the input's `type` between `password` and `text`. The shown fact is window state for each field and resets when the draft reseeds. The control is a content-cursor entry after its field, and Enter on it toggles it, so it has a key path.

### D7. The footer facts

- Save: the draft is dirty and no attempt runs. A Test is never needed.
- Test: the required check would pass over the typed values (a saved credential covers an empty secret as it does for Save), and no attempt runs. A saved setup is not needed.
- Remove: a setup is saved.

Remove replaces Clear and paints at the footer's leading edge, apart from Test and Save at the trailing edge. It raises the existing removal confirmation and does not touch the draft (D4 empties the fields after the confirmation). Cancel goes from every setup footer.

### D8. Esc

In a setup field, Esc only blurs the field (`blur_settings_field`). `cancel_settings_form` no longer reverts the setup forms, and `settings_escape` no longer reverts a dirty setup draft: from the content it returns the keyboard to the sidebar. The draft keeps its values while the screen is open. With no Cancel, the window reseeds every setup draft from the saved setup when the Settings screen opens.

### D9. The Subsonic Library layout pick

The Subsonic form gets a Library layout pick under its connection fields, built with the shared pick and menu-entry builders that the Snapclient mixer uses: "Groups, then albums" and "Albums only". It is a settings field of the Subsonic draft (D2), so a pick changes only the draft and Save writes it. The core writes `config.subsonic_music.levels` and saves it through a section-scoped `[subsonic.music]` save that runs whether or not a setup is saved (a `ConfigSection` variant beside the Keys editor's, which takes the shared config lock and rewrites only that table). It is not `save_config_settings`: `write_subsonic_section` removes the setup keys and returns before `write_subsonic_music_section` when the record holds no setup, so the whole-config save would write no `levels` while the Service is enabled and Not configured. A changed layout clears only the Subsonic Music listings and the artist levels, because the shape changed, and the GUI Library store drops its Subsonic destinations' rows. When a setup is saved, the core then runs the D1 post-Ready step, so the warm-up runs for the new shape. When no setup is saved, it runs no step, so the Service state does not change. The image caches stay, because cover art does not depend on the shape. While Subsonic is disabled, the pick shows as a read-only value in the disabled view.

### D10. The Snapclient settings in the Snapcast form

The Snapclient host, port, soundcard, and latency fields and the player and mixer picks become settings fields of the Snapcast draft (D2). They change only the draft, and the Snapcast form's Save saves them with one durable save and one Owner signal, as the settle-save did. The core loses the staging: `PendingSnapcastPreference`, `pending_snapcast_preference`, `PREFERENCE_SETTLE`, `pending_snapcast_preference_at`, `apply_pending_snapcast_preference`, and the `snapcast_set_snapclient_*` setters go. One core method takes the changed Snapclient values from the Save and calls `save_snapcast_preferences` once. `snapcast_set_play_here` calls `save_snapcast_preferences` itself, because the Play here toggle is outside the form and the timer that saved it goes. Enter in a Snapcast field saves the form (`submit_settings_form`), and Esc only blurs. The Snapclient fields still paint only while a setup is saved.

## Risks / Trade-offs

- [Blitz may not repaint an input whose `type` changes] → The show/hide control test asserts the painted `type` attribute. If Blitz keeps the old face, the field paints the secret face through `data-field-secret` (the style that `field_secret_input_style` already keys on) and the type stays `password`. The user checks this in the live window.
- [The Emby post-Ready step may already run in part on the commit path] → The task for Emby first lists what the startup completion and the commit do now, and the step holds their union once, so nothing runs twice.
- [Raising the Emby setup revision is observable] → `mbvd` already raises it per setup and passes it to `reconcile_running_owner` (`mbvd/src/main.rs`), and the local Owner rereads a changed record, so the Client raising it follows the same rule the Audiobookshelf and Subsonic commits use.
- [A failed Save now keeps a typed secret in window memory longer] → It is the window's own draft, it never goes into a frame, and the next successful Save or reseed clears it. The spec *Secrets never return to the window* still holds.
- [A layout change clears the Subsonic Music listings] → The listings reload from the server. The cover images stay cached.
- [No Cancel] → A user who typed a wrong value types the saved value again, or closes and opens the Settings screen. Nothing saves until Save, so no wrong value reaches the configuration.
- [A toast is less near the form than a line] → The progress line stays in the form, so the user sees that the attempt runs. The result is a toast, as every other result on the Settings screen is (spec *The Settings screen shows the toasts*).

## Migration Plan

No data migration. `[subsonic.music]` keeps its format. The bridge commands change inside one process (the GUI and its core thread), so no compatibility is needed. A rollback is a revert of the change's commits.
