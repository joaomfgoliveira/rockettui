# Tasks

## 1. Model

- [x] 1.1 Add `MenuOption` and `BlockAction.menu`; redacting `Debug`; fix the places that build a `BlockAction`
- [x] 1.2 In `src/api/map.rs` read the options of an `overflow` with the same id rules as a button; skip an option with a `url` or no string `value`, and a menu with a `confirm`; unit tests

## 2. Picker

- [x] 2.1 List menu options after their section's text order with a `confirm` flag; keep buttons as they are
- [x] 2.2 The confirm step: first Enter asks, second Enter on the same row sends, motion, Esc and a live change cancel; status text; tests incl. exactly one `Effect::BlockAction`
- [x] 2.3 Draw the confirm row in `src/ui/app_action_picker.rs`; snapshot

## 3. Checks

- [x] 3.1 `cargo test`, `cargo clippy --all-targets` (no new warnings), `openspec validate finish-polls --strict`
- [ ] 3.2 User check on a poll they created (finishing is permanent): see the finish entry, confirm, see the poll close
- [x] 3.3 Update `Features.md` (tick "Finish a poll you created") after archiving
