# Design

## Context

See proposal.md for the reasons. The state the design starts from:

- **Two paths go to Ready.** A launch and the Enable toggle run `start_service_worker` (`dispatch/session/service_enable.rs`). Each worker checks the credential and then loads what the Service shows (Subsonic: `ping` and then `getMusicFolders`). A setup commit has its own path for each Service: `commit_subsonic_setup` and `replace_subsonic_confirmed` (`dispatch/subsonic/`), `replace_audiobookshelf_confirmed` (which starts the socket itself), and the Emby commit and replacement (`dispatch/session/emby_service.rs`). Commit `765cf710f` added `list_subsonic_music_folders` as a Subsonic-only repair.
- **Each Service has its own copy of the form.** In the window: `EmbySetupDraft`, `AudiobookshelfSetupDraft`, and `SubsonicSetupDraft`, each with its own `update_*`, `edit_*`, `*_dirty`, `submit_*`, `cancel_*`, and `clear_*` (`mbv-gui/src/window/settings/state/forms.rs`, `service_setup.rs`). In the bridge: six commands (`EmbySetup`, `EmbySetupTest`, and so on). In the core: one `fill_*`, `submit_*`, `test_*`, and `cancel_*` for each Service. The copies already differ: Test trims the password and Save does not (`dispatch/subsonic/form.rs`).
- **A stand-in value fills the secret field.** `SAVED_CREDENTIAL_MASK` is the input's value, and `secret_typed` strips it from each keystroke (`settings_service_pages.rs`).
- **Status lives in error strings.** The core sets `form.error = "Validating…"`, and the page paints `error` as a destructive alert.
- **The secret leaves the draft at send.** `submit_*_setup_form` clears the password right after it sends the command.
- **A commit drops the core form.** `commit_subsonic_setup` sets `subsonic_setup_form = None`, so the success has no line in the form, only a toast.
- **Snapclient typed fields save when the typing settles.** `stage_snapcast_preference` sets `pending_snapcast_preference_at = now + PREFERENCE_SETTLE`, and the maintenance tick saves.
- **No GUI control sets `[subsonic.music]` `levels`.**

## Goals / Non-Goals

**Goals:**

- One post-Ready step per Service that both the launch and each commit run.
- One form model for the three Remote Service setup forms, from the window draft to the core submit.
- The usual password-field pattern, the status lines, Esc, and Remove, as the delta specs say.
- A Subsonic Library layout pick, and Save and Cancel for the typed Snapclient fields.

**Non-Goals:**

- Any check of whether a new URL names the same server. A URL change is always a replacement (user decision).
- Keeping any server-derived state over a replacement or removal. User settings are kept; the `[subsonic.music]` removal bug is already fixed on `main` (`612e83a85`).
- The Feeds form and the Snapcast setup form's own fields. They keep their current models, except that the shared status-line paint also applies to Snapcast.
- A ctrl protocol change. The Owner already rereads a committed setup.

## Decisions

### D1. One post-Ready step for each Service

Each Remote Service gets one `App` method that does all the work after the credential is known to be good (Emby: the library and session loads that the startup completion does now; Audiobookshelf: the socket and the library load; Subsonic: `getMusicFolders` and then the level warm-up). The startup completion calls it after its credential check, and every commit path (first setup, repair, replacement) calls it after `commit_ready`, under the committed generation. The Subsonic startup worker splits into the `ping` and this shared folder load. `list_subsonic_music_folders` from `765cf710f` becomes this step.

*Alternative rejected:* run the full startup worker again after a commit. It checks the credential a second time and calls `begin_startup`, which raises the generation and shows Connecting over a Service that is already Ready.

### D2. One setup form in the window, keyed by Service

The window keeps one `SetupDraft { fields: Vec<String>, seeded_from: SetupSeed }` per `SetupCard` in one map, in place of the three draft types. The field rules (`EMBY_SETUP_RULES`, `AUDIOBOOKSHELF_SETUP_RULES`, `SUBSONIC_SETUP_RULES`) give the field count, the order, and which field is the secret. One `dirty`, `submit`, `cancel`, `test`, and `edit` serve all three cards. The bridge carries two commands, `SetupSave { service, fields }` and `SetupTest { service, fields }`, in place of the six. The core dispatches them by `GuiSetupService` to each Service's validation.

*Alternative rejected:* a trait with one implementation per Service. The forms differ only in their field list, so data is enough, and three implementations would bring back the copies.

### D3. One value rule in the core

One core function normalizes the typed values for Save and Test: it trims the URL and the username and removes a trailing `/` from the URL. It never trims the secret. The required check counts a secret that holds only whitespace as empty. Both Save and Test call this function, so they cannot differ.

### D4. The window reseeds its draft from the saved setup's revision

