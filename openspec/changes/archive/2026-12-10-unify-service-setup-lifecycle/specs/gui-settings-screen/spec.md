# Spec Delta

## ADDED Requirements

### Requirement: The setup forms behave as one form

The Emby, Audiobookshelf, Subsonic, and Snapcast setup forms SHALL follow one set of form rules: Save, Test, Remove, the required check, the secret field, the progress line, and the result toasts. A form SHALL differ from another only in its fields. Save and Test SHALL read the typed values by the same rule, so a Test that passes predicts the Save of the same values.

#### Scenario: Test and Save read the same password

- **GIVEN** the Subsonic page holds a password with a space at its end
- **WHEN** the user presses Test and then Save
- **THEN** the Test and the Save send the same password value

#### Scenario: The same rule on every page

- **GIVEN** the Audiobookshelf page and the Subsonic page each hold an empty required field
- **WHEN** the user presses Save on each page
- **THEN** each page refuses the Save in the same way

### Requirement: A setup form saves only with its one Save

Every field and pick of a setup form SHALL change only the form until the user presses Save. Save SHALL send every field and check the connection with the server. A check that succeeds SHALL save every sent value, and the form SHALL then show the saved values. A check that fails SHALL save nothing, and the form SHALL keep every typed value. Save and Test SHALL be available whenever no attempt runs. A setup form SHALL have no Cancel button.

#### Scenario: A pick saves nothing by itself

- **GIVEN** the Snapcast page shows its saved setup
- **WHEN** the user picks a Snapclient mixer
- **THEN** nothing is saved

#### Scenario: One Save saves every value

- **GIVEN** the user typed a Snapclient host and picked a Snapclient mixer
- **WHEN** the user presses Save and the connection check succeeds
- **THEN** one durable save carries the new host and the new mixer

#### Scenario: A failed check saves nothing

- **GIVEN** the user picked a Snapclient mixer and the Snapserver does not answer
- **WHEN** the user presses Save
- **THEN** nothing is saved and the form still shows the picked mixer

#### Scenario: No Cancel in the footer

- **WHEN** the user opens the Emby page
- **THEN** the setup form's footer shows Remove, Test, and Save, and no Cancel

### Requirement: A typed secret is kept until the attempt answers

A Save or Test SHALL keep the typed password or API key in the form until the attempt ends. A Save that succeeds SHALL clear it. A Save or Test that fails SHALL keep it, and Save SHALL stay available, so the user can correct one field and try again without typing the secret again.

#### Scenario: A failed Save keeps the password

- **GIVEN** the user typed a server URL with a typing error and a password on the Subsonic page
- **WHEN** the user presses Save and the validation fails
- **THEN** the password field still holds the typed password
- **THEN** after the user corrects the server URL, Save is available and sends the kept password

#### Scenario: A successful Save clears the password

- **WHEN** a Save on the Emby page succeeds
- **THEN** the password field is empty and shows that a saved credential exists

### Requirement: Test is available before the first Save

Test SHALL be available whether or not a setup is saved, and the required check SHALL apply to it as to Save. A Test SHALL save nothing. Save SHALL never need a Test first.

#### Scenario: Testing a first setup

- **GIVEN** Subsonic is Not configured
- **WHEN** the user types a server URL, username, and password and presses Test
- **THEN** a toast shows the test result and nothing is saved

#### Scenario: Save with no Test

- **GIVEN** Subsonic is Not configured
- **WHEN** the user types a server URL, username, and password and presses Save without a Test
- **THEN** the Save runs

#### Scenario: Test with an empty required field

- **GIVEN** Subsonic is Not configured and the password field is empty
- **WHEN** the user presses Test
- **THEN** the required check refuses the Test and sends nothing

### Requirement: Setup progress is neutral and results are toasts

While a Save or Test runs, the form SHALL show its progress as a neutral status, never as an error. The success or failure of a Save or Test SHALL show as a toast, and the form SHALL show no result line.

#### Scenario: A Save in progress

- **WHEN** the user presses Save on the Subsonic page
- **THEN** the form shows a neutral progress status and no error

#### Scenario: A Save that succeeds

- **WHEN** a Save on the Audiobookshelf page succeeds
- **THEN** a success toast shows and the form shows no result line

#### Scenario: A Save that fails

- **WHEN** a Save on the Emby page fails its validation
- **THEN** a failure toast shows and the form shows no result line

### Requirement: Esc in a setup field keeps the typed values

Esc in a setup field SHALL return the keyboard to the page and SHALL keep every typed value. The setup forms SHALL show the saved setup again when the Settings screen opens.

#### Scenario: Esc after typing

- **GIVEN** the user typed a new server URL and a password on the Emby page
- **WHEN** the user presses Esc
- **THEN** the page holds the keyboard and both fields keep the typed values

### Requirement: Remove asks before it changes the form

The setup form's destructive action SHALL remove the saved setup and SHALL be separate from Save and Test. It SHALL leave the form's fields unchanged until the user confirms the removal. A cancelled confirmation SHALL leave the form as it was.

#### Scenario: Cancelling a removal

