## ADDED Requirements

### Requirement: A Podcasts library restores only the launch keys the current build writes

At start the GUI Client SHALL restore a Podcasts library's saved episode pick and saved open show only when the saved key is one the current build writes. A saved key written by an earlier build in another form SHALL restore nothing for that library: no episode is picked and every show band is closed. A key the current build writes SHALL restore as before.

#### Scenario: An episode pick saved by an earlier build

- **GIVEN** a launch location whose Podcasts entry holds an episode pick in a form an earlier build wrote
- **WHEN** the GUI Client starts and the user opens that Podcasts library
- **THEN** no episode is picked and the Hero shows no episode
- **AND** the library paints as a library with no saved pick

#### Scenario: An open show saved by an earlier build

- **GIVEN** a launch location whose Podcasts entry names its open show in a form an earlier build wrote
- **WHEN** the GUI Client starts and the user opens that Podcasts library
- **THEN** every show band is closed

#### Scenario: A current open show and pick restore

- **GIVEN** a launch location the current build wrote, holding an open show and an episode pick under that show
- **WHEN** the GUI Client starts and the user opens that Podcasts library
- **THEN** that show band is open and that episode is picked
