# message-author-presence Specification

## Purpose

Shows whether the author of a message is online, away, busy or offline, as a dot after the author's name in the message history, the thread pane and the results lists, so the user can tell at a glance whether the person who wrote is around to answer.

## Requirements

### Requirement: Presence dot after the author
Each normal message SHALL show a presence dot after its author's name when the author's status is known, in the room pane (compact and two-line layouts), the thread pane and the search, pinned and starred results. The dot SHALL be the one the sidebar uses for the same status: the same markers and the same four styles, hollow for offline.

#### Scenario: Compact layout
- **WHEN** the author of a message in the compact layout is online
- **THEN** the row reads `time author ● text`, the dot in the online style, in a column right after the author column

#### Scenario: Two-line layout
- **WHEN** the author of a message in the two-line layout is busy
- **THEN** the header row reads the author, a space and the dot in the busy style, with the time at the right edge

#### Scenario: Thread and results
- **WHEN** a message is drawn in the thread pane or in a results list
- **THEN** its author has the dot like in the room pane

### Requirement: The dot column is reserved in the compact layout
While author dots are on, every message row of the compact layout SHALL reserve the column of the dot, plus one space, right after the author column, whether or not a dot is shown, so the dots line up and nothing moves when a status arrives or changes. The width SHALL come from the theme's presence markers, as in the sidebar, and SHALL count in the width left for the body.

#### Scenario: Mixed rows
- **WHEN** a compact list has a message whose author's status is known and one whose is not
- **THEN** both bodies start in the same column and the dots, where shown, are in the same column

#### Scenario: Status arrives
- **WHEN** the status of an author arrives while their messages are on screen
- **THEN** the dot appears and no text moves

#### Scenario: Narrow pane
- **WHEN** the compact layout is too narrow to keep the author column
- **THEN** the dot column goes with the author, and the body keeps its minimum width

### Requirement: The two-line layout reserves nothing
In the two-line layout the dot SHALL follow the author in the header and SHALL take room from the gap before the time, so a status that arrives or changes moves no text.

#### Scenario: Status arrives in two-line
- **WHEN** the status of an author arrives in the two-line layout
- **THEN** the dot appears after the name and the time stays at the right edge

### Requirement: Author dots can be turned off
A setting (see `configuration`) SHALL turn the dots after authors, and the dots of the box of people of the mention box (see `mention-autocomplete`), on or off. While it is off, no message and no entry of the box shows a dot and no column is reserved, so every layout is exactly as it was without these dots. The setting SHALL NOT change the dots of the sidebar or the room switcher.

#### Scenario: Off
- **WHEN** author dots are turned off
- **THEN** message rows and the box of people have no dot and no reserved column, and the sidebar dots stay

#### Scenario: On
- **WHEN** author dots are on (the default)
- **THEN** message rows and the box of people draw the dots as described above

### Requirement: Which messages show a dot
Only normal messages with a real author SHALL show a dot. System messages, deleted messages, messages not yet confirmed by the server and a message whose author is not known (the placeholder `unknown`) SHALL show none, and in the compact layout still reserve the column.

#### Scenario: System message
- **WHEN** a system message ("alice joined") is drawn
- **THEN** it has no dot and its text is aligned with the other rows

#### Scenario: Unsent message
- **WHEN** the user's own message is still being sent
- **THEN** it has no dot

### Requirement: Unknown status draws no dot
An author whose status has not been received, or that the server gave none for, SHALL be drawn with no dot and SHALL NOT be shown as offline. An author the server's complete list does not name SHALL be shown offline.

#### Scenario: Before the first answer
- **WHEN** a room is opened before any presence has arrived
- **THEN** no author has a dot and the text is aligned as with dots

#### Scenario: Not listed
- **WHEN** the complete list of present users does not name an author
- **THEN** the author's messages show the offline dot

### Requirement: Live dots in the history
While connected, a status change reported by the server SHALL update the dot of every visible message of that author without any key press, and SHALL NOT change the number of rows or the scroll position.

#### Scenario: Goes away
- **WHEN** the server reports that an author is away
- **THEN** all their visible messages show the away dot at once

### Requirement: Message rows stay private
No username or status SHALL be written to logs or error text by the drawing of the dot.

#### Scenario: Debug output
- **WHEN** the row context or the presence data is formatted for debugging
- **THEN** neither usernames nor statuses appear
