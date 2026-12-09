## ADDED Requirements

### Requirement: Presence styles apply to message authors too
The `sidebar.presence_online`, `sidebar.presence_away`, `sidebar.presence_busy` and `sidebar.presence_offline` elements and the `presence` and `presence_offline` markers SHALL style the dot after a message author exactly as they style the dot of a direct message in the sidebar. No new key is added.

#### Scenario: Custom colour
- **WHEN** the user sets `[sidebar.presence_busy]` with `fg = "magenta"`
- **THEN** the busy dot is magenta in the sidebar and after a busy author's name

#### Scenario: ASCII markers
- **WHEN** the user sets `presence` to `*` and `presence_offline` to `o`
- **THEN** the dots after authors are `*` and `o`, and the reserved compact column is as wide as the wider of the two
