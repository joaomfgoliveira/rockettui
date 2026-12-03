# Tasks

## 1. Confirm what the client may do

- [x] 1.1 Add a probe line that asks `Site_Url` as the dev user (public settings, no admin), run by the user: `python3 -I dev/probe_quote.py` prints `usable=yes/no` and whether the host matches. Verify: the answer is in `design.md` decision 2; if a normal user cannot read it, record the config fallback there before going on.
- [x] 1.2 Skipped by the user's decision: the 9.0.0 run was not made, so the quote link is measured on 8.9.1 only. If 9.0.0 or the company server behaves differently, the first sign is a quoting message drawn with a stray blank link; rerun `RT_PROJECT=rockettui-dev9 python3 -I dev/probe_quote.py` and compare the Q9 lines.

## 2. Read side

- [x] 2.1 Add `message_link`, `author_name` and `text` to `WireAttach` and a `Quote` type on `Message` whose `Debug` prints only lengths; map it only when the link and the text are both present (`src/api/wire.rs`, `src/api/map.rs`, `src/data/mod.rs`). Verify: map tests for a full quote, an attachment without text, a message without attachments, and a `Debug` test showing no author, text or link.
- [x] 2.2 Take the message's own quote link and the space after it off the front of `body` when it matches the quote, so the body and the link list never show it (`src/api/map.rs`). Verify: map tests for a matching link, a different leading link, a quote-less message and a second link in the text.
- [x] 2.3 Draw the quote rows above the body in the compact and two-line layouts, with the block-markdown quote style, wrapped and cut at three rows with `...`, counted in the message height (`src/ui/messages.rs`, `src/ui/thread.rs`). Verify: render snapshot tests for both layouts, a long quote, the thread pane, a message without a quote unchanged, and cursor highlight and scrolling with quote rows.

## 3. Actions and keys

- [x] 3.1 Add the `quote_message` and `cancel_quote` actions with defaults `gq` (Normal) and `<C-q>` (Insert) in every preset, with help descriptions (`src/action.rs`, `src/config/keymap.rs`, `src/app/help.rs`). Verify: keymap tests for the defaults in every preset, a rebind, an unbind with `none`, and the help overlay listing them.
- [x] 3.2 List the quote action in the context popup of a message that can be quoted, from the live keymap (`src/app/context.rs`). Verify: tests for an ordinary message, a system message, a rebound key and an unbound key.

## 4. The pending quote of a draft

- [x] 4.1 Keep a pending `Quote` beside each draft under the same `DraftKey`; it moves on the same room, thread and pane switches and is never written to disk or logged (`src/app/mod.rs`). Verify: tests for two drafts with their own quotes, switching rooms and back, closing and reopening a thread, and a `Debug` of the draft with no quote text.
- [x] 4.2 Handle `quote_message` from the message pane and from the thread pane: take the message under the cursor, refuse on a system or deleted message and in an encrypted room, replace an earlier quote, move to Insert mode; handle `cancel_quote` (`src/app/`). Verify: reducer tests for each scenario in the `message-quote` spec, including the refusals and the status text.
- [x] 4.3 Show `quoting @user` in the input bar title of the room and of the thread bar (`src/ui/input.rs`). Verify: a render test of both titles with and without a quote, together with `also send to channel` on a thread reply.

## 5. Send side

- [x] 5.1 Read `Site_Url` once per connection, build the permalink from it and the quoted message's room and id, and send `[ ](permalink) text` through the existing send, refusing with a status message when `Site_Url` is unknown; the optimistic row has the quote and the user's own text (`src/api/mod.rs`, `src/app/send.rs`). Verify: a wiremock contract test of the request body for a room send and a thread send, a test of the refusal, and a test that the optimistic row has the quote and no link.
- [x] 5.2 Clear the pending quote when the send starts, keep it on an empty text, and keep it across retry, failed and unconfirmed states (`src/app/send.rs`). Verify: tests for send, empty text, retry carrying the same quote, and the next send without a quote.
- [x] 5.3 Check the whole flow against the local dev server, run by the user: quote in the room and in a thread, then look at it in the web UI and in the client. Verify: the user confirms the web UI draws the sent quote and rockettui draws it back from history and live.

## 6. Editing

- [x] 6.1 Edit a quoting message with the input holding only its text and the quote link put back in front on save (`src/app/edit.rs`). Verify: reducer tests for the edit input and for the text sent by `chat.update`; the user confirms against the local server that the quote stays.

## 7. Specs and docs

- [x] 7.1 Run `openspec validate message-quote --strict`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. Verify: all four pass. Note: clippy still fails on three lints that also fail on `master` (two `large_enum_variant`, one `useless_vec`), none from this change; the rest passes.
- [x] 7.2 Add `dev/probe_quote.py` to `dev/README.md` (what Q1 to Q9 and `inspect` ask, the `RT_KEEP_ROOM` switch, and the findings, including that the link must start with `Site_Url`). Verify: the README lists the probe next to the others.

## Workflow follow-up

- Archive with `/openspec-archive-change` and sync the specs.
- Update `/home/joliveira/Documents/Obsidian Vault/Personal/Projects/Rockettui/Features.md`: add the quote line, refresh `Progress` and `Last updated`.
