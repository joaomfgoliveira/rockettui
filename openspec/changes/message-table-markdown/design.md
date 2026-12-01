# Design

## Context

See proposal.md for motivation. `blocks::parse` (`ui/blocks.rs`) gives every line of a message a kind, and `message_block_rows` (`ui/wrap.rs`) turns each line into rows through one path with a prefix. A table is the first format that spans several lines and needs a layout across them (column widths depend on every row), so it is the first block the layout reads as a group.

The rules come from the grammar of `@rocket.chat/message-parser` and from the author's web client (compared by hand with a table, uneven rows, an escaped pipe, a table with no delimiter row, and a table too wide for the pane):

- Header row, delimiter row (`|:--|:-:|--:|`, at least one dash per cell), then rows. Every row starts and ends with `|`; `\|` is a literal pipe; cells hold inline markup.
- The column count is the header's: a longer row loses its extra cells, a shorter one leaves them empty.
- A table too wide for the pane wraps the text inside its cells, header included, and a short column stays short.

The web client draws no borders and stretches the columns over the whole pane; both are pixel-layout choices. The author prefers the look of tables in terminal tools (a box), so rockettui draws one, and its columns take the width of their content and only shrink when the table does not fit. The box has a line under the header and none between body rows, the compact of the two box styles shown to the author.

## Goals / Non-Goals

**Goals:**
- Detect a table in the line parser, with the same rule for messages and the draft (the draft only needs to know nothing is hidden).
- A pure column model (natural widths, shrinking, alignment) that is easy to test.
- Cells go through the same inline pipeline as a paragraph.

**Non-Goals:**
- Tables inside quotes or lists, vertical borders, row separators, stretching to the pane, horizontal scrolling.

## Decisions

**1. Detection in `blocks::parse`, with one line of lookahead.** A line starts a table only when it is a closed row (starts with `|`, ends with an unescaped `|`) and the next line is a delimiter row. The delimiter row and every following closed row are table lines; any other line, a blank one included, ends the table. The parser gives the lines `Kind::Table(TableLine::Header | Delimiter(aligns) | Row)` and keeps one line per `BlockLine`, so the rest of the parser is unchanged. A table is tried after the rule and before headings, as in the grammar. Lines inside a fenced block are never tables, because fences are resolved first.

**2. Cells by `blocks::cells`.** A row is split at the pipes that are not escaped, the text of each cell is trimmed and `\|` becomes `|`. The split ignores backticks, so a pipe inside a code span still ends the cell; the web client's behaviour there is an open question below.

**3. The layout groups the lines of a table.** `message_block_rows` collects the consecutive `Table` lines (header, delimiter, rows) and draws them together. It does not put a prefix on them, so the table starts at the body's left edge.

**4. Column model.** The columns are the header's cells; alignments come from the delimiter row by index (left when missing). Each cell goes through the inline pipeline (`scan_line`, mentions, `mark`) so its width is that of the drawn text, delimiters not counted. A column's natural width is its widest cell. The box takes three columns per column (a border, a blank on each side of the cell) and one for the last border, so a table is as wide as its columns plus `3n + 1`. A table that fits is drawn at natural widths. One that does not shrinks its widest column by one, again and again, until it fits or every column is at a floor (the lesser of its natural width and 3). Then each cell is wrapped at its column width with the same wrapper as paragraphs, which breaks a word longer than the column. At the smallest panes a row can still be wider than the body, and is cut at its edge.

**5. Rows.** The box is a top border `┌─┬─┐`, the header rows, a line `├─┼─┤`, the body rows and a bottom border `└─┴─┘`, in `body + messages.table_border`, with a `│` and a blank on each side of every cell. The glyphs are the light box-drawing set, the one the pane borders already use. The header is wrapped like any row and drawn in `body + messages.table_header`. A row takes as many drawn rows as its tallest cell; the other cells are padded with blanks, and cells are aligned to their column (left, centre, right) with blanks, so every drawn row is as wide as the box. Vertical alignment is the top. Each cell is stripped with its own marker state, so a style that wraps keeps its style on both rows.

**6. The cache and the rows.** The row cache key is the drawn text and width, which is all a table's layout depends on besides the theme; `TextLook` gains the header and border styles. A table's rows come from the same function the row model counts, so they agree.

**7. Help.** The Markdown section gets one table example of three typed rows. It draws as five rows (top border, header, the line under it, the row, bottom border), more than it is typed in, so the overlay gives an example as many rows as the larger of the two: the number of drawn rows is counted with the default theme, which does not change it.

## Risks / Trade-offs

- [Many columns on a narrow pane] -> The box takes `3n + 1` columns, so a table of many columns needs a wide pane; the floor of 3 and wrapping keep most tables readable, and at the smallest width a row is cut at the edge. A test at the smallest supported width checks that nothing panics and no row is wider than the body when it can fit.
- [Wide characters in a cell] -> Widths are display widths (`unicode_width`), as everywhere else, and the same wrapper is used.
- [A table is laid out as a whole every time] -> The row cache keeps it, like any other text.
- [A cell that holds a pipe in a code span] -> Split at the pipe for now, see Open Questions.

## Open Questions

Not compared with the author's web client, so these are defaults, kept as they are:

- Whether the web client keeps a pipe inside a code span in one cell (`| `a|b` | c |`). Default: the pipe ends the cell, so the span is split.
- Whether the web client reads a delimiter row with a different number of cells than the header as a table. Default: yes, the header sets the columns (checked in rockettui with fewer cells).
