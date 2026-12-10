# room-info Specification

## Purpose

Shows a room's topic, description and announcement in a banner at the top of the message pane, toggled from the keyboard, so the user can read what a room is for without leaving the terminal.

## Requirements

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

### Requirement: Room without info
A room that has none of the three fields SHALL draw no banner. Pressing `gi` in such a room SHALL leave the flag as it toggled and show a short status message that the room has no info.

#### Scenario: Direct message
- **WHEN** the user turns the banner on in a room with no topic, description or announcement
- **THEN** no banner is drawn and the status line says the room has no info

#### Scenario: Next room has info
- **WHEN** the flag is on in a room without info and the user opens a room that has a topic
- **THEN** that room's banner is drawn

### Requirement: Banner size
The banner SHALL be at most 5 rows tall. Text longer than the rows left SHALL wrap and be cut with `…` at the last row. The banner SHALL give up rows, down to none, so that the message pane keeps room for its history.

#### Scenario: Long announcement
- **WHEN** an announcement needs more rows than the banner may use
- **THEN** it wraps, the last visible row ends with `…` and the banner is no taller than 5 rows

#### Scenario: Short pane
- **WHEN** the message pane is too short to keep a useful part of the history beside the banner
- **THEN** the banner is shortened or not drawn, and the history is kept

### Requirement: Banner is outside the history
The banner SHALL NOT be part of the message list. It SHALL NOT take the cursor or a selection, `j`, `k`, `gg` and `G` SHALL ignore it, and showing or hiding it SHALL NOT change which message is selected.

#### Scenario: Cursor unchanged
- **WHEN** a message is selected and the user toggles the banner
- **THEN** the same message stays selected

### Requirement: Fresh room info
The client SHALL read a room's info with the user's own token. When the banner is turned on, and when a room is opened while it is on, the client SHALL request the room's current info from the server and show the answer. Until it arrives the banner SHALL show the info loaded with the room list. A failed request SHALL keep what is shown and SHALL NOT show an error.

#### Scenario: Topic changed since startup
- **WHEN** the topic changed on the server after the room list loaded and the user turns the banner on
- **THEN** the banner shows the new topic once the answer arrives

#### Scenario: Request fails
- **WHEN** the info request fails
- **THEN** the banner keeps the info it had and no error is shown

### Requirement: Banner text is plain and private
The three texts SHALL be sanitized like a message body and drawn as plain text: Markdown, links and emoji codes in them SHALL NOT be interpreted. They SHALL NOT be written to logs or formatted into error messages.

#### Scenario: Control characters
- **WHEN** a topic contains control or escape characters
- **THEN** they are removed before drawing

#### Scenario: Markdown stays literal
- **WHEN** an announcement contains `**bold**`
- **THEN** the banner shows the characters as typed
