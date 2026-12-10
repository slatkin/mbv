# Proposal

## Why

The Service setup forms of the GUI (Emby, Audiobookshelf, Subsonic) are hard to fill in, and a Save feels unsafe. A save can lose the typed password, progress shows as an error, and Test is not available before the first save. The structure under them is fragile. A setup Save brings a Service to Ready by a different path than a launch, so the work that only the launch path does was missing after a Save (the missing Music folders, fixed in `765cf710f`). Each Service also keeps its own copy of the form code, and the copies already behave differently. A Subsonic Remove deleted the user's library layout setting, which the GUI cannot set, so after a reconnect the Music library showed one "Unknown Artist" group and opened slowly.

## What Changes

- **One path to Ready.** A committed setup (a first setup, a repair, or a replacement) and a launch run the same startup step for the Service. No step runs only at launch. This replaces the Subsonic-only fix in `765cf710f` with one shared step for all Remote Services.
- **One setup-form model.** Emby, Audiobookshelf, Subsonic, and Snapcast share one form model for the draft, the dirty check, Save, Test, Remove, the required check, and the secret field. The window keeps the draft. The core gets the values only at Save or Test.
- **One Save, no immediate save, no Cancel.** On each setup page the user types or picks every value, can press Test, and then presses Save. No field or pick on a setup page saves by itself. The setup forms have no Cancel button. **BREAKING** for the current Cancel button.
- **The secret field follows the usual password pattern.** A saved password or API key shows as an empty field with the hint "Saved – leave empty to keep". No stand-in characters go into the field's value. The field has a show/hide control.
- **Progress is not an error, and results are toasts.** "Validating…" and "Testing…" show as a neutral progress line in the form. The success or failure of a Save or Test shows as a toast through the existing toast system, not as a line in the form.
- **The typed secret stays until the answer.** A Save or Test keeps the typed secret in the draft until the attempt ends. A success clears it. A failure keeps it, so the user can correct one field and try again.
- **Test works before the first Save, and it is never a gate.** Test is available when the required fields hold values, not only when a setup is saved. Save never needs a Test first. Test and Save read the typed values by the same rule (the same trimming).
- **Esc keeps the typed values.** Esc in a setup field returns the keyboard to the page and discards nothing. The window reseeds the drafts from the saved setup when the Settings screen opens.
- **Remove replaces Clear.** The destructive action is "Remove server…". It stands apart from Save and Test and leaves the fields unchanged until the user confirms the removal.
- **A server change clears server state and keeps user settings.** A new server URL is always a Service replacement. It clears all state that came from the previous server (credential, caches, queue items, library positions, artist names). mbv makes no attempt to keep or resume that state. Settings that the user set on purpose (for example the Subsonic library layout in `[subsonic.music]`) are never deleted by a Remove, a replacement, or a reconnect. The bug where a Subsonic Remove deleted `[subsonic.music]` is already fixed on `main` (`612e83a85`).
- **Subsonic gets a Library layout control.** The Subsonic form gets a "Library layout" pick (Groups, then albums / Albums only). Save writes it to `[subsonic.music]` `levels`, so the GUI can set what today only a config edit can set.
- **The Snapclient settings join the Snapcast form.** The Snapclient host, port, soundcard, and latency fields and the player and mixer picks no longer save by themselves. They save with the Snapcast form's one Save. The Play here toggle is not a Settings form control (it is in the Library top bar, the Snapcast list, and the tray), so it still saves at once. **BREAKING** for the current settle-save behaviour.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `service-management`: a committed setup starts the Service by the launch's startup step; a server change clears all state from the previous server and keeps the user's settings.
- `gui-settings-screen`: the setup form's secret field, its progress line and result toasts, the kept secret on failure, Test before the first Save, no Cancel, Esc behaviour, the Remove action, and the shared form for the Emby, Audiobookshelf, Subsonic, and Snapcast pages.
- `subsonic-service`: a committed setup lists the Music folders through the startup step; a Remove or replacement keeps `[subsonic.music]`.
- `subsonic-music-library`: the Subsonic form's Library layout pick sets `levels` at Save.
- `snapcast-snapclient`: the Snapclient fields and picks save with the Snapcast form's Save, not when the typing settles or at the pick.

## Impact

- `crates/mbv-client-core`: the per-Service setup dispatch (`dispatch/emby`, `dispatch/audiobookshelf`, `dispatch/subsonic`, `dispatch/session/services_forms.rs`, `service_enable.rs`, `service_startup/`), the setup-form state, and the Snapcast preference staging (`snapcast_service.rs`).
- `crates/mbv-gui`: the setup drafts and form actions (`window/settings/state/forms.rs`, `window/settings/service_setup.rs`), the Service pages (`window/components/settings_service_pages.rs` and `snapcast.rs`), the field (`window/components/field/`), and the settings commands (`gui_core/gui_settings/`).
- `crates/mbv-config`: the Subsonic music-settings save that the layout control calls.
- No ctrl protocol change. The Owner already rereads a committed setup.
