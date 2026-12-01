# Spec Delta

## ADDED Requirements

### Requirement: Open-link action on messages
A message that has a link that may be opened SHALL list opening it in the context popup, with the keys currently bound to `open_link`, among the message's own actions. A message with none SHALL NOT list it, and an action with no key bound SHALL be left out.

#### Scenario: Message with a link
- **WHEN** the cursor is on a message with a link and the user presses `?`
- **THEN** the popup lists opening a link with `gx`

#### Scenario: Message without a link
- **WHEN** the cursor is on a message with no link and the user presses `?`
- **THEN** the popup has no row for opening a link

#### Scenario: Rebound key
- **WHEN** the user binds `"L" = "open_link"` and opens the popup on such a message
- **THEN** the row shows `L`

#### Scenario: Unbound
- **WHEN** the user sets `"gx" = "none"` and opens the popup on such a message
- **THEN** no row for opening a link is shown
