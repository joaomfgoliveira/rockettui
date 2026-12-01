# Design

## Context

See proposal.md for motivation. Today a message body goes `sanitize` -> `emoji::draw_shortcodes` -> `mention::mark` -> `wrap_clean`, and each wrapped row goes through `mention::strip` (clean row plus byte ranges, with one open token carried to the next row), `highlight_row` (search match, then mention style) and `emoji::expand` (`wrap.rs:body_rows`). Mentions travel through wrapping as zero-width marker characters that `sanitize` removes from server text. The draft in `input.rs` uses the same `strip` on `InputBuffer::drawn_rows`, and its cursor and `view_top` math works on width "units" (`app/input_buf.rs`), not on bytes.

The web client's rules were read from the `grammar.pegjs` of `@rocket.chat/message-parser` (develop branch). The facts the design relies on:

- Inline styles are per line; none spans a newline.
- Bold is `*x*` or `**x**`, italic `_x_` or `__x__`, strike `~x~` or `~~x~~`. Inline code is one backtick pair, content literal, no backtick inside.
- No whitespace rule at the edges, so `a*b*c` bolds `b`. Underscore after a letter or digit stays plain (`snake_case_name`); `_foo_bar` is plain.
- Bold, italic and strike nest in each other but never in themselves; they may hold code, links, mentions and emoji. Unclosed, empty and whitespace-only delimiter runs are literal. `\*`, `\_`, `\~`, `` \` ``, `\#`, `\.` are escapes.
- `[text](url)` needs a href with `scheme://`, a dotted host, `mailto:`-style scheme or `+digits`; no whitespace in it. `<url|text>` has a plain-text title. The label may hold bold, italic and strike. A bare URL is not autolinked inside emphasis.

Not read: the parser's `utils.js` (link sanitizing, custom domains).

## Goals / Non-Goals

**Goals:**
- One inline scanner that gives, for a line of text, styled ranges and the delimiter ranges to hide, following the rules above.
- Styles that survive wrapping and compose (bold plus italic plus mention plus search match).
- A draft that shows styled text with delimiters hidden away from the cursor, without breaking cursor movement, wrapping or editing keys.

**Non-Goals:**
- Block markdown (lists, quotes, fenced blocks, tables, headings), planned as `message-block-markdown`.
- Opening or fetching links, previews, spoilers, KaTeX, timestamps.
- Any change to stored or sent text.

## Decisions

**1. Hand-written scanner, not a markdown crate.** The web client's dialect differs from CommonMark (`*x*` is bold, `_` mid-word is plain, no flanking rules), and the scanner has to produce byte ranges for the existing pipeline. `pulldown-cmark` would give different results for real messages and events instead of ranges. The cost is that the edge cases are ours to test; the grammar facts above become the test table. Alternative considered: a PEG library running the web grammar itself. Rejected as heavy and as less educational for this project.

**2. Scanner works on one line and returns spans, not markers, for the draft; messages use markers.** A new module `ui::markdown` has `scan(line) -> Parsed { styles: Vec<(Range, StyleSet)>, hidden: Vec<Range> }`: `hidden` are the delimiter bytes, `styles` carry a small bit set (bold, italic, strike, code, link). For messages the scan runs before wrapping, hidden ranges are removed and the remaining text is wrapped with zero-width start and end markers around each styled range, exactly as `mention::mark` does. So text measured is text drawn, and a span cut by a wrap is a range in both rows. Alternative considered: wrap first, scan each row. Rejected, because a style cut across a row would lose its opening delimiter.

**3. Generalise `mention::strip` from one open token to an open set.** Today `strip` carries `Option<Kind>`. It becomes a small stack (or bit set plus the mention kind) of open styles, since bold, italic and a mention can all be open at a row boundary. `Kind` for mentions stays as it is. The marker set grows by a start/end pair per style, all zero-width format characters, all removed from server text by `sanitize` so a server cannot forge one. Alternative considered: a second marker pass beside mentions. Rejected, since two independent open states over one wrapped row would disagree at a cut.

