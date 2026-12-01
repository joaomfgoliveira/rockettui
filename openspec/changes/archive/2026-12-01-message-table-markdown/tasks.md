# Tasks

## 1. Table parser (`ui::blocks`)

- [x] 1.1 Add `blocks::cells` (split a closed row at unescaped pipes, trim, `\|` to `|`) and the recognition of a closed row and of a delimiter row with its alignments (`:--`, `:-:`, `--:`, none). Verify with unit tests for the splitting (escaped pipe, empty cells, spaces, a row that is not closed, a trailing escaped pipe) and for delimiter rows that are and are not valid.
- [x] 1.2 Make `blocks::parse` give `Kind::Table` lines (header, delimiter with its alignments, rows) by the rule: a closed row followed by a delimiter row, then closed rows until any other line, tried after the rule and before headings and never inside a fenced block. Verify with tests for the scenarios of the What a table is requirement (no delimiter row, no leading pipe, ends at a blank line, a header and delimiter with no rows) and that other blocks are unchanged.

## 2. Theme

- [x] 2.1 Add the elements `messages.table_header` (bold default) and `messages.table_border` (a default that differs from the body), parsing and the theme tables. Verify with theme tests (defaults, a partial override keeps the rest, an unset theme keeps the defaults) and update the element count test.

## 3. Layout

- [x] 3.1 Add the pure column model in `ui::table`: natural widths from the drawn text of the cells, the `3n + 1` of the box, the shrinking of the widest column to fit with a floor, the alignment padding and the border lines. Verify with unit tests for a table that fits, one that does not, short columns staying short, the floor, wide characters, the three alignments and the three border lines.
- [x] 3.2 Draw tables in `message_block_rows`: group the table lines, run each cell through the inline pipeline and wrap it at its column, the box with its top and bottom borders, the header in the header style, the line under it, extra cells dropped and missing ones empty. Verify with render tests for each scenario of the Box, header and alignment, Cell content and Column widths requirements, including a style cut by a wrap and a table at the smallest width.
- [x] 3.3 Add the header and border styles to the row cache look. Verify with a test per element that changing it changes the rows of a cached table.
- [x] 3.4 Check tables in the main flow, the thread pane and the search results, that system messages and deleted lines are left as written, and that the rows a message takes are the rows drawn. Verify with a render test per surface and the row model agreement test, and update the snapshots that change on purpose.

## 4. Draft

- [x] 4.1 Check the draft shows a table as typed, with only its inline markdown styled. Verify with an input buffer test for typing a header, a delimiter row and a row, and a test that a table inside a fenced block of the draft is not styled.

## 5. Help

- [x] 5.1 Add the table example (three typed rows) to the Markdown section of help, and give an example as many overlay rows as the larger of its typed and drawn rows. Verify with a help render test that it is drawn as a box with a bold header and follows `messages.table_header` and `messages.table_border`, and update the help snapshot.

## 6. Integration

- [x] 6.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`, and review any changed snapshot. Verify all pass.
- [x] 6.2 Ask the user to compare with the web client on the local server: a pipe inside a code span in a cell, a delimiter row with more or fewer cells than the header, an empty header cell, and a table next to a quote or list. Verify with the user's report of any difference.

## Workflow follow-up

- Update the Features list in the Obsidian vault when the change is archived, ticking Tables in messages.
- Archive the change with `/openspec-archive-change` once the checks pass.
