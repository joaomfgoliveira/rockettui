# Tasks

## 1. Block parser (`ui::blocks`)

- [x] 1.1 Add `ui::blocks::fence_roles`: for each line, opens, body, closes or none, by the strict rule (three or more backticks, language characters only, at least one body line, closed by a line of the same number of backticks, no closing line means no fence, three backticks around text on one line is no fence). Verify with unit tests for each scenario of the Fenced code blocks requirement, including the four-backtick block holding a line of three.
- [x] 1.2 Add `blocks::parse(text) -> Vec<BlockLine>` with kinds paragraph, quote, item (bullet, ordered, task), heading, rule, code and fence, in the web client's precedence, with the content byte range of each line. Verify with a table-driven test over the scenarios of the Where a block starts, Quotes, Unordered lists, Ordered lists, Task lists, Headings and Horizontal rules requirements (including `-x`, `-` alone, `[X]`, `#####`, `#tag`, `--`, `> > x`).
- [x] 1.3 Add list depth by indent stack (tabs are four spaces), no depth limit, an indented non-item ending the list and an indented first line being a paragraph. Verify with tests for the Nested lists scenarios, a blank line ending a list and indents that fall between two levels.

## 2. Theme

- [x] 2.1 Add the elements `messages.heading`, `.quote`, `.code_block`, `.rule` and `.list_marker` and the marker strings `bullet` (default `•`) and `quote` (default `│`) with defaults, parsing and the width and sanitize checks of the other markers. Verify with theme tests (defaults differ from the body, partial override keeps the rest, a marker over 4 columns is an error) and update the element count test.

## 3. Layout

- [x] 3.1 Rework `compute_text_rows` to run each parsed line through one path: prefix for the first row and a same-width prefix after it, content wrapped at the body width minus the prefix, inline markdown and mentions per line, open state reset per line. Verify that a set of plain-text messages (blank lines, leading spaces, a trailing newline, long lines, mentions, a lone backtick) gives the rows the old whole-text wrap gave, and that every existing snapshot passes unchanged.
- [x] 3.2 Draw quotes (gutter on every wrapped row, empty `>` row), unordered, ordered and task items (marker in the list marker style, hanging indent, two columns per level, indent clamped on a narrow pane), headings and rules. Verify with render tests for each scenario of those requirements and for a deeply nested list at the smallest supported width.
- [x] 3.3 Draw fenced code blocks: body as written with no inline pass, mention or link, in the code block style, wrapped and padded to the body width, fences and language not drawn, an unclosed fence as ordinary lines. Verify with render tests for the Fenced code blocks scenarios and for a search match inside a code block.
- [x] 3.4 Add the new styles and the two marker strings to the row cache look (`TextLook`). Verify with a test per element and per marker that changing it changes a cached message's rows.
- [x] 3.5 Check blocks in the main flow, the thread pane and the search results, that system messages and deleted lines are left as written, that an edited message still gets its mark, and that the rows a message takes are the rows drawn. Verify with a render test per surface and the row model agreement test, and update the snapshots that change on purpose.

## 4. Draft

- [x] 4.1 Make the draft's fence tracking use `fence_roles` in place of its parity count, and have `markdown::scan` use the same rule. Verify with input buffer tests for a closed fence (lines as typed), an unclosed fence (lines styled as usual) and typing `- item` (shown as typed), and update the fenced scenario tests of `message-markdown`.

## 5. Help

- [x] 5.1 Add the block examples to the Markdown section of help, drawn by the block layout at a fixed width, one typed line per row (the fenced example takes three). Verify with help render tests that each example is drawn as a message draws it and follows `bullet` and the theme, and update the help snapshot.

## 6. Integration

- [x] 6.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`, and review any changed snapshot. Verify all pass.
- [x] 6.2 Ask the user to compare a few messages with the web client on the local Docker Rocket.Chat: a quote, bullet, ordered (typed numbers) and task lists, a nested list, a heading, a rule, a fenced block with and without a language, an unclosed fence, and a `*` item holding a lone `*`. Verify with the user's report of any difference.

## Workflow follow-up

- Update the Features list in the Obsidian vault when the change is archived, replacing the Block markdown line.
- Plan `message-table-markdown` next.
- Archive the change with `/openspec-archive-change` once the checks pass.
