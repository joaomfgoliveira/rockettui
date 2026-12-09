## MODIFIED Requirements

### Requirement: Author presence setting
`config.toml` SHALL support `author_presence`, a boolean defaulting to `true`, which turns the presence dots after message authors and in the mention box of people on or off (see `message-author-presence` and `mention-autocomplete`). A value of the wrong type SHALL be a config error that names the key and says a boolean is expected. The setting SHALL NOT affect the dots of the sidebar or the room switcher.

#### Scenario: Default
- **WHEN** `config.toml` has no `author_presence`
- **THEN** message authors and the people in the mention box show dots

#### Scenario: Off
- **WHEN** the user sets `author_presence = false`
- **THEN** message rows and the box of people show no dot and reserve no column

#### Scenario: Wrong type
- **WHEN** the user sets `author_presence = "yes"`
- **THEN** the error screen names `author_presence` and says it must be true or false
