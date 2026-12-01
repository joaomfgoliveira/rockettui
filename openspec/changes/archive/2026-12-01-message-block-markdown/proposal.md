# Proposal

## Why

Inline markdown is drawn like the web client (`message-markdown`), but the block formats are not: a `- item` list, a `> quote`, a `# heading` and a fenced code block still show their syntax as plain text, and a wrapped list item does not line up under its text. A message that relies on them reads wrongly next to the web client. This is the second of three changes (inline, blocks, tables).

## What Changes

- Messages draw the block formats the web client reads, following its grammar: quotes (`>`), unordered lists (`-`, `*`), ordered lists (`1.`), task lists (`- [ ]`, `- [x]`), headings (`#` to `####`), horizontal rules (`---`) and fenced code blocks.
- Lists nest by indent, and a wrapped item hangs under its text. A quote has a gutter on every wrapped row. A fenced block is drawn as written on its own background, without its fences.
- Each block line keeps inline markdown, mentions and emoji, except fenced code, which is literal.
- **Fix of a shipped rule:** a fence that is never closed is plain text, as in the web client, not a block that runs to the end of the message (`message-markdown` said otherwise).
- The draft keeps block syntax as typed and styles only inline markdown, so what is being written is never hidden.
- New theme elements for headings, quotes, code blocks, rules and list markers, and two new marker strings (bullet, quote gutter).
- The help Markdown section shows the block formats too.
- Out of scope: tables (the next change, `message-table-markdown`), nested quotes (the web client has none), spoilers, KaTeX, big emoji, and toggling a task from the keyboard.

## Capabilities

### New Capabilities
- `message-block-markdown`: which lines of a message are blocks, how each is laid out and drawn, and what stays as typed.

### Modified Capabilities
- `message-markdown`: the rule for a fence that is never closed, and the fence rule for the draft.
- `theme`: block elements and the bullet and quote markers.
- `help`: the block examples in the Markdown section.

## Impact

- `src/ui/`: a block parser beside `markdown.rs`, and a per-line layout in `wrap.rs` (`compute_text_rows`) that gives each block line its prefix and hanging indent before wrapping.
- `src/ui/wrap.rs`: the row cache key must cover the new theme styles and markers, or a theme change would show stale rows.
- `src/app/input_buf.rs`: the draft's fence tracking moves to the same strict fence rule as messages.
- `src/config/theme.rs`: new `messages.*` elements and `markers.bullet`, `markers.quote`.
- `src/app/help.rs`, `src/ui/help.rs`: block examples.
- No new dependency.
