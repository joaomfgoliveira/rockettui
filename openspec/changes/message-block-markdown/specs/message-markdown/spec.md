# Spec Delta

## MODIFIED Requirements

### Requirement: Fenced blocks are left as written
In the draft, a line of three or more backticks, the lines after it and a closing line that starts with the same number of backticks SHALL be drawn exactly as written, with no style and no hidden delimiter, by the same fence rule as a message (see `message-block-markdown`, which also says how a message draws the block). A fence that is never closed SHALL NOT be a block: its lines are styled as usual. Three backticks around text on one line SHALL NOT be a fence.

#### Scenario: Code listing
- **WHEN** a draft has a fenced block holding `let *p = x_y_;`
- **THEN** that line is drawn as written, and text outside the block is styled as usual

#### Scenario: Never closed
- **WHEN** a draft has a line of three backticks and no later one
- **THEN** the lines after it are styled as usual
