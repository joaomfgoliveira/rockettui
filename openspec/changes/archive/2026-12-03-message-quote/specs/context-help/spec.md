# Spec Delta

## ADDED Requirements

### Requirement: Quote action on messages
A message that can be quoted SHALL list quoting it in the context popup, with the keys currently bound to `quote_message`, among the message's own actions. A system message and a deleted message SHALL NOT list it, and an action with no key bound SHALL be left out.

#### Scenario: Ordinary message
- **WHEN** the cursor is on an ordinary message and the user presses `?`
- **THEN** the popup lists quoting it with `gq`

#### Scenario: System message
- **WHEN** the cursor is on a system message and the user presses `?`
- **THEN** the popup has no row for quoting

#### Scenario: Rebound key
- **WHEN** the user binds `"Q" = "quote_message"` and opens the popup on an ordinary message
- **THEN** the row shows `Q`

#### Scenario: Unbound
- **WHEN** the user sets `"gq" = "none"` and opens the popup on an ordinary message
- **THEN** no row for quoting is shown
