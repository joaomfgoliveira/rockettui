# Tasks

## 1. The links of a message

- [x] 1.1 Make `markdown::scan_line` keep where each link's text and target are (`Parsed.links`) for `[text](url)`, `<url|text>`, `[](url)` and bare `scheme://` URLs, and give the text with its hidden delimiters taken out. Verify with unit tests for each form, a styled label (`[*docs*](u)` gives `docs`), a link inside emphasis, and text with no link.
- [x] 1.2 Add `ui::links::of_message` (block by block: lines of fenced code skipped, table cells scanned, links in list items, quotes and headings, in order, the same target listed once) and `links::allowed` (`http`, `https`, `mailto`; no space, control, invisible or direction-changing character; at most 2048 bytes; a host for the web schemes). Verify with unit tests for each scenario of the The links of a message and What may be opened requirements, including `javascript:`, `file:`, a line break in a target and a URL in a code span and a fenced block.

## 2. Settings

- [x] 2.1 Add `[open] link` to the settings: parsed and checked like the other keys (non-empty array of strings, no empty program, no NUL), and `OpenSettings::link_command` falling back to `default` and then the platform opener. Verify with settings tests for the program, both fallbacks, the three config errors, and that an attachment still uses its own key.

## 3. Action and key

- [x] 3.1 Add `Action::OpenLink` with the name `open_link`, a help description, and `gx` in Normal mode for every preset. Verify with the keymap tests (default key in every preset, the other `g` bindings unchanged, rebinding to another key, `none` unbinding it) and the test that every action has a description.

## 4. The picker

- [x] 4.1 Add `app::links`: the `LinkPicker` state on `App`, `under_cursor`, `open` (picker, or a notice when there is no link or none can open), `view`, `close_if_stale`, and `key` with the channel picker's keys, wired into the reducer like `channel_picker`. Verify with tests for each scenario of the Open a link and The link picker requirements (one link still shows the picker, choosing the third, `Esc`, other keys do nothing, no link, another pane or Insert mode, a live edit that removes the link) and that the picker's `Debug` prints only the count.

## 5. Opening

- [x] 5.1 Split the spawning of `open_file` so a URL can use it, and add `Effect::OpenUrl`, `Action::LinkOpened` and the fixed-words notices; `Enter` in the picker opens the chosen link with the `link` program. Verify with tests that use a fake program for the arguments (the program, its arguments, then the URL as the last one, nothing through a shell, a URL with `;` and `$(...)` as one argument), a program that does not exist, and that no notice, `Debug` output or log holds a URL (add the cases to the redaction tests).

## 6. Drawing

- [x] 6.1 Add `ui::links`: the popup with one row per link (text, an arrow, the target cut in the middle when it is too long), the selection in the picker style, sanitized text. Verify with render tests at 80x24 and the smallest size (a snapshot), a long target keeping its host and its end, hostile text, and a text that hides its target (`github.com` over another host).
- [x] 6.2 Add the open-link row to the context popup, with the keys bound to `open_link`, only on a message that has a link that may be opened. Verify with the context tests for each scenario of the Open-link action on messages requirement (with a link, without, rebound, unbound).

## 7. Integration

- [ ] 7.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`, and review any changed snapshot. Verify all pass.
- [x] 7.2 Ask the user to try it on the local server: a message with a markdown link, a bare URL, two links, a link in a list and a table cell, a text that hides another host, a `javascript:` link and a URL in a code span, with the program set in `[open]` and with the default. Verify with the user's report of any difference.

## Workflow follow-up

- Update the Features list in the Obsidian vault when the change is archived, adding the open-a-link line.
- Archive the change with `/openspec-archive-change` once the checks pass.
