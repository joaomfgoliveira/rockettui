# Spec Delta

## Purpose

Shows whether the other person in a direct message is online, away, busy or offline, as a dot next to the DM's name in the sidebar, so the user can tell at a glance who is around without leaving the terminal.

## ADDED Requirements

### Requirement: Presence dot on direct messages
Each direct message row in the sidebar SHALL show a presence dot between the kind glyph and the name when the other user's status is known. The dot SHALL be drawn by the client from the status, never taken from the server's text. Rows of other kinds (channels, groups, discussions, teams) SHALL NOT show a dot.

#### Scenario: Online DM
- **WHEN** the other user of a DM is online
- **THEN** the DM row shows the dot in the online style before the name

#### Scenario: Channel
- **WHEN** a room is a channel, group, discussion or team
- **THEN** its row shows no presence dot

### Requirement: Four statuses
The dot SHALL distinguish online, away, busy and offline. A status the client does not recognise SHALL be treated as unknown, not as offline.

#### Scenario: Away
- **WHEN** the other user is away
- **THEN** the dot is drawn in the away style

#### Scenario: New status value
- **WHEN** the server reports a status the client does not know
- **THEN** the row is drawn as if the status were unknown

### Requirement: Unknown status draws no dot
A DM whose status has not been received yet, or that the server gave none for, SHALL be drawn with no dot and SHALL NOT be shown as offline. The space the dot would take SHALL stay reserved, so names stay aligned across DM rows whatever their status.

#### Scenario: Before the first answer
- **WHEN** the sidebar is first drawn and no presence has arrived
- **THEN** DM rows show no dot and their names line up with the rows that have one

#### Scenario: Status arrives
- **WHEN** the first status for a DM arrives
- **THEN** the dot appears and the name does not move

### Requirement: Initial statuses
When the room list is loaded, the client SHALL ask the server for the status of the users of the listed DMs, and SHALL do so again after a reconnect. A failed request SHALL show nothing, SHALL leave known statuses as they are, and SHALL be retried at the next load or reconnect.

#### Scenario: Load
- **WHEN** the room list loads with DMs
- **THEN** the statuses of those users are requested and shown when they arrive

#### Scenario: Request fails
- **WHEN** the presence request fails
- **THEN** no error is shown and DMs keep the dots they had

### Requirement: Live updates
While connected, a status change reported by the server for the user of a DM SHALL update that row's dot without any key press. A change for a user who is in no DM SHALL be ignored.

#### Scenario: Goes offline
- **WHEN** the server reports that the user of a DM went offline
- **THEN** the dot of that row changes to the offline style

#### Scenario: Stranger
- **WHEN** the server reports a change for a user who has no DM
- **THEN** nothing changes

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
Usernames and their statuses SHALL NOT be written to logs or error text. The requests SHALL be made with the user's own token and only for the users of the listed DMs.

#### Scenario: Debug output
- **WHEN** presence data is formatted for debugging
- **THEN** neither the usernames nor the statuses appear
