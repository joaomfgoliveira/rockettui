# Proposal

## Why

Message text is drawn as plain characters, so `*bold*`, `_italic_`, `` `code` `` and `[text](url)` show up with all their punctuation, while the Rocket.Chat web client shows them styled. Reading a busy channel in rockettui is noisier than in the web client, and a message that relies on formatting reads wrongly.

## What Changes

- Messages draw inline markdown the way the Rocket.Chat web client parses it: bold (`*x*`, `**x**`), italic (`_x_`, `__x__`), strikethrough (`~x~`, `~~x~~`), inline code (`` `x` ``), links (`[text](url)`, `<url|text>`) and bare URLs. The delimiters are hidden; only the style shows.
- Styles nest the way the web client allows (bold inside italic, mentions and emoji inside styled text) and survive wrapping across rows.
- The draft in the input bar is styled as it is typed. Its delimiters are hidden except in the span the cursor is inside, so a span can always be edited.
- The same rendering applies to the main flow, the thread pane and search results. The stored and sent text never changes.
- A Markdown section in the help overlay shows what to type and how it draws, in the real styles, and `:markdown` (alias `:md`) opens help at that section.
- New theme elements for the new styles.
- Out of scope, planned as the follow-up change `message-block-markdown`: lists, quotes, fenced code blocks, tables, headings. Opening a link from the keyboard is also out of scope.

## Capabilities

### New Capabilities
- `message-markdown`: how inline markdown in message text and in the draft is recognised and drawn, following the web client's rules.

### Modified Capabilities
- `theme`: new elements for bold, italic, strikethrough, inline code and links.
- `help`: a Markdown section and the `:markdown` command.

## Impact

- `src/ui/`: a new inline markdown scanner beside `mention.rs`, `wrap.rs` (`body_rows`), `input.rs` (draft rendering and cursor mapping), `messages.rs`, `thread.rs`, `results.rs`.
- `src/config/theme.rs`: new `messages.*` elements.
- `src/app/command.rs`, `src/ui/help.rs`: the command and the help section.
- `ui::mention` and `ui::emoji`: the marker pass is generalised from one open token to a set of open styles.
- No new dependency: the scanner is hand written so it can follow the web client's grammar, not CommonMark.
