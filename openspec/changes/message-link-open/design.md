# Design

## Context

See proposal.md for motivation. The pieces this builds on:

- `ui::markdown::scan_line` finds links and hides the target of `[text](url)` and `<url|text>`; a bare URL is styled in place. The scanner knows where the target is but does not keep it.
- `app::channels` (`gc`) is the template for a picker: `App` holds a small state (room, message id, selected row), the list is rebuilt from the held message on every draw, `close_if_stale` closes it, and while it is open the reducer hands it every key. `ui::channels` draws it.
- `open_attachment` (`go`) runs the user's program on a file: `Effect::OpenFile { command, file }` spawns it directly, detached, and reports `Action::AttachmentOpened`; `[open]` in `config.toml` names the programs.
- `blocks::parse` and `blocks::cells` say which lines of a message are code and which are table rows.

## Goals / Non-Goals

**Goals:**
- Show where a link really goes before it opens, and open only the kinds of link that are safe.
- Reuse the picker and the opener patterns, so the new code is small and reads like its neighbours.
- No URL anywhere but the picker on screen.

**Non-Goals:**
- Link previews, copying a link, mouse clicks, the attachment's own address, links in the draft.

## Decisions

**1. The scanner keeps link targets.** `Parsed` gains `links`, each a pair of byte ranges: the text that is shown and the target. For `[text](url)` they are the label and the href, for `<url|text>` the title and the href, for `[](url)` and a bare URL both are the URL. This costs nothing for text without links. The text shown to the user in the picker is the label with its hidden delimiters taken out (`[*docs*](u)` shows `docs`).

**2. `ui::links` finds the links of a message, block by block.** It walks `blocks::parse` the way the layout does: lines of fenced code are skipped, table lines are split with `blocks::cells` and each cell is scanned, any other line is scanned by its content. So the links are exactly the ones that are drawn as links, in order, and a URL in a code span or block is never one, because the scanner does not look inside them. Links with the same target are listed once, the first text winning. Alternative considered: a regex over the whole body. Rejected: it would find URLs in code and miss the hidden targets of markdown links.

**3. One check decides what may open.** `links::allowed(url)` is true for `http`, `https` and `mailto` (scheme compared without case), with no space, control, invisible or direction-changing character (`sanitize`'s set), at most 2048 bytes, and a host after `//` for the web schemes. `of_message` returns only links that pass, so the picker, the context popup and the opener can never disagree. A message whose links all fail says so in the status line, which is how a `javascript:` link is told apart from no link.

**4. The picker is `app::links`, a copy of the channel picker's shape.** State: `LinkPicker { room, id, selected }` on `App`. The links are rebuilt from the held message when drawn and when `Enter` is pressed, so a live edit changes what is shown and what is chosen together. `close_if_stale` closes it when the message has no link left. Keys are the channel picker's: `Esc`, `q` and `<C-c>` close it; `j`, `<C-j>`, `<C-n>` and `Down` move down; `k`, `<C-k>`, `<C-p>` and `Up` move up; `Enter` opens. `Debug` is written by hand and prints only the count.

**5. The popup draws text and target.** `ui::links` draws a bordered panel like the channel picker, one row per link: the text, then the target after an arrow. A target too long for its row is cut in the middle (`https://host.example/…/end`) so the host and the end both stay visible, since the host is what tells a link's real place. Both go through `sanitize_line` before they are measured. The row of the selection takes the existing picker selection style; no new theme element.

**6. Opening reuses the spawn.** `open_file` is split: a function that spawns a program with a list of arguments and the one final argument, detached, watching for an early exit, returns a plain result; `open_file` maps it to `AttachmentOpened`, and the new `open_url` maps it to `Action::LinkOpened(Result<(), OpenError>)`. `Effect::OpenUrl { command, url }` has a hand-written `Debug` that prints neither. `[open] link` is the program; `OpenSettings::link_command` falls back to `default` and then the platform opener, as `command` does for kinds. The status notices are the fixed words of `OpenError`, with no URL.

**7. Key, action and help.** `Action::OpenLink` is `open_link`, described as "open a link of the message under the cursor", bound to `gx` in Normal mode for every preset, as the `g` prefix's next continuation. It is an ordinary action, so it is rebindable and `none` unbinds it, and the help overlay lists it from the live keymap. The context popup shows an "open its link" row when `of_message` is not empty, with the keys bound to `open_link`.

## Risks / Trade-offs

- [A link's target looks like another site (look-alike characters in a host)] -> The picker shows the target as written. Marking or refusing non-ASCII hosts is left for later; see Open Questions.
- [A long target in a narrow popup] -> Cut in the middle, with the host and the end kept.
- [A live edit changes the message under an open picker] -> The list is rebuilt from the message when drawn and when chosen, so what is shown is what opens; the picker closes when no link is left.
- [A URL in a status line or a log] -> Notices use fixed words, `Debug` prints counts, and `redaction` tests cover the new effect, action and picker.
- [The scanner finds a URL where the web client does not, or the reverse] -> Links are the ones drawn as links; the inline change already followed the web client for that.

## Open Questions

- Whether a host with non-ASCII characters (a possible look-alike) should be marked in the picker or shown in its ASCII form. Default: shown as written.
- Whether `tel:` should open. Default: no, as the proposal says.
