# Spec Delta

## ADDED Requirements

### Requirement: Notification settings
`config.toml` SHALL support a `[notifications]` table with `enabled` (boolean, default `true`), `events` (a list of `direct`, `mention`, `group_mention`, `thread`, `channel` or `all`, default `["direct", "mention"]`), `body` (`none`, `sender` or `full`, default `sender`) and `when_focused` (boolean, default `false`).

#### Scenario: Defaults
- **WHEN** `config.toml` has no `[notifications]` table
- **THEN** notifications are enabled for direct messages and mentions, with the `sender` body, and are silent for the open room while the terminal has focus

#### Scenario: Every kind
- **WHEN** the user sets `events = ["all"]`
- **THEN** every notification kind is chosen

#### Scenario: Full body
- **WHEN** the user sets `body = "full"`
- **THEN** notifications carry the message text

### Requirement: Invalid notification settings
An unknown kind, an unknown `body` or a value of the wrong type in `[notifications]` SHALL be a config error that names the key and the allowed values. An unknown key inside the table SHALL be tolerated like any unknown key.

#### Scenario: Unknown kind
- **WHEN** the user sets `events = ["direct", "everything"]`
- **THEN** the error screen names `events` and lists the allowed kinds

#### Scenario: Invalid body
- **WHEN** the user sets `body = "text"`
- **THEN** the error screen names `body` and lists `none`, `sender` and `full`
