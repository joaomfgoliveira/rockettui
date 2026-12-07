# Spec Delta

## ADDED Requirements

### Requirement: Presence elements
`theme.toml` SHALL offer the elements `[sidebar.presence_online]`, `[sidebar.presence_away]`, `[sidebar.presence_busy]` and `[sidebar.presence_offline]`, each with optional `fg`, `bg` and `modifiers`, for the presence dot of a direct message. Their built-in defaults SHALL be green, yellow, red and dim, so the four statuses are told apart without any configuration.

#### Scenario: Defaults
- **WHEN** `theme.toml` sets none of them
- **THEN** the dot is green for online, yellow for away, red for busy and dim for offline

#### Scenario: Custom color
- **WHEN** the user sets `[sidebar.presence_online]` with `fg = "cyan"`
- **THEN** the online dot is drawn in cyan

#### Scenario: Invalid color
- **WHEN** `fg` of a presence element is not a valid color
- **THEN** the error screen reports the element and the value

### Requirement: Presence marker
`theme.toml` SHALL offer the marker strings `presence`, defaulting to `●`, for the dot of a direct message whose user is online, away or busy, and `presence_offline`, defaulting to `○`, for an offline user. They SHALL follow the rules of the other markers: rejected when sanitizing would change them, and at most 4 columns wide. The status SHALL also be told by the element's style, so ASCII markers such as `*` and `o` still work.

#### Scenario: Default
- **WHEN** `theme.toml` has no `presence` marker
- **THEN** the dot is `●`

#### Scenario: Hollow offline default
- **WHEN** `theme.toml` has no `presence_offline` marker
- **THEN** an offline user's dot is `○`

#### Scenario: ASCII fallback
- **WHEN** the user sets `presence` to `*` and `presence_offline` to `o`
- **THEN** DM rows show `*` in the status's style, and `o` for an offline user

#### Scenario: Wide marker
- **WHEN** the `presence` or `presence_offline` marker is wider than 4 columns
- **THEN** the config error screen reports it
