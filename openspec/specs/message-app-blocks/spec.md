# message-app-blocks Specification

## Purpose

Draws the UI Kit blocks an app attached to a message (a Polls app poll first of all) under the message, read-only: text, rules, dim button labels and redrawn vote bars, from the message data the server already sends.

## Requirements

### Requirement: Blocks come from the server's message only
The client SHALL build what it draws for blocks only from the `blocks` the server attaches to a message, in history, thread and realtime messages alike. It SHALL NOT make any request to draw them. A message with no `blocks`, an empty list or a list with nothing the client can draw SHALL look exactly as before.

#### Scenario: Plain message
- **WHEN** a message has no `blocks`
- **THEN** it is drawn as before

#### Scenario: Unreadable blocks
- **WHEN** `blocks` is not a list, or an entry is not an object with a known `type`
- **THEN** that part is skipped and the rest of the message is drawn

### Requirement: Which blocks are drawn
The client SHALL draw `section`, `context` and `divider` blocks, and SHALL skip every other block type. A section draws its text and, when it has `fields`, each field's text. A context block draws the text of its text elements on one line each. A divider draws a rule across the body width. Text objects of type `plain_text` and `mrkdwn` SHALL be read; the text SHALL pass through the same sanitising as message text and SHALL NOT be logged or formatted.

#### Scenario: Poll question and option
- **WHEN** a poll message has a section with the question, a divider, and an option section followed by a context block with its vote bar
- **THEN** the question, a rule, the option text and the context text are drawn in that order under the message

#### Scenario: Unknown block type
- **WHEN** a message has an `image` or `input` block
- **THEN** that block draws nothing and the others still draw

### Requirement: Inline markdown in block text
The text of a block SHALL be drawn with the inline markdown of message text (`message-markdown`): code spans, bold, italic and strike are styled and their delimiters are not shown. A code span's backticks SHALL NOT be drawn.

#### Scenario: Code span
- **WHEN** a line reads `` `ls -la` runs it ``
- **THEN** the row shows `ls -la runs it` with the code in the code style

#### Scenario: Italic note
- **WHEN** a context line reads `_The poll has finished_`
- **THEN** the row shows the text in italics without the underscores

### Requirement: Vote bars are redrawn
A context line that starts with a code span of only `█` and spaces followed by text (a poll's vote bar and its numbers) SHALL be drawn as a bar: filled cells in `messages.poll_bar`, empty cells as `░` in `messages.poll_bar_empty`, one space, then the text. Any other line is not a bar.

#### Scenario: A bar
- **WHEN** a context line reads `` `██      ` 25.00% (2) ``
- **THEN** the row shows two filled cells, six empty cells, a space and `25.00% (2)`

#### Scenario: No votes
- **WHEN** the bar has no `█`
- **THEN** every cell is empty

#### Scenario: Scaled to the room
- **WHEN** the app's bar is wider than the row can hold next to the numbers
- **THEN** the bar is scaled down in proportion and a bar with any filled cell keeps at least one

#### Scenario: Not enough room
- **WHEN** the row is too narrow for four cells next to the numbers
- **THEN** the line is drawn as ordinary text, without backticks

### Requirement: No duplicate of the message text
When the first drawn block is a section whose text equals the message text, the client SHALL NOT draw that section again.

#### Scenario: Poll question is also the message text
- **WHEN** the message text is `Lunch?` and the first section reads `Lunch?`
- **THEN** `Lunch?` is drawn once

### Requirement: Interactive elements are shown, not usable
A section accessory or context element that is a `button` or an `overflow` menu SHALL be drawn as a dim label with the element's text, and a menu as a fixed mark. Drawing SHALL NOT take a key or send anything; a button, or an option of a menu, can be pressed only through `app_action` (`message-app-actions`). Pressing a key that would otherwise act on the message SHALL behave as before.

#### Scenario: Vote button
- **WHEN** an option section has a `vote` button
- **THEN** the option row shows the button label dimmed, and only `app_action` can send it

#### Scenario: Overflow menu
- **WHEN** a section has an overflow menu
- **THEN** its mark is drawn and only `app_action` can choose one of its options

### Requirement: Blocks follow the message
The drawn blocks SHALL always reflect the latest `blocks` of the message: a realtime update that replaces the message replaces them, and a message that arrives without `blocks` loses them. A system message or a deleted line SHALL draw none.

#### Scenario: A vote arrives
- **WHEN** the server updates a poll message with new vote counts
- **THEN** the counts on screen change without a reload

### Requirement: Bounded and safe
The client SHALL draw at most 40 block rows per message and SHALL say how many it left out. Each text SHALL be wrapped to the body width, and control and private-use characters SHALL be stripped as in message text.

#### Scenario: A huge poll
- **WHEN** a message has 100 option blocks
- **THEN** 40 rows are drawn followed by a line saying how many were left out
