# Tasks

## 1. Keep everyone's status

- [x] 1.1 Add `complete` to `Presence` and `status_of_user(name)` (entry, else offline when complete, else none); make the sidebar's `status_of` use it; verify with unit tests for listed, unlisted-complete, unlisted-incomplete and cleared-on-disconnect.
- [x] 1.2 Make `map::presence` return every listed user and whether the answer was `full`, drop its `requested` argument, and make `PresenceLoaded` carry both; verify with the `users_presence.json` fixture tests (listed, unknown status word, full and non-full).
- [x] 1.3 Make `Effect::LoadPresence` carry nothing (remove `Usernames`), emit it on every room-list load and reconnect, and stop filtering `PresenceChanged` by DM; verify with app tests that the effect is emitted with no DM, a change for a user with no DM is kept, and the redaction tests still pass.

## 2. Draw the dot after authors

- [x] 2.1 Add `Theme::presence_width()` and `presence_cell()` and use them in `ui::sidebar::room_line`; verify the sidebar snapshots do not change and a theme test covers ASCII markers of different widths.
- [x] 2.2 Add `presence: &Presence` to `RowCtx` (built only in `App::row_ctx`) and the placeholder constant for the unknown author; verify a test shows `row_ctx` carries the app's presence.
- [x] 2.3 Add the `author_presence` setting (boolean, default `true`, wrong type is a config error naming the key) to `Settings` and parsing, and `author_presence` to `RowCtx`; verify with settings tests for the default, `false`, and a string value, in the style of `inline_images`.
- [x] 2.4 Redo the compact layout in `render_rows` and `body_width`: the dot cell in a fixed column right after the author column, reserved whether or not a dot shows, dropped with the author column and when the setting is off; verify with tests for each status, unknown, system, deleted, unsent, the `unknown` author, a long author, a narrow width, a wide marker (`body_width` equals the wrapped width) and the setting off giving exactly the old rows.
- [x] 2.5 Redo the two-line header (and so the thread pane): author, a space and the dot, nothing reserved, no dot on a deleted row, off giving the old header; verify with tests for the header text and width at several widths and with a snapshot of the two-line room pane and the thread pane.
- [x] 2.6 Review and accept the changed snapshots and the hard-coded test columns; verify each compact diff only inserts the marker-width column after the author (and rewraps one column narrower), the two-line diffs only change the header, and a results list shows the dot with a snapshot.

## 3. Live updates and docs

- [x] 3.1 Check no list caches rendered rows by message and add a test that a `PresenceChanged` redraws the dot of visible messages without changing the row count or the scroll position; verify the test passes.
- [x] 3.2 Document `author_presence` in the README settings block and say in the theme section that the dot also follows authors; verify the documented example loads without a warning.

## 4. Integration

- [ ] 4.1 With the local Docker server (run by the user), verify: dots after authors on load, flip when a second account changes status, vanish when the connection drops and return after the reconnect, no shift of text, and `author_presence = false` removes them and the column; check the width of `●`/`○` in kitty.
- [x] 4.2 Run `cargo test`, `cargo clippy` and `openspec validate message-author-presence --strict`, and verify all pass.

## Workflow follow-up

- Archive the change with `/openspec-archive-change`, then in `Features.md` tick "User presence next to message authors in the history" and refresh Progress and Last updated.
