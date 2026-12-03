# Tasks

## 1. Confirm what the server returns

- [ ] 1.1 Add `dev/probe_room_info.py` that, against the local Docker server only, sets a topic, a description and an announcement on a throwaway room, reads them back through `rooms.info` and `rooms.get`, and checks a DM, like the other probes in `dev/`. The user runs it (`python3 -I dev/probe_room_info.py`; the project never reads the token). Verify: the printed shape is recorded in `design.md` and saved as a fixture under `src/api/fixtures/docker/`; if 9.0.0 is not run, say so in the task.

## 2. Read the fields

- [x] 2.1 Add `topic`, `description` and `announcement` to `WireRoom`, a `RoomInfo` type on `data::Room` with a `Debug` that prints only lengths, and map them with `None` as empty (`src/api/wire.rs`, `src/api/map.rs`, `src/data/mod.rs`). Verify: map tests for a room with all three, with some missing, with empty strings, and a `Debug` test showing no text.
- [x] 2.2 Add the `rooms.info` call returning a `RoomInfo` (`src/api/mod.rs`). Verify: a wiremock contract test for the request (`roomId` query, user's token header) and for a success and a failure response, using a hand-written answer until the capture from 1.1 replaces it.

## 3. Action, state and refresh

- [x] 3.1 Add the `toggle_room_info` action with default `gi` in every preset and its help description (`src/action.rs`, `src/config/keymap.rs`, `src/app/help.rs`). Verify: keymap tests for the defaults in every preset, a rebind, an unbind with `none`, and the help overlay listing it; the existing `g` bindings are unchanged.
- [x] 3.2 Add `room_info_shown` to `App`, off at startup, toggled by the action, with the "room has no info" status message when the open room has none of the three fields (`src/app/mod.rs`). Verify: reducer tests for on, off, a room without info, and that nothing is persisted.
- [x] 3.3 Add `Effect::LoadRoomInfo`, issued when the flag turns on and when a room is opened while it is on, with `Action::RoomInfoLoaded` addressed by room id (a failed request answers nothing); the reducer updates `Room.info` and drops an answer for a missing room (`src/effect.rs`, `src/app/mod.rs`). Verify: reducer tests for the two triggers, an answer for the open room, a late answer after switching rooms, and a failure that changes nothing.

## 4. Draw the banner

- [x] 4.1 Write `banner_lines(info, width)` with labels, field order, wrapping, the 5-row cap with `…`, sanitizing through `sanitize.rs`, and plain text (`src/ui/messages.rs` or a new `src/ui/room_info.rs`). Verify: unit tests for each field alone, all three, a long announcement cut with `…`, wide characters, control characters removed, and `**bold**` left literal.
- [x] 4.2 Split the pane's inner area into banner and history, shrinking the banner so the history keeps a minimum number of rows (`src/ui/messages.rs`, `src/ui/layout.rs`). Verify: render snapshot tests for compact and two-line layouts with the banner on, on a short pane where it shrinks, with a room without info, and with the banner off unchanged; a test that toggling keeps the selected message and the unread divider.

## 5. Specs and docs

- [x] 5.1 Run `openspec validate room-info --strict`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. Verify: all pass, or any failure that also fails on `master` is named. Note: clippy still fails on the same three lints that fail on `master` (two `large_enum_variant`, one `useless_vec`), none from this change; the rest passes.
- [x] 5.2 Check the whole flow against the local dev server, run by the user: change a topic in the web UI, press `gi` and see it, switch rooms with the banner on, open a DM. Verify: the user confirms each behavior.
- [x] 5.3 Add the probe to `dev/README.md` with what it asks and what it found. Verify: the README lists it next to the others.

## Workflow follow-up

- Archive the change with `/openspec-archive-change` and update the Features list in the Obsidian vault.
