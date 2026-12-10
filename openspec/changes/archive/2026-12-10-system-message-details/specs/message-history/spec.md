## ADDED Requirements

### Requirement: System messages show what changed
A system message for a changed room topic, announcement, description, name or privacy SHALL show the new value on its one-liner, flattened to a single line. When the new value is empty, a topic, announcement or description change SHALL read as cleared. A changed room avatar SHALL read as its own line. This SHALL hold for fetched pages and live messages alike.

#### Scenario: Topic changed
- **WHEN** a user changes a room's topic to "Sprint 12"
- **THEN** the row reads `* changed the topic to: Sprint 12` under that user

#### Scenario: Announcement cleared
- **WHEN** the new announcement is empty
- **THEN** the row reads `* cleared the announcement`

#### Scenario: Multi-line description
- **WHEN** the new description spans several lines
- **THEN** the row shows them joined by single spaces

#### Scenario: Room renamed
- **WHEN** a user renames the room to "dev-talk"
- **THEN** the row reads `* renamed the room to dev-talk`

#### Scenario: Other system messages
- **WHEN** a system message is of a type with no new value to show
- **THEN** it keeps its existing one-liner