**4. Order of passes.** `sanitize` -> shortcodes -> `markdown` (hides delimiters, adds style markers) -> `mention::mark` on the visible text. Inline code is scanned first so a backtick span shields everything inside it (mention scan already skips backticks; with the delimiters hidden that rule must read the code style, not the characters). Escapes remove the backslash. Mentions inside a styled span get both styles: `highlight_row` patches body, then markdown styles, then the mention style, then the search match, so the order of precedence is deliberate and tested.

**5. Style composition.** Per theme, each markdown element is a `Style`. A character's style is `body.patch(bold).patch(italic)...` in a fixed order (bold, italic, strike, code, link), so modifiers add up and an inner `fg` or `bg` wins. Defaults: modifiers for bold, italic and crossed-out, a color for code, underline plus a color for links. New elements are `messages.bold`, `messages.italic`, `messages.strike`, `messages.code`, `messages.link`; names are user-facing vocabulary from the start.

**6. Links: drawn, not opened.** `[text](url)` shows `text`; `[](url)` shows the URL; `<url|text>` shows `text`. A bare URL is styled only when it contains `://`. This deliberately differs from the web client, whose autolink also matches `file.txt` and `node.js`, because here a false positive would only restyle ordinary words and the benefit is nil. The href check follows the web client (scheme with `//`, dotted host or `localhost`, `mailto:`-style, `+digits`, no whitespace). Links inside bold, italic or strike are honoured; bare URLs inside them are not, as in the web client.

**5b. Draft: hide away from the cursor.** The draft needs three things the message path does not: the cursor, editing keys and the width model. Approach: `InputBuffer` keeps the raw text and the cursor as today. For drawing, the scanner runs per draft line and the hidden ranges of every span the cursor is not inside (cursor offset in `[span start, span end]`, delimiters included) are dropped from the drawn row. The units model (`units_of`) learns a "hidden" zero-width unit for the hidden bytes, so `width_before`, `col_at_display`, wrapping and `view_top` already treat them as zero columns without a second code path, the way custom emoji cells are handled. Cursor movement stays over the raw text; when it steps onto a span its delimiters appear, and the draw is recomputed each frame from the cursor, so Backspace after a hidden closing `*` first reveals it (the cursor is on its delimiter) and then deletes it. Alternatives considered: keep delimiters visible in the draft (simple, but the user asked for the styled look), or edit a separate rendered buffer (two sources of truth, rejected).

**7. Help section and command.** The Markdown section is built into the help overlay from the live theme, using the same scanner on fixed example strings so the examples cannot drift from the behaviour. `:markdown` and `:md` are registered in `command.rs` and open help with a scroll target for that section. The command table lists it, so the existing commands section picks it up.

## Risks / Trade-offs

- [Edge cases of the web grammar are many] -> Build a table-driven test from the grammar facts listed in Context (adjacent letters, `snake_case`, unclosed, empty, escapes, nesting, links) and check suspicious cases against the local Docker Rocket.Chat, run by the user.
- [Generalising `strip` touches mentions, emoji and the draft] -> Keep the mention tests as they are and make them pass unchanged before adding styles; snapshots in `ui/snapshots` guard the layout.
- [Hidden delimiters change what a row measures] -> The scan happens before wrapping and the draft's hidden units are zero width, so the row count and the cursor column come from one model. Add a test per surface (flow, thread, results, draft) that rows drawn equal rows counted.
- [Cursor reveal flicker: typing `*` then text then the closing `*`] -> The span only exists once closed, and while the cursor is on or in it the delimiters show, so typing never hides what the user is typing.
- [Performance on very long messages] -> One linear pass per line, no allocation when a line has no delimiter character (same shortcut as `mention::tokens_in`).
- [Link text hides the real URL, so a label can mislead] -> Accepted for parity with the web client. Nothing is opened. A later change that opens links should show the target first.
- [`utils.js` link handling was not read] -> No effect while links are not opened; revisit when they are.

## Open Questions

- Whether `***x***` should be bold plus italic as the web client most likely renders it. Verify against the local server before fixing the spec scenario text.
- Whether a multi-line draft needs fenced-block awareness for the cursor reveal. It does not for inline styles, but the block change will have to revisit it.
