# message-block-markdown Specification

## Purpose

Draws the block formats of a message (quotes, lists, headings, rules and fenced code) the way the Rocket.Chat web client reads them, and keeps the text as typed in the draft and in what is sent.

## Requirements

### Requirement: Where a block starts
A line of an ordinary message SHALL be a block line only when its first character starts one of the formats below, and a block SHALL end at the first line that does not continue it or at a blank line. Every other line is a paragraph of its own, as before. Formats are tried in this order: quote, fenced code, rule, table, heading, task, ordered list, unordered list. A format that does not match completely leaves the line as written.

#### Scenario: Plain lines
- **WHEN** a message has two lines of ordinary text
- **THEN** they are drawn as two paragraphs, exactly as before

#### Scenario: Syntax that is not at the line start
- **WHEN** a message says `see - this` or `a > b`
- **THEN** the text is drawn as written

#### Scenario: A blank line ends a list
- **WHEN** a message has two list lines, a blank line and then another list line
- **THEN** the last one starts a new list

#### Scenario: A table
- **WHEN** a message has a header row, a delimiter row and a row of pipes
- **THEN** they are a table, which `message-table-markdown` draws

### Requirement: Quotes
Consecutive lines that start with `>` SHALL be drawn as one quote: the `>` and the spaces or tabs after it are not shown, and every drawn row, including each row a long line wraps to, SHALL start with the quote gutter (`markers.quote`) in the quote style. A line that is only `>` draws no row, as in the web client. A second `>` is text, since quotes do not nest.

#### Scenario: Two quoted lines
- **WHEN** a message says `> first` then `> second`
- **THEN** two rows are drawn, each with the gutter, reading `first` and `second`

#### Scenario: A wrapped quote
- **WHEN** a quoted line is longer than the body width
- **THEN** every row it wraps to starts with the gutter

#### Scenario: Empty quoted line
- **WHEN** a message says `>` between two quoted lines
- **THEN** no row is drawn for it, and the two rows follow each other

#### Scenario: Not nested
- **WHEN** a message says `> > deep`
- **THEN** the row shows one gutter and the text `> deep`

### Requirement: Unordered lists
A line that starts with `-` or `*` and a space or tab, then text, SHALL be drawn as a list item: the bullet (`markers.bullet`) in the list marker style, a space, then the text. A wrapped item SHALL continue under its text, not under its bullet. A line with the marker and no text is left as written, and so is a `*` line whose text holds a `*` that is not part of a bold pair, a code span or an escape, as in the web client.

#### Scenario: Bullets
- **WHEN** a message says `- one` then `* two`
- **THEN** two rows are drawn, each starting with the bullet, reading `one` and `two`

#### Scenario: Hanging indent
- **WHEN** an item is longer than the body width
- **THEN** its second row starts under the first letter of its text

#### Scenario: Marker without text
- **WHEN** a message says `-` alone, or `-x`
- **THEN** it is drawn as written

#### Scenario: A bare star in a star item
- **WHEN** a message says `* a * b`
- **THEN** it is not a list item, and is drawn as a paragraph with ` a ` in bold

#### Scenario: A bold pair in a star item
- **WHEN** a message says `* a *b* c`
- **THEN** it is an item whose text has `b` in bold

### Requirement: Ordered lists
A line that starts with digits, a `.` and a space or tab, then text, SHALL be drawn as an item that keeps the number as typed, followed by `.` and a space, in the list marker style, and a wrapped item continues under its text. The numbers are never renumbered.

#### Scenario: Numbers as typed
- **WHEN** a message says `3. third` then `1. first`
- **THEN** the rows read `3. third` and `1. first`

#### Scenario: Hanging indent
- **WHEN** an item with a two-digit number wraps
- **THEN** its second row starts under the first letter of its text

### Requirement: Task lists
A line that starts with `- [ ]` or `- [x]` (a lowercase x) and a space or tab, then text, SHALL be drawn as an item whose marker is `[ ]` or `[x]` in the list marker style, followed by a space and the text. `[X]` is not a task.

#### Scenario: Open and done
- **WHEN** a message says `- [ ] write` then `- [x] test`
- **THEN** the rows read `[ ] write` and `[x] test`

#### Scenario: Capital X
- **WHEN** a message says `- [X] done`
- **THEN** it is an ordinary item whose text is `[X] done`

