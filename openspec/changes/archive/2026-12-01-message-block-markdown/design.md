# Design

## Context

See proposal.md for motivation. Today `compute_text_rows` (`ui/wrap.rs`) takes the whole drawn text of a message, scans it for inline markdown and mentions, wraps all of it at once with `textwrap`, and strips the markers row by row. That is right for paragraphs, but a block needs something on every row (a gutter, a hanging indent) and a different style for its text.

The block rules come from the grammar of `@rocket.chat/message-parser` (develop branch, read, not run):

- Blocks are tried in this order: quote, fenced code, rule, heading, task, ordered list, unordered list. A message line that matches none is a paragraph of one line.
- A quote is consecutive `>` lines, one paragraph of inline content each, no nesting. A heading is one to four `#` and a space. A rule is three or more `-` alone on a line.
- Lists keep the typed number, accept `-` and `*`, and nest by leading whitespace with no depth limit in the grammar. A blank line ends a list.
- A fence needs at least one body line and a closing line at the start of a line; a four-backtick fence closes only on four. An unclosed fence does not match and falls to plain text.

Not read: `utils.js` and the renderer, so how the web client draws the nodes (bullet glyph, indent width) is ours to choose.

## Goals / Non-Goals

**Goals:**
- A pure block parser that says, per line of a message, what it is.
- One layout path for every line, so a message of only paragraphs lays out exactly as it does today.
- One fence rule for messages and the draft.
- The row cache stays correct when the new styles or markers change.

**Non-Goals:**
- Tables (`message-table-markdown`), nested quotes, spoilers, KaTeX, big emoji, task toggling.
- Hiding block syntax in the draft.

## Decisions

**1. `ui::blocks`: parse by line, no tree.** `parse(text) -> Vec<BlockLine>` gives each line of the text a kind (`Paragraph`, `Quote`, `Item { marker, depth }`, `Heading`, `Rule`, `Code`, `Fence`) and the byte range of its content (the text after the syntax). Nothing nests except list depth, so a flat list of lines is enough and is easy to test against the spec's scenarios. Alternative considered: a tree like the web client's AST. Rejected: it adds a structure nothing here needs.

**2. One fence rule, in `blocks::fence_roles`.** It says, for each line, whether it opens a fence, is its body, closes it, or is none. An opening line has at least three backticks and only an optional language (letters, digits, space, `_`, `-`, `.`); the first later line made only of the same number of backticks closes it; no closing line, or no body between, makes the line plain. Messages (`parse`) and the draft (`InputBuffer`, instead of its parity count of fence lines) both use it. This also corrects the shipped rule that an unclosed fence runs to the end. Known small mismatch: `draw_shortcodes` still treats an odd number of backticks as code to the end, so a shortcode after an unclosed fence stays text. That is the old behaviour for any lone backtick and is left alone.

**3. One layout path for every line.** For each parsed line, `compute_text_rows` builds a prefix for its first row and a prefix of the same width for the rows after it, wraps the content at `body_width - prefix width`, and puts the prefix in front of each row. A paragraph has an empty prefix, so it goes through the same code as before and its rows must come out identical: this is checked with the existing snapshots and a test that runs plain messages through the old and the new path. Inline markdown, mentions and marker stripping run on each line's content, so a line is complete in itself (markers balance per line, and the open state is reset per line). A side effect: a lone backtick no longer shields a mention on a later line.

**4. Prefixes.**

```
quote      "| " in quote style               every row, wrapped or not
item       indent 2*depth, marker, space    first row; spaces of the same width after
heading    none, text in heading style      hashes hidden
rule       "-" x body width, rule style     one row, no text
code       none, padded to the body width   fences and language not drawn
```

Bullets and the quote gutter come from `markers.bullet` and `markers.quote` (defaults `•` and `│`), so a terminal that draws those wide can change them, as for the other markers. An ordered marker is the typed number and `.`; a task marker is `[ ]` or `[x]` as typed. All of them take `messages.list_marker`. The indent is clamped so the text keeps at least 8 columns on a narrow pane.

**5. Depth by indent stack.** A list line's indent (tabs are already four spaces after `sanitize`) is compared with a stack of the indents seen in the list: indents above it are popped, and a new one is pushed when it is deeper than the top. Depth is the stack size minus one. This gives the web client's "recorded indent" a defined meaning with no depth cap. An indented line below a list that is not an item ends the list and is a paragraph as written.

**6. Code blocks are padded.** Body lines are drawn as written (no inline pass, no mention, no link) in `body + messages.code_block`, wrapped at the body width, and each row is padded with spaces to the body width so a `bg` on the element makes a block, not ragged text. Padding is plain spaces, so the width model is unchanged. Search still highlights inside, as the rows go through `highlight_row`.

**7. The row cache must see the new inputs.** The cache key already holds the drawn text, so what is a block is covered. What the rows embed is the new styles and the two marker strings, so `TextLook` gains `heading`, `quote`, `code_block`, `rule`, `list_marker`, `bullet` and `quote` marker. A test changes each and checks the rows change.

**8. The draft stays as typed.** No parse in the draft except the fence rule, which only keeps fenced lines from being styled. Hiding block syntax would put an invisible `-` under the cursor and bring back the problems the inline change solved for delimiters, for a smaller gain.

**9. Help examples.** The Markdown section gets the block examples. They are drawn by the same `blocks` layout at a fixed width, one typed line per help row, so the fenced example is three typed rows beside one drawn row. `HelpLine::Markdown` carries the example, the typed line index and the drawn row index, and the overlay picks the text.

## Risks / Trade-offs

- [Paragraph messages must not change] -> The path is shared with an empty prefix; check against the snapshots, and a test that compares the rows of a set of plain texts with the rows the old whole-text wrap gave.
- [Per-line processing changes where `textwrap` breaks a line] -> It already wrapped each `\n` line on its own; the tests keep a message with blank lines, leading spaces and a trailing newline.
- [A bullet or the gutter is ambiguous width in some terminals] -> They are marker strings in the theme, width-limited like the others.
- [Big messages] -> One pass over the lines, then cached by the existing row cache.
- [Unclosed-fence rule differs from what shipped] -> It is a MODIFIED requirement of `message-markdown`; the draft and messages now agree.
- [Deep nesting on a narrow pane] -> The indent clamp; a test at the smallest supported width.

## Differences from the web client of the author's server

Compared by hand against the web client of the local server (8.9.1 / 9.0.0), these differ on purpose, because that client is older than the grammar this change follows (`develop`, which gained nested lists recently):

- **Nested lists:** the server's client draws an indented `- child` as plain text; rockettui nests it, as the newer grammar does.
- **Four-backtick fences:** the server's client closes the block on the first three backticks and leaves a stray one as text; rockettui draws a clean block, as the grammar does.

Also seen in the comparison and not copied: the server's client lets a `[...](url)` link label run across lines, which swallowed the lines between a stray `[` and a later link in one test message.

## Open Questions

- Resolved against the user's web client: a `*` item with a bare `*` in its text is not an item (`* a * b` is a paragraph with bold), as the grammar says. `blocks::item_of` rejects it, checking the text with the inline scanner.
- Whether the web client shows the language of a fenced block. Default: not shown. Check against the local server.
