# Proposal

## Why

A markdown table in a message still shows as lines of pipes and dashes, while the Rocket.Chat web client draws it as aligned columns with a header, and a terminal can draw it in a box. This is the last of three changes (inline, blocks, tables) and the only block format that is not drawn yet.

## What Changes

- Messages draw a table in a box: a top border, a header row in bold, a line under it, the body rows and a bottom border, with a divider between columns. The alignment of the delimiter row (`:--`, `:-:`, `--:`) is kept. There are no lines between body rows. (The web client has no borders; the box is the author's choice for a terminal.)
- A table is a header row and a delimiter row, then any number of rows, each starting and ending with `|`. A header with no delimiter row, or lines without a leading pipe, stay plain text. A row with more cells than the header loses the extra ones, and one with fewer leaves the rest empty. `\|` is a literal pipe.
- Cells keep inline markdown, mentions and emoji.
- Columns take the width of their content. A table that does not fit the body width shrinks its widest columns first and wraps the text of a cell onto more rows inside its column, header included.
- The draft keeps a table as typed, with only its inline markdown styled.
- Theme elements for the header and for the box lines, and a table example in the help Markdown section.
- Out of scope: tables inside quotes or lists, lines between body rows, and columns stretched to the whole pane.

## Capabilities

### New Capabilities
- `message-table-markdown`: which lines of a message are a table, and how its columns, header and cells are laid out and drawn.

### Modified Capabilities
- `message-block-markdown`: the order in which block formats are tried, which gains tables.
- `theme`: the table header and border elements.
- `help`: the table example.

## Impact

- `src/ui/blocks.rs`: table detection (header, delimiter row, rows) and the splitting of a row into cells.
- `src/ui/wrap.rs`: the layout of a table in `message_block_rows` (box, column widths, alignment, cell wrapping), and the row cache look gains the header and border styles.
- `src/config/theme.rs`: `messages.table_header` and `messages.table_border`.
- `src/app/help.rs`: the table example. The overlay already draws examples through the message layout.
- No new dependency, and no change to the draft's layout code beyond a test.
