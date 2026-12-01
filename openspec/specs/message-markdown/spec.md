# message-markdown Specification

## Purpose

Draws inline markdown in message text and in the draft the way the Rocket.Chat web client reads it, hiding the delimiters, and leaves the stored and sent text alone.

## Requirements

### Requirement: Emphasis styles
In the body of an ordinary message, `*x*` and `**x**` SHALL be drawn bold, `_x_` and `__x__` italic, and `~x~` and `~~x~~` struck through, without the delimiters. A `*` never makes italic and a `_` never makes bold. Styles apply within one line only.

#### Scenario: Bold
- **WHEN** a message says `this is *important* and **urgent**`
- **THEN** the row reads `this is important and urgent` with both words bold

#### Scenario: Italic
- **WHEN** a message says `_maybe_ or __perhaps__`
- **THEN** both words are drawn italic without underscores

#### Scenario: Strikethrough
- **WHEN** a message says `~old~ ~~older~~`
- **THEN** both words are drawn struck through without tildes

#### Scenario: Not across lines
- **WHEN** a message has `*start` on one line and `end*` on the next
- **THEN** both asterisks are drawn as written

### Requirement: Inline code
Text between a pair of backticks on one line SHALL be drawn in the code style without the backticks, and its content SHALL be taken literally: no style, link, mention or shortcode inside it is applied. Code SHALL NOT contain a backtick.

#### Scenario: Code span
- **WHEN** a message says `run `cargo test` now`
- **THEN** `cargo test` is drawn in the code style and the backticks are not shown

#### Scenario: Literal inside code
- **WHEN** a message says `` `*x* @bob :tada:` ``
- **THEN** the content is drawn exactly as written, in the code style

### Requirement: Fenced blocks are left as written
In the draft, a line of three or more backticks, the lines after it and a closing line that starts with the same number of backticks SHALL be drawn exactly as written, with no style and no hidden delimiter, by the same fence rule as a message (see `message-block-markdown`, which also says how a message draws the block). A fence that is never closed SHALL NOT be a block: its lines are styled as usual. Three backticks around text on one line SHALL NOT be a fence.

#### Scenario: Code listing
- **WHEN** a draft has a fenced block holding `let *p = x_y_;`
- **THEN** that line is drawn as written, and text outside the block is styled as usual

#### Scenario: Never closed
- **WHEN** a draft has a line of three backticks and no later one
- **THEN** the lines after it are styled as usual

### Requirement: Nesting
Bold, italic and strikethrough SHALL nest in each other except a style inside itself, and SHALL contain inline code, links, mentions and emoji. Where styles overlap, a character SHALL show every style that applies to it. A wrapped line SHALL keep its styles on each row.

#### Scenario: Bold and italic
- **WHEN** a message says `*bold _and italic_*`
- **THEN** `bold ` is bold and `and italic` is bold and italic

#### Scenario: Mention in bold
- **WHEN** a message says `*ping @bob*` and the server lists `bob`
- **THEN** `@bob` is drawn bold and in the mention style

#### Scenario: Same style inside itself
- **WHEN** a message says `*a *b* c*`
- **THEN** the result is the one the web client gives for the same text

#### Scenario: Cut by wrapping
- **WHEN** a bold span is longer than one row
- **THEN** every row of it is drawn bold

### Requirement: Delimiters that do not make a style
A delimiter without a closing partner, an empty pair, a pair with only whitespace between, and an underscore directly after a letter or digit SHALL be drawn as written. Emphasis SHALL need no whitespace around its delimiters, so `a*b*c` bolds `b`. A backslash before `*`, `_`, `~`, `` ` ``, `#` or `.` SHALL make that character literal and the backslash is not shown.

#### Scenario: Unclosed
- **WHEN** a message says `*abc`
- **THEN** it is drawn as `*abc`

#### Scenario: Empty
- **WHEN** a message says `**` or `~~`
- **THEN** it is drawn as written

#### Scenario: Snake case
- **WHEN** a message says `use snake_case_name here`
- **THEN** no part of it is italic

#### Scenario: Escaped
- **WHEN** a message says `\*not bold\*`
- **THEN** it is drawn as `*not bold*` with no style

### Requirement: Links
`[text](url)` and `<url|text>` SHALL be drawn as `text` in the link style without the URL, `[](url)` SHALL show the URL, and a bare `scheme://...` URL SHALL be drawn in the link style as written. The text of a markdown link MAY hold bold, italic and strikethrough. A link SHALL NOT be opened or fetched by this behavior, and the URL SHALL NOT be changed.

#### Scenario: Labelled link
- **WHEN** a message says `see [the docs](https://example.com/d)`
- **THEN** the row reads `see the docs` with `the docs` in the link style

#### Scenario: Bare URL
- **WHEN** a message says `https://example.com/x`
- **THEN** the whole URL is drawn in the link style

#### Scenario: Styled label
- **WHEN** a message says `[*docs*](https://example.com)`
- **THEN** `docs` is drawn bold in the link style

#### Scenario: Not a link
- **WHEN** a message says `[text](not a url)`
- **THEN** it is drawn as written

### Requirement: Where markdown is drawn
Markdown SHALL apply to ordinary message text in the main flow, the thread pane and search results. System messages, deleted lines and notice text SHALL be left as they are. Rendering SHALL NOT change what is stored, sent, edited, searched or copied, and the row count a message takes SHALL match the rows drawn.

#### Scenario: In a thread
- **WHEN** a thread reply says `*done*`
- **THEN** it is drawn bold in the thread pane

#### Scenario: System message
- **WHEN** a system message contains `*x*`
- **THEN** it is drawn as written

#### Scenario: Editing a styled message
- **WHEN** the user edits a message sent as `*done*`
- **THEN** the input holds `*done*`

#### Scenario: Search highlight
- **WHEN** a search match falls inside a bold word
- **THEN** the match is drawn in the match style and the rest of the word stays bold

### Requirement: Markdown in the draft
The draft in the input bar SHALL be drawn with the same styles as it will have once sent. The delimiters of a span SHALL be hidden unless the cursor is inside that span or on one of its delimiters, in which case they SHALL be shown. The text of the draft, what is sent, and every editing key SHALL be unaffected.

#### Scenario: Cursor away
- **WHEN** the draft is `say *hi* there` and the cursor is after `there`
- **THEN** the bar shows `say hi there` with `hi` bold

#### Scenario: Cursor inside
- **WHEN** the cursor moves onto `hi`
- **THEN** the bar shows `say *hi* there` with the span still styled

#### Scenario: Deleting a hidden delimiter
- **WHEN** the cursor is just after a hidden closing `*` and the user presses Backspace
- **THEN** the delimiter is shown at that moment and deleted, and the span is no longer bold

#### Scenario: Sent text
- **WHEN** the user sends `say *hi* there`
- **THEN** the server receives exactly `say *hi* there`

### Requirement: Markdown is safe
Message text SHALL NOT be able to forge the client's own markers or styles, and rendering SHALL NOT log message text.

#### Scenario: Forged marker
- **WHEN** a message carries a control or format character the client uses internally
- **THEN** it is removed before drawing and no style appears
