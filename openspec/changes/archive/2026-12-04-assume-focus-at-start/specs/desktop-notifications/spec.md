# Spec Delta

## MODIFIED Requirements

### Requirement: Messages the user already sees are silent
A message SHALL NOT raise a notification when the user wrote it, or when it arrives in the open room while the terminal has focus, unless `when_focused` is `true`. The terminal SHALL be assumed to have focus from the start, until it reports that it lost it. A terminal that never reports focus is therefore treated as focused.

#### Scenario: Own message
- **WHEN** a message written by the user arrives through the stream
- **THEN** no notification is raised

#### Scenario: Open room with focus
- **WHEN** a mention arrives in the open room and the terminal has focus
- **THEN** no notification is raised

#### Scenario: Open room without focus
- **WHEN** a mention arrives in the open room and the terminal has lost focus
- **THEN** one notification is raised

#### Scenario: Focus override
- **WHEN** `when_focused = true` and a mention arrives in the open room while the terminal has focus
- **THEN** one notification is raised

#### Scenario: Just started
- **WHEN** the app has just started, the terminal has reported no focus event, and a mention arrives in the open room
- **THEN** no notification is raised

#### Scenario: Focus regained
- **WHEN** the terminal lost focus, then regained it, and a mention arrives in the open room
- **THEN** no notification is raised
