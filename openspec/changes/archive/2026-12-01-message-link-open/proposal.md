# Proposal

## Why

Links in messages are drawn (`message-markdown`) but cannot be opened: `[text](url)` shows only its text, with the URL hidden, and a bare URL is just styled. Reading a channel that is full of links means leaving rockettui to copy them, and a label can hide where a link goes. Opening a link from the keyboard, after seeing its real target, is the missing half.

## What Changes

- A new Normal-mode action `open_link`, bound to `gx` by default and rebindable like every key, acts on the message under the cursor: it lists the message's links in a small picker, and choosing one opens it with the user's own program.
- The links are `[text](url)`, `<url|text>`, bare `scheme://` URLs, and the same inside list items, quotes and table cells. Text in code spans and code blocks stays literal, so nothing in them is offered.
- The picker always shows, even for one link, with each link's text and its real target, because the text can say one thing and the URL another. `j` and `k` choose, `Enter` opens, `Esc` closes.
- Only `http`, `https` and `mailto` links open. A URL with a space or a control character is refused. The target is passed as the last argument to the program, never through a shell, and the program is detached from the terminal.
- A new `link` key in `[open]` names the program, falling back to `default` and then the platform's opener, as for attachments.
- Status messages use fixed words and never hold the URL; the URL appears only in the picker on screen.
- The `?` context popup lists opening a link on a message that has one, and `:help` lists the key from the live keymap.
- Out of scope: link previews, copying a link, opening by mouse, and the attachment's own address (`go` does that).

## Capabilities

### New Capabilities
- `link-open`: which links a message offers, the picker, what may be opened, and how the program is run.

### Modified Capabilities
- `keymap`: the `open_link` action and its default key.
- `configuration`: the `link` key of `[open]`.
- `context-help`: the open-link row of the context popup.

## Impact

- `src/ui/markdown.rs`: the scanner records where each link's target is, not only its text.
- `src/ui/links.rs` (new): the links of a message, block by block, and the scheme check.
- `src/app/`: the picker state and its keys, the action, and the notices.
- `src/effect.rs`, `src/action.rs`: an effect that runs the program on a URL and its result, sharing the spawning code of `open_file`. The new effect and picker print nothing of the URL in `Debug`.
- `src/config/settings.rs`: `[open] link`. `src/input/`: the `open_link` action, its description and `gx`.
- `src/ui/`: the picker popup and the context popup row.
- No new dependency.
