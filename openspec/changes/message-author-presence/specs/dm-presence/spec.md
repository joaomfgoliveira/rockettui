## MODIFIED Requirements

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

### Requirement: Presence is private
Usernames and their statuses SHALL NOT be written to logs or error text. The requests SHALL be made with the user's own token, and the statuses SHALL be kept in memory only, never saved to disk, and dropped when the connection is lost.

#### Scenario: Debug output
- **WHEN** presence data is formatted for debugging
- **THEN** neither the usernames nor the statuses appear
