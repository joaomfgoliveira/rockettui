# typing-indicators Specification

## Purpose

Lets the user see who is writing in the conversation on screen, and lets others see when the user is writing, the way the web client does.

## Requirements

### Requirement: Others typing are shown
The app SHALL show who is typing in the open room on the bottom border of the messages pane, and who is typing in the open thread on the thread pane's. It SHALL NOT shift any row. The user's own typing SHALL NOT be shown. Names SHALL be sanitized for the terminal.

#### Scenario: One person
- **WHEN** alice starts typing in the open room
- **THEN** the messages pane's bottom border reads `alice is typing...`

#### Scenario: Two people
- **WHEN** alice and bob are typing
- **THEN** it reads `alice, bob are typing...`

#### Scenario: Many people
- **WHEN** three or more people are typing, or the names do not fit the border
- **THEN** it reads `several people are typing...`

#### Scenario: Thread
- **WHEN** alice is typing in the open thread
- **THEN** the thread pane shows it and the messages pane does not

#### Scenario: Another room
- **WHEN** someone types in a room that is not open
- **THEN** nothing is shown, then or when that room is opened later unless they are still typing

### Requirement: A typing notice ends
A person SHALL stop being shown when the server says they stopped, or 15 seconds after the last notice from them.

#### Scenario: Stopped
- **WHEN** a notice arrives with no activity for alice
- **THEN** alice is removed at once

#### Scenario: Silence
- **WHEN** nothing more arrives from alice for 15 seconds
- **THEN** alice is removed without any key press

#### Scenario: Connection lost
- **WHEN** the realtime connection drops
- **THEN** no one is shown as typing

### Requirement: The user's typing is sent
While `send_typing` is on, writing a message or thread reply in the input bar SHALL tell the server the user is typing there, at most once every 5 seconds. Writing an edit of a sent message, a command or a search SHALL send nothing. A notice that cannot be sent SHALL be dropped silently, never queued or retried.

#### Scenario: Typing a message
- **WHEN** the user types in the room's input bar
- **THEN** others see the user typing in that room

#### Scenario: Typing a reply
- **WHEN** the user types in a thread's input bar
- **THEN** others see the user typing in that thread

#### Scenario: Keeps typing
- **WHEN** the user types without pause for 12 seconds
- **THEN** no more than three notices are sent

#### Scenario: Offline
- **WHEN** there is no live connection and the user types
- **THEN** nothing is sent, no error is shown and nothing is sent after reconnecting for that typing

### Requirement: The user's typing stops
After having sent a notice, the app SHALL send a stop when the message is sent, the input becomes empty, the user leaves Insert mode, the typing target changes (another room, or between room and thread), or 15 seconds after the last notice.

#### Scenario: Sent
- **WHEN** the user sends the message
- **THEN** others no longer see the user typing

#### Scenario: Leaving Insert mode with a draft
- **WHEN** the user presses `Esc` with text still in the bar
- **THEN** a stop is sent and the draft is kept

#### Scenario: Switching room
- **WHEN** the user switches room from the input bar while typing
- **THEN** a stop is sent for the old room

#### Scenario: Nothing was sent
- **WHEN** the user enters Insert mode and leaves it without typing
- **THEN** no stop is sent

### Requirement: Sending can be turned off
`config.toml` SHALL support a boolean `send_typing`, default `true`, listed on the settings page and applied without a restart. When `false` the app SHALL send no typing notice and SHALL still show others typing. A value that is not a boolean SHALL be a config error.

#### Scenario: Off
- **WHEN** `send_typing = false` and the user types
- **THEN** nothing is sent

#### Scenario: Off still shows others
- **WHEN** `send_typing = false` and alice is typing
- **THEN** alice is shown

### Requirement: The name sent matches the account
The notice SHALL carry the name the server expects: the user's real name when the server shows real names, the username otherwise. When the app cannot tell which, or does not have that name, it SHALL send nothing.

#### Scenario: Real-name server
- **WHEN** the server shows real names and the user types
- **THEN** others see the user typing under their real name

#### Scenario: Setting unknown
- **WHEN** the server's name setting could not be read
- **THEN** nothing is sent and others typing are still shown
