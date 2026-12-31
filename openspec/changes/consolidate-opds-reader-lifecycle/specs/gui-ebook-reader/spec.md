# Spec Delta

## ADDED Requirements

### Requirement: An open book can be parked and resumed
The reader SHALL let the user leave an open book without closing it. The book is then parked: it stays open, and the Books destination shows its library with a control that resumes the book and a control that closes it. A book that the user left by a switch to another destination SHALL resume when the user returns to the Books destination. A book that the user left for the Books library, or that another screen superseded, SHALL stay parked until the user resumes it.

#### Scenario: Switching to another destination and back
- **GIVEN** the reader shows a book
- **WHEN** the user opens another destination and then opens the Books destination again
- **THEN** the other destination shows at once, and the reader shows the book again on the return

#### Scenario: Switching away and back before the first switch is complete
- **GIVEN** the reader shows a book
- **WHEN** the user presses another destination and then presses Books before the window shows the other destination
- **THEN** the reader shows the book and the book is not left parked

#### Scenario: Opening the Books library from the reader
- **GIVEN** the reader shows a book
- **WHEN** the user presses the Books destination or the reader's library control
- **THEN** the Books library shows with the parked book's controls, and the book stays open

#### Scenario: A screen supersedes the reader
- **GIVEN** the reader shows a book
- **WHEN** the user opens Playlists or Snapcast and then closes that screen
- **THEN** the Books library shows with the parked book's controls

#### Scenario: Closing a parked book
- **GIVEN** a book is parked
- **WHEN** the user presses the parked book's close control
- **THEN** the book closes and the Books library shows without the parked book's controls

#### Scenario: The Books destination moves in the tab order
- **GIVEN** a book is parked
- **WHEN** another Service adds or removes a destination before Books in the tab order
- **THEN** the parked book's controls show on the Books destination and on no other destination

### Requirement: A reader that comes back shows both columns
A reader that leaves the screen in Focus mode SHALL come back with Focus mode off and the Queue column visible.

#### Scenario: Returning to a book that was left in Focus mode
- **GIVEN** the reader shows a book in Focus mode
- **WHEN** the user switches to another destination and then returns to the Books destination
- **THEN** the reader shows the book with the Queue column beside it

### Requirement: Only a user action shows the reader
The reader SHALL show only for a Read, for a resume, or for a return to the Books destination that resumes the book. A reading position that a sync settles SHALL NOT show the reader. A book that the user closed SHALL stay closed until the user presses Read again.

#### Scenario: A settled position arrives while a screen covers the reader
- **GIVEN** a book is open and the Snapcast screen superseded the reader
- **WHEN** KOSync answers with a newer position
- **THEN** the Snapcast screen stays

#### Scenario: A settled position arrives as the book closes
- **GIVEN** a book is open and its KOSync answer is not here yet
- **WHEN** the user closes the book and the answer lands immediately after
- **THEN** the reader stays closed

#### Scenario: Read on the parked book
- **GIVEN** a book is parked
- **WHEN** the user presses Read on the same book in the same format
- **THEN** the reader shows that book at its latest recorded position

#### Scenario: A Read lands while a screen covers the Library panel
- **GIVEN** the user pressed Read and then opened Playlists over the Books destination
- **WHEN** the book finishes its download
- **THEN** Playlists stays and keeps its keys, and the reader shows the book when the user closes Playlists, also when a press on the Books destination closes it

### Requirement: A settled position moves only a reading the user has not moved
When KOSync settles a newer position after a book opened, the reader SHALL move to that position if the user has not moved the reading, whether the reader shows or the book is parked. If the user has moved the reading, the reader SHALL stay where the user is. A settled position SHALL NOT change the reader's display settings.

#### Scenario: The position settles while the reader shows
- **GIVEN** the reader shows a book and the user has not moved it
- **WHEN** KOSync settles a newer position in another chapter or on another page
- **THEN** the reader shows that chapter or page

#### Scenario: The position settles while the book is parked
- **GIVEN** the user parked a book before its KOSync answer arrived
- **WHEN** KOSync settles a newer position and the user then resumes the book
- **THEN** the reader shows the settled chapter or page

#### Scenario: The user moved first
- **GIVEN** the reader shows a book and the user turned to another chapter or page
- **WHEN** KOSync settles a different position
- **THEN** the reader stays where the user is, and the recorded position is the user's

#### Scenario: The user changed the text size first
- **GIVEN** the reader shows an EPUB and the user changed the text size but did not move the reading
- **WHEN** KOSync settles a newer position
- **THEN** the reader moves to that position and keeps the new text size

### Requirement: A Read opens the book and format that the user picked
A Read that completes while another book is open SHALL replace that book. A Read of another format of the open book SHALL open the picked format.

#### Scenario: Reading the second format of the open book
- **GIVEN** a book is open as an EPUB and is parked
- **WHEN** the user switches its format to PDF and presses Read
- **THEN** the reader shows the PDF with the PDF controls

### Requirement: A position and a close belong to one reading
A reading position SHALL be recorded only for the reading that reported it. A close SHALL close only the reading that the user closed.

#### Scenario: A second book opens while the first one still reports
- **GIVEN** the user reads one book while another book downloads
- **WHEN** the second book opens and the first reader then reports its last position
- **THEN** the second book's recorded position does not change

#### Scenario: A second book opens as the user closes the first one
- **GIVEN** a book is parked while another book downloads
- **WHEN** the user closes the parked book at the moment the second book opens
- **THEN** the second book stays open