### Requirement: Nested lists
A list line indented by spaces or tabs below a list line SHALL be a nested item. Its depth is the number of distinct smaller indents above it in the list, with no limit, and each level SHALL be indented by two more columns. An indented line that is not a list item ends the list and is drawn as written.

#### Scenario: Two levels
- **WHEN** a message says `- a`, `  - b` and `    - c`
- **THEN** `b` is indented two columns more than `a`, and `c` two more than `b`

#### Scenario: Mixed kinds
- **WHEN** a nested line is an ordered or a task item under a `-` item
- **THEN** it is drawn as its own kind, nested

#### Scenario: Indented without a list
- **WHEN** a message's first line is `  - x`
- **THEN** it is drawn as written

### Requirement: Headings
A line that starts with one to four `#`, a space or tab and then text SHALL be drawn as the text in the heading style, without the hashes. Five or more `#`, or no space after them, is text as written.

#### Scenario: Heading
- **WHEN** a message says `## Plan`
- **THEN** the row reads `Plan` in the heading style

#### Scenario: Not a heading
- **WHEN** a message says `##### deep` or `#tag`
- **THEN** it is drawn as written

### Requirement: Horizontal rules
A line of three or more `-` and nothing else, apart from spaces or tabs around them, SHALL be drawn as a line of `─` across the body width in the rule style.

#### Scenario: Rule
- **WHEN** a message says `---`
- **THEN** one row of `─` the width of the body is drawn

#### Scenario: Two hyphens
- **WHEN** a message says `--`
- **THEN** it is drawn as written

### Requirement: Fenced code blocks
A line of three or more backticks, with only an optional language after it (letters, digits, space, `_`, `-` or `.`), then one or more lines, then a line that starts with the same number of backticks, SHALL be drawn as a code block: the body lines exactly as written, in the code block style, without the fences and the language and with no inline style, mention or link. A long line wraps. A fence that is never closed, a block with no body and a fence line with other text are not blocks.

#### Scenario: Code listing
- **WHEN** a message has a fence, the line `let *p = x_y_;` and a closing fence
- **THEN** one row reads `let *p = x_y_;` in the code block style and the fences are not shown

#### Scenario: Language
- **WHEN** the opening fence says `rust`
- **THEN** the word is not shown

#### Scenario: Never closed
- **WHEN** a message has a fence line and no closing one
- **THEN** every line is drawn as an ordinary line, styled as usual

#### Scenario: Longer fence
- **WHEN** a block opens with four backticks and holds a line of three
- **THEN** the line of three is part of the block, and the block ends at four

#### Scenario: Wrapped code
- **WHEN** a code line is longer than the body width
- **THEN** it wraps and every row has the code block style

### Requirement: Inline content in blocks
The text of a quote, list item, task or heading SHALL be drawn with inline markdown, mentions, channel references and emoji as in a paragraph, and a search match in a block SHALL be highlighted as elsewhere. A style that wraps keeps its style on every row.

#### Scenario: Bold in an item
- **WHEN** a message says `- *done* with @bob` and the server lists `bob`
- **THEN** `done` is bold and `@bob` is in the mention style

#### Scenario: Search in a block
- **WHEN** a search matches a word in a quote
- **THEN** the match is drawn in the match style

### Requirement: Where blocks are drawn
Blocks SHALL be drawn in the main flow, the thread pane and the search results, for ordinary messages only; system messages and deleted lines are left as they are. What is stored, sent, edited, searched or copied SHALL NOT change, and the rows a message takes SHALL be the rows drawn.

#### Scenario: In a thread
- **WHEN** a thread reply says `> quoted`
- **THEN** it is drawn with the gutter in the thread pane

#### Scenario: System message
- **WHEN** a system message contains `- x`
- **THEN** it is drawn as written

#### Scenario: Editing
- **WHEN** the user edits a message sent as `- item`
- **THEN** the input holds `- item`

### Requirement: Blocks in the draft
The draft SHALL show block syntax as typed, with no gutter, bullet, background or hidden character, and SHALL style only its inline markdown. The lines of a fenced block in the draft, by the same fence rule as a message, SHALL have no inline style.

#### Scenario: Typing a list
- **WHEN** the user types `- item`
- **THEN** the bar shows `- item`

#### Scenario: Typing a fence
- **WHEN** the draft holds a fence, `*x*` and a closing fence
- **THEN** `*x*` is shown as typed, without style