- **GIVEN** the Subsonic page shows its saved setup
- **WHEN** the user starts the removal and cancels the confirmation
- **THEN** the fields show the saved setup and the setup is unchanged

#### Scenario: Confirming a removal

- **WHEN** the user starts the removal on the Emby page and confirms it
- **THEN** the setup is removed and the fields are empty

### Requirement: A secret field can show its typed text

Each password or API-key field SHALL have a control that shows or hides the typed text. The control SHALL have a key path, as every Settings action does. The field SHALL start hidden and SHALL return to hidden when the form shows the saved values again.

#### Scenario: Showing the typed password

- **GIVEN** the user typed a password on the Emby page
- **WHEN** the user activates the field's show control
- **THEN** the field shows the typed text, and a second activation hides it

## MODIFIED Requirements

### Requirement: Esc closes the screen from the sidebar

Esc SHALL close the Settings screen while the sidebar holds the keyboard. While the section content holds the keyboard, Esc SHALL first cancel the open edit, capture, or Feed form, or leave a focused setup field with its typed value kept, and otherwise return the keyboard to the sidebar.

#### Scenario: Esc from the content returns to the sidebar

- **GIVEN** the Settings screen is open, the content holds the keyboard, and no edit is open
- **WHEN** the user presses Esc
- **THEN** the sidebar holds the keyboard and the screen stays open

#### Scenario: Esc from the sidebar closes the screen

- **GIVEN** the sidebar holds the keyboard
- **WHEN** the user presses Esc
- **THEN** the Settings screen closes

### Requirement: Each Service has its own page under Services

The Settings screen SHALL provide one page per Service underneath the Sources group: Emby, Audiobookshelf, and Subsonic pages SHALL carry the connection settings (server URL and credential form with Save, Test, and Remove), and the Subsonic form SHALL also carry the Library layout pick. The Feeds page SHALL carry the feed subscription management, and the Snapcast page SHALL carry one form with the Snapcast setup and the Snapclient settings, and the play-here preference.

#### Scenario: Opening the Emby page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Emby in the sidebar
- **THEN** the content shows the Emby page with its connection form
- **THEN** no other Service's form is shown

#### Scenario: Opening the Subsonic page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Subsonic in the sidebar
- **THEN** the content shows the Subsonic page with its URL, username, and password form and its Library layout pick
- **THEN** no other Service's form is shown

#### Scenario: The Feeds page manages subscriptions

- **GIVEN** the Settings screen shows the Feeds Service's page
- **WHEN** the user adds a feed URL that serves valid entries
- **THEN** the page shows the add in progress, and then the new subscription in the list

#### Scenario: The Snapcast page shows the Snapcast settings

- **GIVEN** Snapcast has a saved setup
- **WHEN** the user selects Snapcast under Sources in the sidebar
- **THEN** the content shows the Snapcast page with the saved host and port

### Requirement: The setup fields show the saved values

Each connection page's fields SHALL show the saved server URL and account name. A saved password or API key SHALL show as an empty field whose hint says a credential is saved and an empty field keeps it; no stand-in characters SHALL be its value, and the credential never leaves the core. Saving with the secret field empty SHALL keep and validate the saved credential; a changed server URL or Emby account name SHALL demand the password again.

#### Scenario: The saved values fill the Emby page

- **GIVEN** Emby has a saved setup with the account name the server reported
- **WHEN** the user opens the Emby page
- **THEN** the server URL and username fields show the saved values
- **THEN** the password field is empty and its hint says a credential is saved

#### Scenario: Typing into a field over a saved credential

- **GIVEN** the Subsonic page shows a saved credential
- **WHEN** the user clicks into the password field and types a password that starts with an asterisk
- **THEN** the field holds exactly the typed characters

#### Scenario: Saving keeps the saved credential

- **GIVEN** the Emby page shows its saved setup with the password field left empty
- **WHEN** the user presses Save
- **THEN** the saved credential is revalidated and kept, and the saved setup is unchanged

#### Scenario: A changed connection demands the password

- **GIVEN** the Emby page shows its saved setup
- **WHEN** the user changes the server URL and presses Save with the password field left empty
- **THEN** the password field shows its required error and nothing is saved

### Requirement: A submit checks the required fields

A submit (Save, Test, or Add) with an empty required field SHALL send nothing, SHALL paint that field's error under it, and SHALL move the cursor to the first refused field. The error SHALL clear at the field's next keystroke. The Emby, Audiobookshelf, Subsonic, Snapcast setup, and Feed forms SHALL all use this one check.

#### Scenario: Saving with an empty required field

- **GIVEN** the Audiobookshelf page's Server URL field is empty
- **WHEN** the user presses Save
- **THEN** the Server URL field shows "Server URL is required" under it
- **THEN** nothing is sent and the cursor rests on the Server URL field

#### Scenario: Typing clears the error

- **GIVEN** the Server URL field shows its required error
- **WHEN** the user types into the Server URL field
- **THEN** the field's error clears

#### Scenario: Adding a feed with no URL

- **GIVEN** the Feeds page's add form is open with an empty URL
- **WHEN** the user presses Add
- **THEN** the URL field shows its required error and the form stays open
