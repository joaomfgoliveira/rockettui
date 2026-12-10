# Tasks

## 1. File

- [x] 1.1 `load_room_info_flag` and `save_room_info_flag` in `src/effect.rs` (capped read, regular file only, 0600 temporary file and rename, `on`/`off`), with tests on temporary directories: missing, oversized, garbage, directory, round trip, no directory
- [x] 1.2 `Effect::LoadRoomInfoFlag`, `Effect::SaveRoomInfoFlag(bool)` and `Action::RoomInfoFlagLoaded(bool)`; both effects run without a server client; effect and redaction tests

## 2. Behaviour

- [x] 2.1 `toggle` saves the new flag and marks the flag as touched; `RoomInfoFlagLoaded` applies only when untouched and, when on, requests the open room's info; reducer tests incl. the race
- [x] 2.2 Ask for the saved flag once at start in `src/lib.rs`, next to `LoadRecents`
- [x] 2.3 Update the module doc of `src/app/room_info.rs` (it says "never saved")

## 3. Checks

- [x] 3.1 `cargo test`, `cargo clippy --all-targets` (no new warnings), `openspec validate remember-room-info --strict`
- [ ] 3.2 User check: press `gi`, quit, start again, and see the banner back; press `gi` again, restart, and see it hidden
- [x] 3.3 Update `Features.md` after archiving
