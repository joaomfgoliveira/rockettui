# Tasks

## 1. Model

- [x] 1.1 Replace `AppBlock::Text.action: Option<String>` with an `Option<BlockAction>` (label plus ids and value; redacting `Debug`); the overflow mark keeps a label and no ids
- [x] 1.2 In `src/api/map.rs` read `appId`, `blockId`, `actionId` and `value` from a button (element first, block second); skip the ids for an element that lacks one or has a `confirm`; unit tests for both id locations and for a hostile `appId`

## 2. Request

- [x] 2.1 `Api::ui_interaction`: `POST /api/apps/ui.interaction/{appId}` with the `blockAction` body and a fresh `triggerId`; reject an `appId` with any character but letters, digits, `-` and `_`; fixed errors without server text
- [x] 2.2 `Effect::BlockAction` and `Action::BlockActionDone`, fail-closed arm, redacting `Debug`; wiremock tests for the body (incl. `tmid` in a thread), the error statuses and the hostile id

## 3. Picker and key

- [x] 3.1 `src/app/app_actions.rs`: picker state (room, message id, selected row), view rebuilt from the held message, `close_if_stale`, Enter sends and closes, Esc closes; reducer wiring in `update.rs` as for the link picker
- [x] 3.2 `src/ui/app_actions.rs`: draw the picker with sanitized option text; snapshots at the usual sizes
- [x] 3.3 Action `app_action`, default `ga` in Normal mode, help text and snapshot, rebind test in `src/config/keymap.rs`
- [x] 3.4 Status texts: nothing to press, vote sent, could not send; tests

## 4. Checks

- [x] 4.1 User check against their own client with a real poll: send a vote, see the counts change, vote again to remove it; paste the key names (never values or tokens) of one button element so the id locations are confirmed
- [x] 4.2 `cargo test`, `cargo clippy --all-targets` (no new warnings), `openspec validate vote-in-polls --strict`
- [x] 4.3 Update `Features.md` (tick "Vote in polls") after archiving; keep "finish a poll" as its own unticked line