The frame's `GuiSettingsSetup` carries the committed `revision` (0 when nothing is saved). The draft records the `(configured, revision)` it was seeded from. When the shown frame's pair differs, the window reseeds the draft from the saved values, and the secret becomes empty. Results:

- A successful Save raises the revision, so the draft reseeds and the secret clears.
- A failed Save or any Test changes no revision, so the typed secret stays (spec: *A typed secret is kept until the attempt answers*).
- A confirmed removal makes `configured` false, so the fields go empty only after the confirmation (spec: *Remove asks before it changes the form*).

The submit no longer clears the secret at send. The secret still never comes back in a frame: only the window's own draft holds it.

### D5. One status in the core form

The core setup form replaces its `error` and `success` strings with `status: SetupStatus`, which is `Idle`, `Running(text)`, `Succeeded(text)`, or `Failed(text)`. A commit keeps the form with `Succeeded` and no longer sets it to `None`. The shared setup well paints `Running` in the muted ink, `Failed` in the destructive ink with the alert role, and `Succeeded` in the accent ink. The Snapcast setup form uses the same status.

### D6. The secret field

`SAVED_CREDENTIAL_MASK`, `secret_shown`, and `secret_typed` go. A secret field over a saved credential has an empty value and a placeholder that says that a credential is saved and that an empty field keeps it. The FIELD BASE gets a show/hide control for secret fields: a Lucide `eye` or `eye-off` icon button at the input's trailing edge. It switches the input's `type` between `password` and `text`. The shown fact is window state for each field and resets when the draft reseeds. The control is a content-cursor entry after its field, and Enter on it toggles it, so it has a key path.

### D7. The footer facts

- Save: the draft is dirty and no attempt runs (unchanged).
- Cancel: the draft is dirty (unchanged).
- Test: the required check would pass over the typed values (a saved credential covers an empty secret as it does for Save), and no attempt runs. A saved setup is not needed.
- Remove: a setup is saved.

Remove replaces Clear and paints at the footer's leading edge, apart from Save, Cancel, and Test at the trailing edge. It raises the existing removal confirmation and does not touch the draft (D4 empties the fields after the confirmation).

### D8. Esc

In a Remote Service setup field, Esc only blurs the field (`blur_settings_field`). `cancel_settings_form` no longer reverts the setup forms, and `settings_escape` no longer reverts a dirty setup draft: from the content it returns the keyboard to the sidebar. The draft keeps its values while the screen is open.

### D9. The Subsonic Library layout pick

The Subsonic page's card gets a pick row under the setup well, built with the shared pick and menu-entry builders that the Snapclient mixer uses: "Groups, then albums" and "Albums only". The new command `SubsonicLibraryLayout { album_only: bool }` makes the core write `config.subsonic_music.levels`, save it with `save_config_settings`, and clear only the Subsonic Music listings and the artist levels, because the shape changed. The core then runs the D1 post-Ready step again, so the warm-up runs for the new shape. The image caches stay, because cover art does not depend on the shape. The GUI Library store drops its Subsonic destinations' rows, so they rebuild with the new shape. While Subsonic is disabled, the pick shows as a read-only value in the disabled view.

### D10. Snapclient typed fields with Save and Cancel

The typed Snapclient fields (host, port, soundcard, latency) become a form in the Snapclient preference well, with Save and Cancel in the well's own actions. The core keeps the staged `PendingSnapcastPreference`, but nothing saves it on a timer: `PREFERENCE_SETTLE` and `pending_snapcast_preference_at` go, and two new commands, `SnapcastSettingsCommand::SavePreferences` and `CancelPreferences`, save or drop the staged values. A save signals the Owner once, as the settle-save did. The player and mixer picks and Play here save at once, as before. Enter in a typed Snapclient field saves (in `submit_settings_form`, the `SnapcastPreferences` arm), and Esc only blurs.

## Risks / Trade-offs

- [Blitz may not repaint an input whose `type` changes] → The show/hide control test asserts the painted `type` attribute. If Blitz keeps the old face, the field paints the secret face through `data-field-secret` (the style that `field_secret_input_style` already keys on) and the type stays `password`. The user checks this in the live window.
- [The Emby post-Ready step may already run in part on the commit path] → The task for Emby first lists what the startup completion and the commit do now, and the step holds their union once, so nothing runs twice.
- [A failed Save now keeps a typed secret in window memory longer] → It is the window's own draft, it never goes into a frame, and the next successful Save, Cancel, or reseed clears it. The spec *Secrets never return to the window* still holds.
- [A layout change clears the Subsonic Music listings] → The listings reload from the server. The cover images stay cached.

## Migration Plan

No data migration. `[subsonic.music]` keeps its format. The bridge commands change inside one process (the GUI and its core thread), so no compatibility is needed. A rollback is a revert of the change's commits.
