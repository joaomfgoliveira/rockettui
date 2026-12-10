# Tasks

## 1. Fixtures

- [x] 1.1 Skipped, not needed: Check (user runs it against the local Docker server) whether `chat.postMessage` accepts a `blocks` array from a normal user; record the answer in design.md (a real poll from the user's own client was checked instead)
- [x] 1.2 Add `dev/seed_poll.py`, following `dev/seed.py`, that posts a poll-shaped message (question, divider, 3 options with vote buttons and context bars) and a finished one; the user runs it
- [x] 1.3 Poll fixture: the poll `blocks` JSON is inline in the `api::map` tests, written from the app source shapes

## 2. Reading

- [x] 2.1 Add `blocks` to `WireMsg` as lenient `serde_json::Value`; no `Debug` that could print text
- [x] 2.2 Add `AppBlock` and `Message.blocks` in `src/data/mod.rs` with redacting `Debug`
- [x] 2.3 Flatten blocks in `src/api/map.rs`: section text and fields, context text, divider, button and overflow labels; skip the rest; none for system or deleted messages; unit tests for malformed input
- [x] 2.4 Make sure realtime and thread messages go through the same mapping and replace the old blocks

## 3. Drawing

- [x] 3.1 Add `src/ui/app_blocks.rs`: wrap, sanitise, rule, dim action labels, 40-row cap with a "N more" line
- [x] 3.2 Call it from `src/ui/messages.rs` under the body, drop a first section equal to the body, keep scroll and selection arithmetic correct for the extra rows
- [x] 3.3 Snapshot tests: open poll, finished poll, hidden results, huge block list, narrow width

- [x] 3.4 Draw block text with inline markdown (code spans, italic) so a poll's vote bar loses its backticks

- [x] 3.5 Redraw a poll's vote bar (theme keys `messages.poll_bar`, `messages.poll_bar_empty`), scaled to the width, with a fallback to text

## 4. Spec and checks

- [x] 4.1 `cargo test`, `cargo clippy --all-targets` (no new warnings), `openspec validate show-polls --strict`
- [x] 4.2 Manual check by the user against the local server with the seeded poll, and against a real poll on their own client if they can
- [x] 4.3 Update `Features.md` (see polls ticked; add "Vote in polls" unticked) after archiving

## Workflow follow-up

- Capture a real `ui.interaction` request, then propose `vote-in-polls`.
