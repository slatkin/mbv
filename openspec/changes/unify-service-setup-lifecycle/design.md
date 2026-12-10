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
- **The Snapclient picks also stage.** `snapcast_set_snapclient_{player,mixer}` and `snapcast_set_play_here` stage on the same timer as the typed fields.
- **Setup results show twice.** A commit already raises a success toast (`dispatch/subsonic/service_completion.rs`), and the form also paints its `error` and `success` strings.
- **Blitz sends no form-submit event to the app.** `blitz-dom` turns a submit into a navigation (`events/keyboard.rs` has a TODO for a submit event), so an HTML `<form>` element cannot carry the submit.

## Goals / Non-Goals

**Goals:**

- The setup forms behave as normal web forms. Where this design does not say a behaviour, use the normal web form behaviour.
- One post-Ready step per Service that both the launch and each commit run.
- One form for the Emby, Audiobookshelf, Subsonic, and Snapcast pages.
- A Subsonic Library layout pick and the Snapclient settings as fields of their forms.

**Non-Goals:**

- A dirty check, a partial save, or a Cancel button.
- Any check of whether a new URL names the same server. A URL change is always a replacement (user decision).
- Keeping any server-derived state over a replacement or removal. User settings are kept; the `[subsonic.music]` removal bug is already fixed on `main` (`612e83a85`).
- The Feeds add form. It keeps its current model.
- The Play here toggle. It is a playback control outside the Settings forms, so it still saves at once.
- A ctrl protocol change. The Owner already rereads a committed setup.

## Decisions

### D1. One post-Ready step for each Service

Each Remote Service gets one `App` method that does all the work after the credential is known to be good (Emby: the library and session loads that the startup completion does now; Audiobookshelf: the socket and the library load; Subsonic: `getMusicFolders` and then the level warm-up). The startup completion calls it after its credential check, and every commit path (first setup, repair, replacement) calls it after `commit_ready`, under the committed generation. The Subsonic startup worker splits into the `ping` and this shared folder load. `list_subsonic_music_folders` from `765cf710f` becomes this step.

*Alternative rejected:* run the full startup worker again after a commit. It checks the credential a second time and calls `begin_startup`, which raises the generation and shows Connecting over a Service that is already Ready.

### D2. One form, and Save sends all of it

The window keeps the field values of each setup page, one list for each `SetupCard`, in place of the three draft types and the Snapcast form's core-held fields. The field rules (`EMBY_SETUP_RULES`, `AUDIOBOOKSHELF_SETUP_RULES`, `SUBSONIC_SETUP_RULES`, and the Snapcast rules) give the field count, the order, and which field is the secret. A pick is a field whose value is the picked choice.

The bridge carries two commands, `SetupSave { service, fields }` and `SetupTest { service, fields }`, in place of the per-Service commands. Both carry every field.

- Save runs the required check, then checks the connection with the server. When the check succeeds, it saves every submitted value. When it fails, it saves nothing. A replacement that waits for its confirmation holds every submitted value, and the confirmation saves them all.
- Test runs the required check, then checks the connection with the server. It saves nothing.

Save does not compare the values with the saved ones. Enter in a field runs Save. The window runs the submit itself and uses no `<form>` element (see Context).

*Alternative rejected:* a form library. `dioform` needs Dioxus 0.7, and the GUI is on 0.8.0-alpha.4.

### D3. One value rule in the core

One core function normalizes the typed values for Save and Test: it trims the URL and the username and removes a trailing `/` from the URL. It never trims the secret. The required check counts a secret that holds only whitespace as empty. Both Save and Test call this function, so they cannot differ.

### D4. The form shows the saved values after a successful Save

A web page loads again after a successful save. The window has no page load, so the core tells it when to fill the fields again: `GuiSettingsSetup` and `GuiSettingsSnapcast` carry `saved: u64`, a count that the core raises at each successful Save and each confirmed removal of that Service in this run. The window fills a page's fields from the saved values:

- when the page first shows,
- when the Settings screen opens, and
- when `saved` changes.

A filled secret field is empty. Nothing else fills the fields, so a failed Save, any Test, a cancelled confirmation, and a Play here toggle keep the typed values. The count is not the setup revision.

