# Tasks

## 1. Re-read entry point and the `auto_reload` setting

- [x] 1.1 Add `config::reload_from_dir(dir)` that loads the three files with an empty connection env and no requirement, and verify a unit test: a valid dir loads, an invalid file returns the `Report`, and the test never reads any `ROCKETTUI_*` variable.
- [x] 1.2 Add `auto_reload` (bool, default `true`, `Apply::Live`) to `Settings` and the catalog, and verify tests for the default, `false`, and `"yes"` as a config error naming the key; the settings page lists the row.

## 2. Reload effect and swap

- [x] 2.1 Add `Effect::ReloadConfig` plus `Action::ConfigReloaded` / `ConfigReloadFailed`, and verify the effect test: it answers `ConfigReloaded` for good files and `ConfigReloadFailed` for a bad one, using a temp config dir.
- [x] 2.2 Add `apply_config` that swaps settings, layout, keymap, theme, gallery and config warnings, and closes the settings page, keymap page, theme picker and pending key sequence; verify reducer tests for "session survives" (room, draft, scroll kept), "open page closed", and "unsaved picked theme replaced".
- [x] 2.3 On `ConfigReloadFailed`, keep every field and set the status row to the first problem plus `(+N more)`; verify tests for a range error and for the keymap lockout error, checking the old keymap still works.
- [x] 2.4 Add the one-step previous-config slot and `:config undo` (redo on a second call, "nothing to undo" message); verify tests for undo, redo, nothing to undo, and a failed reload leaving the slot as it was.

## 3. Command

- [x] 3.1 Add `:config` with the subcommands `reload` and `undo` to the command table (the existing `:reload` stays the room reload), with help text, and verify the command appears in `:help` and the context-help list, that it works with `auto_reload = false`, that an unknown subcommand names the two valid ones, and that `:reload` still starts the room reload.

## 4. Watcher

- [x] 4.1 Add the `notify` dependency and a watcher task on the config directory that debounces about 300 ms for the three file names and sends `Action::ConfigFilesChanged`; verify a test that a burst of events and a temp-file-plus-rename save give one action.
- [x] 4.2 Handle `ConfigFilesChanged` in the reducer (reload when `auto_reload` is on, drop it when off), and degrade to `:config reload` only with one status message if the watcher cannot start; verify tests for both, and that a missing config dir is not created.
- [x] 4.3 Add the seen-hash check: record each file's hash at load and at the app's own writes (only when the content before the write matched), and skip the reload when all hashes match; verify tests that a settings-page save and a keymap-page save cause no reload, and that an editor edit right after one does.

## 5. Integration

- [x] 5.1 Run `cargo test`, `cargo clippy` and `cargo fmt --check`, and verify they pass.
- [x] 5.2 Run `openspec validate config-reload --strict` and verify it passes.
- [x] 5.3 Ask the user to check against their local Docker server in kitty: edit `theme.toml`, `keymap.toml` and `config.toml` in an editor with `auto_reload` on and off, break a file on purpose, and use `:config undo`.

## Workflow follow-up

- Archive the change (`/openspec-archive-change`) once the checks above pass.
- Update `~/Documents/Obsidian Vault/Personal/Projects/Rockettui/Features.md` when the change is archived.
