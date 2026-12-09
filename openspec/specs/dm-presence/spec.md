# dm-presence Specification

## Purpose

Shows whether the other person in a direct message is online, away, busy or offline, as a dot next to the DM's name in the sidebar, so the user can tell at a glance who is around without leaving the terminal.

## Requirements

### Requirement: Presence dot on direct messages
Each direct message row in the sidebar SHALL show a presence dot before the kind glyph, as in `● @alice`, when the other user's status is known. The dot SHALL be drawn by the client from the status, never taken from the server's text. Rows of other kinds (channels, groups, discussions, teams) SHALL NOT show a dot.

#### Scenario: Online DM
- **WHEN** the other user of a DM is online
- **THEN** the DM row shows the dot in the online style before the kind glyph and the name

#### Scenario: Channel
- **WHEN** a room is a channel, group, discussion or team
- **THEN** its row shows no presence dot

### Requirement: Kind glyphs stay aligned
Every room row in the sidebar and the room switcher, whatever its kind, SHALL reserve the column of the presence dot before its kind glyph, so the glyphs `#`, `&`, `~`, `+` and `@` of the rows of one section start in the same column whether or not a row can show a dot.

#### Scenario: Mixed rows
- **WHEN** a section lists a channel and a DM
- **THEN** their kind glyphs are in the same column and the DM's dot is to the left of its glyph

### Requirement: Four statuses
The dot SHALL distinguish online, away, busy and offline by its style, and offline SHALL also use a hollow dot, so it is told apart without colour. A status the client does not recognise SHALL be treated as unknown, not as offline.

#### Scenario: Away
- **WHEN** the other user is away
- **THEN** the dot is drawn in the away style

#### Scenario: Offline
- **WHEN** the other user is offline
- **THEN** the dot is the hollow one, in the offline style

#### Scenario: New status value
- **WHEN** the server reports a status the client does not know
- **THEN** the row is drawn as if the status were unknown

### Requirement: Unknown status draws no dot
A DM whose status has not been received yet, or that the server gave none for, SHALL be drawn with no dot and SHALL NOT be shown as offline. The space the dot would take SHALL stay reserved (see Kind glyphs stay aligned).

#### Scenario: Before the first answer
- **WHEN** the sidebar is first drawn and no presence has arrived
- **THEN** DM rows show no dot and their glyphs and names line up with every other row

#### Scenario: Status arrives
- **WHEN** the first status for a DM arrives
- **THEN** the dot appears and the glyph and the name do not move

### Requirement: Initial statuses
When the room list is loaded, the client SHALL ask the server for the statuses of its users and keep every status it is given, whether or not the user has a direct message, and SHALL do so again after a reconnect. When the server's answer is complete, a user it does not list SHALL be shown offline. A failed request SHALL show nothing new, SHALL leave known statuses as they are, and SHALL be retried at the next load or reconnect.

#### Scenario: Load
- **WHEN** the room list loads
- **THEN** the statuses are requested, with or without direct messages, and shown when they arrive

#### Scenario: Not listed
- **WHEN** the server's answer is complete and a user is not among the listed ones
- **THEN** that user is shown offline wherever the status is drawn

#### Scenario: Request fails
- **WHEN** the presence request fails
- **THEN** no error is shown and users keep the dots they had

### Requirement: Live updates
While connected, a status change reported by the server for any user SHALL update the dot drawn for that user, in the sidebar and in the message history, without any key press.

#### Scenario: Goes offline
- **WHEN** the server reports that the user of a DM went offline
- **THEN** the dot of that row changes to the offline style

#### Scenario: Stranger
- **WHEN** the server reports a change for a user who has no DM
- **THEN** the status is kept, and shows on that user's messages

### Requirement: Stale statuses after a disconnect
While the connection is down, the client SHALL NOT claim the statuses are current: dots known before the disconnect SHALL be dropped when the connection is lost and fetched again after the reconnect.

#### Scenario: Connection lost
- **WHEN** the connection drops
- **THEN** DM rows show no dots until the reconnect brings fresh statuses

### Requirement: Same row in the room switcher
The room switcher SHALL draw a DM with the same dot as the sidebar.

#### Scenario: Switcher
- **WHEN** the room switcher lists a DM whose user is busy
- **THEN** the entry shows the dot in the busy style

### Requirement: Presence is private
Usernames and their statuses SHALL NOT be written to logs or error text. The requests SHALL be made with the user's own token, and the statuses SHALL be kept in memory only, never saved to disk, and dropped when the connection is lost.

#### Scenario: Debug output
- **WHEN** presence data is formatted for debugging
- **THEN** neither the usernames nor the statuses appear
