## MODIFIED Requirements

### Requirement: Opening the switcher
`switch_room` SHALL open the room switcher from Normal mode on any pane, and from Insert mode in the input bar. Opening it SHALL NOT change the mode, the focused pane or the open room. The search line SHALL start empty and typing SHALL edit it at once, with no extra key to start typing. It SHALL open even before any room is open. With no joined rooms it SHALL show an empty list.

#### Scenario: Open from the sidebar
- **WHEN** the sidebar is focused in Normal mode and the user presses `Ctrl-k`
- **THEN** the switcher opens, the mode badge still reads Normal and the sidebar cursor has not moved

#### Scenario: Open from the messages pane
- **WHEN** the messages pane is focused and the user presses `Ctrl-k`
- **THEN** the switcher opens and the message cursor has not moved

#### Scenario: Typing starts at once
- **WHEN** the switcher has just opened and the user types `g`
- **THEN** `g` is added to the search line and does not act as a Normal mode key

#### Scenario: Open while typing
- **WHEN** the user is typing in the input bar, presses `Ctrl-k` and chooses another room
- **THEN** that room opens with its input bar focused in Insert mode, and `Esc` goes to its messages

#### Scenario: Close while typing
- **WHEN** the switcher was opened from Insert mode and the user presses `Esc`
- **THEN** it closes and the user is still typing in the same draft
