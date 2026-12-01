# message-table-markdown Specification

## Purpose

Draws markdown tables in messages as aligned columns with a header, the way the Rocket.Chat web client does, and keeps the text as typed in the draft and in what is sent.

## Requirements

### Requirement: What a table is
A table SHALL be a header row, a delimiter row and any number of rows after them, each line starting with `|` and ending with `|`, outside a fenced block. A delimiter row has a cell of dashes (with an optional `:` at either end) for each column. The table SHALL end at the first line that is not such a row. A header with no delimiter row, or a line without its leading pipe, SHALL be drawn as ordinary text.

#### Scenario: A table
- **WHEN** a message says `| a | b |`, `|---|---|` and `| 1 | 2 |`
- **THEN** it is drawn as a boxed table of two columns and one row

#### Scenario: No delimiter row
- **WHEN** a message says `| no | delimiter |` and `| a | b |`
- **THEN** both lines are drawn as written

#### Scenario: No leading pipe
- **WHEN** a message says `a | b |`, `--|--|--` and `x | y | z`
- **THEN** the lines are drawn as written

#### Scenario: Where it ends
- **WHEN** a table is followed by a blank line and then `| x |`
- **THEN** the table ends at the blank line, and `| x |` is ordinary text

### Requirement: Cells
The columns of a table SHALL be the cells of its header. A row with more cells SHALL lose the extra ones, and a row with fewer SHALL leave the rest empty. In a cell, `\|` SHALL be a pipe, and the blanks around the text SHALL not be drawn.

#### Scenario: Extra and missing cells
- **WHEN** the header has three cells, one row has one cell and another has four
- **THEN** the first leaves two cells empty, and the second shows its first three

#### Scenario: Escaped pipe
- **WHEN** a cell says `pipe \| inside`
- **THEN** it is drawn as `pipe | inside` and does not end the cell

### Requirement: Box, header and alignment
A table SHALL be drawn in a box: a top border, the header row, a line under the header, the rows and a bottom border, with a divider between columns and one blank on each side of every cell, and no line between body rows. The box lines SHALL be in the table border style and the header row in the table header style. The delimiter row SHALL set the alignment of each column: `:--` left, `:-:` centered, `--:` right, and no colon left. A cell SHALL be aligned the way its header is.

#### Scenario: Box
- **WHEN** a table of two columns and two rows is drawn
- **THEN** the rows are a top border, the header, a line under it, two rows and a bottom border, each as wide as the others

#### Scenario: Header
- **WHEN** a table is drawn
- **THEN** its header row is bold and its box lines are in the border style

#### Scenario: Alignment
- **WHEN** the delimiter row says `|:--|:-:|--:|`
- **THEN** the first column is left aligned, the second centered and the third right aligned, header included

### Requirement: Cell content
A cell SHALL be drawn with inline markdown, mentions, channel references and emoji as a paragraph is, and a search match in a cell SHALL be highlighted as elsewhere. A cell holds one line of text; blocks are not read inside it.

#### Scenario: Styled cells
- **WHEN** a cell says `*banana*` or `` `cherry` ``
- **THEN** it is drawn bold, or in the code style, without the delimiters

#### Scenario: Mention in a cell
- **WHEN** a cell says `@bob` and the server lists `bob`
- **THEN** it is drawn in the mention style

#### Scenario: Search
- **WHEN** a search matches text in a cell
- **THEN** the match is drawn in the match style

### Requirement: Column widths
A column SHALL be as wide as its widest cell, so a table that fits the body width, with its box, is drawn at its natural width. A table that does not fit SHALL shrink its widest columns first, and the text of a cell SHALL wrap onto more rows inside its column, the header included, with a word longer than its column broken across rows. The cells of a row SHALL start on the same row.

#### Scenario: Fits
- **WHEN** a table is narrower than the body width
- **THEN** each column is as wide as its widest cell, inside the box, and no cell wraps

#### Scenario: Too wide
- **WHEN** a table is wider than the body width
- **THEN** its widest columns are narrowed, long cells wrap onto more rows, and no row is wider than the body

#### Scenario: A short column stays short
- **WHEN** one column holds only short text and another a long sentence, and the table does not fit
- **THEN** the long column gives up the width

### Requirement: Where tables are drawn
Tables SHALL be drawn in the main flow, the thread pane and the search results, for ordinary messages only; system messages and deleted lines are left as they are. What is stored, sent, edited, searched or copied SHALL NOT change, and the rows a message takes SHALL be the rows drawn.

#### Scenario: In a thread
- **WHEN** a thread reply holds a table
- **THEN** it is drawn as a table in the thread pane

#### Scenario: System message
- **WHEN** a system message contains `| a |`, `|---|` and `| 1 |`
- **THEN** it is drawn as written

#### Scenario: Editing
- **WHEN** the user edits a message sent with a table
- **THEN** the input holds the table as typed

### Requirement: Tables in the draft
The draft SHALL show a table as typed, with no box, alignment, header style or hidden character, and SHALL style only its inline markdown.

#### Scenario: Typing a table
- **WHEN** the user types `| a | b |`
- **THEN** the bar shows `| a | b |`
