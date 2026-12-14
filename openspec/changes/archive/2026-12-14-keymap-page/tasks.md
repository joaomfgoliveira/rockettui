## 1. Writer

- [x] 1.1 Generalise `config::write` so the atomic write and mode rules serve `config.toml` and `keymap.toml`
- [x] 1.2 Add a row edit for `keymap.toml`: set, add, remove, reset of one action's keys in one mode, with other rows, `[video]`, `cmd:` rows and comments untouched
- [x] 1.3 Validate the edited text with `keymap::build` and return the built `Keymap` or the first error with its key path
- [x] 1.4 Tests: only the action's rows change, a taken key moves, reset removes rows, no key is written twice, created file is 0600, mode kept, a refused edit leaves the file alone

## 2. Keymap model for the page

- [x] 2.1 Build the list of actions per mode from `Keymap::bindings`, with keys in Vim notation, unbound actions, and the customized mark against the preset
- [x] 2.2 Add the action-to-name direction the list needs where `input::actions` lacks it, with a test that every listed action round-trips through its name
- [x] 2.3 Report which action lost a key by diffing the old and new keymap

## 3. State and reducer

- [x] 3.1 Add `App.keymap_page` (tab, cursor, key sub-cursor, filter, recording, message) and the `Action` and `Effect` variants
- [x] 3.2 Route keys to the page while open; tabs, movement, `/` filter, `Enter`, `a`, `x`, `r`, `Esc`/`q`
- [x] 3.3 Record chords until `Action::KeyTimeout`; `Ctrl-c` cancels; `Esc` and `Enter` are recorded
- [x] 3.4 On `KeymapSaved` swap `App.keymap`, reset the matcher, rebuild the page state; show the error on a refusal
- [x] 3.5 Reducer tests for each key, recording, cancel, refusal, live effect of a new binding, `cmd:` row kept

## 4. Settings page link

- [x] 4.1 Make saving `keymap_preset` build the new keymap first, refuse it on problems, and swap the keymap on success
- [x] 4.2 Move `keymap_preset` to live in the catalog and update its tests

## 5. UI and command

- [x] 5.1 Render the overlay (tabs, rows with keys, customized mark, recording line, message line) in the theme
- [x] 5.2 Add `:keymap` to `src/app/command.rs` and list it in help
- [x] 5.3 Snapshot tests for each tab, a recording, a refusal and a small terminal

## 6. Docs and wrap-up

- [x] 6.1 Update the README keymap section and `paths.rs` / `write.rs` docs about who writes config files
- [x] 6.2 Update `Features.md` at archive time
