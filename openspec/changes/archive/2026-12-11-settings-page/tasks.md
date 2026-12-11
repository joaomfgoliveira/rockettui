## 1. Writer

- [x] 1.1 Add `toml_edit` to `Cargo.toml`
- [x] 1.2 Add a config writer that sets one scalar key in the current `config.toml` text and returns the new text
- [x] 1.3 Validate the new text with `settings::parse`; abort on any problem without touching the file
- [x] 1.4 Write atomically (temp file 0600, mode copied from the original, fsync, rename); create the directory and file at 0600 when missing
- [x] 1.5 Tests: comments and order kept, token line byte-identical, mode kept, 0600 on create, invalid value leaves file unchanged, no credential in errors

## 2. Setting descriptors

- [x] 2.1 Add a descriptor table for the scalar settings (name, kind, default, range text, live or restart)
- [x] 2.2 Test that each descriptor's range and default agree with `settings::parse`

## 3. State and reducer

- [x] 3.1 Add `App.settings_page` state (cursor, inline edit buffer, per-row error) and the `Action` variants
- [x] 3.2 Route keys to the page while open; `j`/`k`, `Space`/`h`/`l`, `Enter`, `Esc`
- [x] 3.3 Save as an `Effect`; on success copy the saved key into the running `Settings` for live rows and tag restart rows
- [x] 3.4 Reducer tests for toggle, cycle, edit, cancel, invalid value, restart tag

## 4. UI and command

- [x] 4.1 Render the overlay (list, value, default/range, error line, restart tag) in the theme
- [x] 4.2 Add `:settings` to `src/app/command.rs` and list it in help
- [x] 4.3 Snapshot tests for the overlay and a small terminal

## 5. Docs and wrap-up

- [x] 5.1 Update `paths.rs` docs: the app writes config only from the settings page
- [x] 5.2 Update README and the example config notes if they describe config as read-only
- [x] 5.3 Update `Features.md` at archive time