The submit no longer clears the secret at send. The secret never comes back in a frame: only the window's own fields hold it.

### D5. Progress in the form, results as toasts

The core setup form replaces its `error` and `success` strings with `running: Option<String>`, the progress text ("Validating…", "Testing…") of the attempt that runs. The shared setup well paints it in the muted ink, never with the alert role. The success or failure of a Save or Test goes to the existing toast system (`ToastSeverity::Success` for a success, the severity the current failure paths use for a failure), and the form paints no result line. A required-field error still paints under its field (spec *A submit checks the required fields*).

### D6. The secret field

`SAVED_CREDENTIAL_MASK`, `secret_shown`, and `secret_typed` go. A secret field over a saved credential has an empty value and a placeholder that says that a credential is saved and that an empty field keeps it. The FIELD BASE gets a show/hide control for secret fields: a Lucide `eye` or `eye-off` icon button at the input's trailing edge. It switches the input's `type` between `password` and `text`. The shown fact is window state for each field and resets when the fields fill (D4). The control is a content-cursor entry after its field, and Enter on it toggles it, so it has a key path.

### D7. The buttons

- Save and Test: available while no attempt runs.
- Remove: shown when a setup is saved.

Remove replaces Clear and paints at the footer's leading edge, apart from Test and Save at the trailing edge. It raises the existing removal confirmation and does not touch the fields. Cancel goes from every setup footer, with the bridge's `CancelSetup` commands and each core cancel method that then has no caller.

### D8. Esc

In a setup field, Esc only leaves the field (`blur_settings_field`). From the content, `settings_escape` returns the keyboard to the sidebar and changes no field.

### D9. The Subsonic Library layout pick

The Subsonic form gets a Library layout pick under its connection fields, built with the shared pick and menu-entry builders that the Snapclient mixer uses: "Groups, then albums" and "Albums only". It is a field of the form (D2). A successful Save writes `config.subsonic_music.levels` after it persists the setup, with `save_config_settings`. When the layout changed, the commit clears the Subsonic Music listings and the artist levels before the D1 post-Ready step, and the GUI Library store drops its Subsonic destinations' rows. The image caches stay, because cover art does not depend on the shape. While Subsonic is disabled, the pick shows as a read-only value in the disabled view.

### D10. The Snapclient settings in the Snapcast form

The Snapclient host, port, soundcard, and latency fields and the player and mixer picks become fields of the Snapcast form (D2). `apply_snapcast_setup_completion_inner` writes the connection and the Snapclient values in its one `update_snapcast_setup` call, and keeps only `play_here` from the committed record. This is one durable save and one Owner signal. An empty Snapclient field clears its override. A port or latency that is not a valid number refuses the Save under its field. The Snapclient fields still paint only while a setup is saved.

The core loses the staging: `PendingSnapcastPreference`, `pending_snapcast_preference`, `PREFERENCE_SETTLE`, `pending_snapcast_preference_at`, `apply_pending_snapcast_preference`, and the `snapcast_set_snapclient_*` setters go. `snapcast_set_play_here` saves at once itself.

## Risks / Trade-offs

- [Blitz may not repaint an input whose `type` changes] → The show/hide control test asserts the painted `type` attribute. If Blitz keeps the old face, the field paints the secret face through `data-field-secret` (the style that `field_secret_input_style` already keys on) and the type stays `password`. The user checks this in the live window.
- [The Emby post-Ready step may already run in part on the commit path] → The task for Emby first lists what the startup completion and the commit do now, and the step holds their union once, so nothing runs twice.
- [A change of only the layout or a Snapclient setting needs the server] → This is the behaviour of a web form that the server checks. A Save with the server down saves nothing, and the fields keep the values.
- [A failed Save keeps a typed secret in window memory longer] → It is the window's own field, it never goes into a frame, and the next fill clears it. The spec *Secrets never return to the window* still holds.
- [A running check cannot be cancelled] → Each check is bounded, and a newer submit supersedes an older one.

## Migration Plan

No data migration. `[subsonic.music]` keeps its format. The bridge commands change inside one process (the GUI and its core thread), so no compatibility is needed. A rollback is a revert of the change's commits.
