# Tasks

## 1. Draw the dots in the box of people

- [x] 1.1 Add the dot cell to `entry_line` in `src/ui/mention_box.rs`: reserved for every entry of the box of people, drawn for people with a known status (hollow when offline), none for `@here`, `@all` and the box of rooms, left out when `author_presence` is off or the box is too narrow for the widest name and the cell; verify with unit tests for each status, unknown, group entries, rooms, the setting off giving exactly the old line, a 4-column marker, and a narrow box.
- [x] 1.2 Keep the dot's status style on the selected (reversed) entry and the cell's padding in the selected row's style; verify with a test that checks the dot cell's style and modifiers on a selected entry.
- [x] 1.3 Verify the real names still line up in one column with mixed entries and that `name_col` still comes from all the entries, not the visible ones; verify with a scrolling test and snapshots of the box with dots for people and for rooms, and review the changed existing mention box snapshots (one column inserted before the real names).

## 2. Live updates and docs

- [x] 2.1 Add a test that a `PresenceChanged` while the box is open redraws the dot and leaves the entries, their order, the selection and the row count as they were; verify the test passes.
- [x] 2.2 Reword the `author_presence` doc comment in `src/config/settings.rs` and the README line to say it also covers the mention box; verify the documented example still loads without a warning.

## 3. Integration

- [x] 3.1 With the local Docker server (run by the user), verify: the `@` box shows dots, they flip when a second account changes status, `@here` and `@all` have none, `#` has none, `author_presence = false` removes them, and the real names stay aligned; check the dot width in kitty.
- [x] 3.2 Run `cargo test`, `cargo clippy` and `openspec validate mention-presence --strict`, and verify all pass.

## Workflow follow-up

- Archive the change with `/openspec-archive-change`, then in `Features.md` split the line "User presence in mention autocomplete, member lists and search results": tick the mention autocomplete and search results parts, add an unticked line for the member list, and refresh Progress and Last updated.
