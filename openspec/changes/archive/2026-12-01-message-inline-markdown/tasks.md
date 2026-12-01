# Tasks

## 1. Scanner (`ui::markdown`)

- [x] 1.1 Add `ui::markdown` with `scan(line) -> Parsed` (styled ranges as a style set, plus the delimiter ranges to hide) for bold, italic, strike and inline code. Verify with unit tests for the delimiter forms (`*x*`, `**x**`, `_x_`, `__x__`, `~x~`, `~~x~~`, one backtick pair) and for the span ranges and hidden ranges they give.
- [x] 1.2 Add the edge cases of the web grammar: unclosed, empty and whitespace-only runs are literal, `a*b*c` bolds `b`, `snake_case_name` and `_foo_bar` stay plain, escapes drop the backslash, code content is literal, no style crosses a newline. Verify with a table-driven test whose rows quote the grammar facts in design.md.
- [x] 1.3 Add nesting: bold, italic and strike nest in each other but not in themselves, and hold code, links and emoji. Verify with tests for `*bold _and italic_*`, `*a *b* c*` and `***x***` (record the result found against the local server, see design Open Questions).
- [x] 1.4 Add links: `[text](url)`, `<url|text>`, `[](url)`, href validation, styled labels, bare `scheme://` URLs outside emphasis. Verify with tests for each scenario of the Links requirement, including `[text](not a url)` staying as written.

## 2. Markers and wrapping

- [x] 2.1 Generalise `mention::strip` and the marker set from one open token to an open set of styles, keep markers zero-width and add them to what `sanitize` removes. Verify that the existing mention and sanitize tests pass unchanged and a new test shows a forged marker in server text is removed.
- [x] 2.2 Add `Theme` elements `messages.bold`, `messages.italic`, `messages.strike`, `messages.code`, `messages.link` with defaults, parsing and the theme-element tables. Verify with theme tests (default look, themed override, style combination keeps modifiers and lets an inner `fg` win).
- [x] 2.3 Wire the scanner into `wrap.rs:body_rows` between shortcodes and mentions, and extend `highlight_row` to layer body, markdown styles, mention style and search match in that order. Verify with render tests for bold, a styled span cut across rows, a mention inside bold, a search match inside a bold word, and a system message and deleted line left as written.
- [x] 2.4 Check the row count a message takes equals the rows drawn in the flow, the thread pane and search results. Verify with a test per surface on messages whose delimiters change the wrapping, and update the affected snapshots on purpose.

## 3. Draft

- [x] 3.1 Teach `InputBuffer` units a zero-width hidden unit and draw the draft with the hidden delimiters of every span the cursor is not in or on. Verify with tests for the Cursor away and Cursor inside scenarios, cursor column and `view_top` with hidden delimiters, and wrapped drafts.
- [x] 3.2 Make editing keys honest around hidden delimiters (Backspace after a hidden closing delimiter reveals then deletes it, motions step through them). Verify with tests for the Deleting a hidden delimiter scenario and for word and line motions, and that the sent text is byte for byte the draft.
- [x] 3.3 Style the draft in the input bar, in the main bar and the thread reply bar. Verify with render tests in both bars.

## 4. Help and command

- [x] 4.1 Add the Markdown section to the help overlay, built from the scanner on fixed examples and the live theme. Verify with a help render test that each example shows its style without delimiters and follows a themed `messages.code`.
- [x] 4.2 Add `:markdown` and `:md` to the command table, opening help scrolled to the section, and list them with the other commands. Verify with command tests (open at section, alias, listed in the commands section).

## 5. Integration

- [x] 5.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`, and review any changed snapshot diffs. Verify all pass.
- [x] 5.2 Ask the user to check a few formatted messages against the local Docker Rocket.Chat in kitty (bold, italic, strike, code, links, nesting, a long wrapped span, typing in the draft) and compare with the web client. Verify with the user's report of any difference.

## Workflow follow-up

- Update the Features list in the Obsidian vault when the change is archived (see the project instructions).
- Plan `message-block-markdown` (lists, quotes, fenced blocks, tables, headings) as the next change, and extend the help section there.
- Archive the change with `/openspec-archive-change` once the checks pass.
