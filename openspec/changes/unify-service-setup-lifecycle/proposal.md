# Proposal

## Why

The Service setup forms of the GUI (Emby, Audiobookshelf, Subsonic) are hard to fill in, and a Save feels unsafe. A save can lose the typed password, progress shows as an error, and Test is not available before the first save. The structure under them is fragile. A setup Save brings a Service to Ready by a different path than a launch, so the work that only the launch path does was missing after a Save (the missing Music folders, fixed in `765cf710f`). Each Service also keeps its own copy of the form code, and the copies already behave differently. A Subsonic Remove deleted the user's library layout setting, which the GUI cannot set, so after a reconnect the Music library showed one "Unknown Artist" group and opened slowly.

## What Changes

- **Normal web form behaviour.** The setup forms behave as normal web forms: the fields show the saved values, nothing saves until Save, Save sends every field, the server check runs, a success saves them all and the fields show what is saved, and a failure saves nothing and keeps what the user typed. There is no dirty check, no partial save, and no Cancel button. **BREAKING** for the current Cancel button.
- **One path to Ready.** A committed setup (a first setup, a repair, or a replacement) and a launch run the same startup step for the Service. No step runs only at launch. This replaces the Subsonic-only fix in `765cf710f` with one shared step for all Remote Services.
- **One setup form.** Emby, Audiobookshelf, Subsonic, and Snapcast share one form for Save, Test, Remove, the required check, and the secret field.
- **The secret field follows the usual password pattern.** A saved password or API key shows as an empty field with the hint "Saved – leave empty to keep". No stand-in characters go into the field's value. The field has a show/hide control.
- **Progress is not an error, and results are toasts.** "Validating…" and "Testing…" show as a neutral progress line in the form. The success or failure of a Save or Test shows as a toast through the existing toast system, not as a line in the form.
- **Test works before the first Save, and it is never a gate.** Save never needs a Test first. Test and Save read the typed values by the same rule (the same trimming).
- **Esc keeps the typed values.** Esc in a setup field returns the keyboard to the page and discards nothing. The forms show the saved values again when the Settings screen opens.
- **Remove replaces Clear.** The destructive action is "Remove server…". It stands apart from Save and Test and leaves the fields unchanged until the user confirms the removal.
- **A server change clears server state and keeps user settings.** A new server URL is always a Service replacement. It clears all state that came from the previous server (credential, caches, queue items, library positions, artist names). mbv makes no attempt to keep or resume that state. Settings that the user set on purpose (for example the Subsonic library layout in `[subsonic.music]`) are never deleted by a Remove, a replacement, or a reconnect. The bug where a Subsonic Remove deleted `[subsonic.music]` is already fixed on `main` (`612e83a85`).
- **Subsonic gets a Library layout control.** The Subsonic form gets a "Library layout" pick (Groups, then albums / Albums only). It saves with the form to `[subsonic.music]` `levels`, so the GUI can set what today only a config edit can set.
- **The Snapclient settings join the Snapcast form.** The Snapclient host, port, soundcard, and latency fields and the player and mixer picks no longer save by themselves. They save with the Snapcast form's one Save. The Play here toggle is not a Settings form control (it is in the Library top bar, the Snapcast list, and the tray), so it still saves at once. **BREAKING** for the current settle-save behaviour.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `service-management`: a committed setup starts the Service by the launch's startup step; a server change clears all state from the previous server and keeps the user's settings.
- `gui-settings-screen`: the one setup form for the Emby, Audiobookshelf, Subsonic, and Snapcast pages, its secret field, its progress line and result toasts, its buttons, and Esc.
- `subsonic-service`: a committed setup lists the Music folders through the startup step; a Remove or replacement keeps `[subsonic.music]`.
- `subsonic-music-library`: the Subsonic form's Library layout pick sets `levels` at Save.
- `snapcast-service`: the setup form has no cancel.
- `snapcast-snapclient`: the Snapclient fields and picks save with the Snapcast form's Save, not when the typing settles or at the pick.

## Impact

- `crates/mbv-client-core`: the per-Service setup dispatch (`dispatch/emby`, `dispatch/audiobookshelf`, `dispatch/subsonic`, `dispatch/session/services_forms.rs`, `service_enable.rs`, `service_startup/`), the setup-form state, and the Snapcast preference staging (`snapcast_service.rs`).
- `crates/mbv-gui`: the setup fields and form actions (`window/settings/state/forms.rs`, `window/settings/service_setup.rs`), the Service pages (`window/components/settings_service_pages.rs` and `snapcast.rs`), the field (`window/components/field/`), and the settings commands (`gui_core/gui_settings/`).
- No ctrl protocol change. The Owner already rereads a committed setup.
