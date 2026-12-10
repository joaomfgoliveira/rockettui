## MODIFIED Requirements

### Requirement: Room info banner
`gi` in Normal mode SHALL toggle a banner at the top of the message pane, inside its border and above the messages. The banner SHALL list the room's topic, then its announcement, then its description, each with a label, and SHALL leave out a field that is empty or missing. At start the banner SHALL be shown or hidden as it was when the client last ran, and hidden when there is no saved state.

#### Scenario: Show
- **WHEN** the open room has a topic and an announcement and the user presses `gi`
- **THEN** the banner shows the topic and then the announcement, each labelled, above the messages

#### Scenario: Hide
- **WHEN** the banner is shown and the user presses `gi`
- **THEN** the banner is hidden and the messages use the full pane

#### Scenario: Empty field left out
- **WHEN** a room has a topic and no description
- **THEN** the banner shows the topic and no description line

#### Scenario: Hidden at start
- **WHEN** the client starts and no state was ever saved
- **THEN** no banner is shown until the user presses `gi`

#### Scenario: Shown again after a restart
- **WHEN** the user turned the banner on, quit and started the client again
- **THEN** the banner is shown for the room that opens, with fresh info

#### Scenario: Hidden again after a restart
- **WHEN** the user turned the banner off, quit and started the client again
- **THEN** no banner is shown

### Requirement: Banner state follows the user
The banner state SHALL be one flag for the whole client, not one per room. While it is on, opening another room SHALL show that room's banner. The flag SHALL be saved when it is toggled and read once at start, from a file in the client's state directory that holds only `on` or `off`. A missing, unreadable, oversized or unrecognised file SHALL mean off, and a failed write SHALL show nothing and change nothing else. The file SHALL NOT hold any room or text from the server.

#### Scenario: Switch rooms
- **WHEN** the banner is on and the user opens another room
- **THEN** the banner stays on and shows the new room's info

#### Scenario: Unusable file
- **WHEN** the saved file is missing, unreadable or says something else
- **THEN** the banner starts hidden and no error is shown

#### Scenario: Toggled before the file is read
- **WHEN** the user presses `gi` before the saved state has been read
- **THEN** the user's choice wins and the late answer changes nothing

#### Scenario: Write fails
- **WHEN** the state directory cannot be written
- **THEN** the banner still toggles and nothing is shown about it
