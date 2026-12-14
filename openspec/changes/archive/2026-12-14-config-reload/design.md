# Design

## Context

Startup reads the three files once in `main.rs` through `config::load()`, which also reads the connection variables and requires them. `App::with_config` copies `settings`, `keymap`, `theme`, `gallery` and `warnings` out of the result and ignores `connection`; the token lives only in `api::Client`. The settings page, keymap page and theme picker already apply values to the running `App` and write files through `config::write` and `keymap_edit`, which share `write_atomic`. The keymap loader already rejects keymaps that trap the user (`check_lockout`). See proposal.md for the motivation.

## Goals / Non-Goals

**Goals:**
- One reload path used by both `:config reload` and the watcher, going through the Elm loop: effect reads and validates, action swaps.
- A bad file never costs the user a working session.
- No reload loop from the app's own writes.

**Non-Goals:**
- No staged save on the keymap page.
- No partial reload (a valid `theme.toml` next to an invalid `keymap.toml` applies nothing).
- No reload of the connection, and no restart of the realtime task.

## Decisions

**Reload is an effect plus two actions.** `Effect::ReloadConfig` reads the files and runs the loader off the reducer. It answers `Action::ConfigReloaded(Box<Reloaded>)` or `Action::ConfigReloadFailed(Report)`. The reducer does the swap, so the swap is testable like the other pages (`app_with_config`, `press`). Alternative: reload inside the reducer. Rejected: it does file IO in the reducer, which the architecture keeps in effects.

**A re-read entry point without the connection.** Add `config::reload_from_dir(dir)` over `load_from_dir_env` with an empty env and `require = false`, returning a `Config` whose `connection` is ignored. The env is not read at all, so a reload cannot see, copy or print the token. Alternative: call `load()` again. Rejected: it reads the token variable and fails when the connection is missing.

**Swap is all-or-nothing, and uses one helper.** `apply_config(app, Config)` sets `settings`, `message_layout`, `keymap`, `theme`, `theme_active`, `gallery` and `warnings` (the connection warnings are kept from startup, only config-file ones change; see Risks). It then clears `settings_page`, `keymap_page`, `theme_picker`, `settings_restart` and the pending key sequence. The same helper serves undo. The old values go to `app.previous_config: Option<Previous>` first, and a failed reload never touches that slot.

**Watcher is a task that sends one action.** Use the `notify` crate on the config directory, not on the files: editors that save through a temp file and a rename replace the inode, and a watch on the file is lost. Events for the three file names are debounced about 300 ms, then the task sends `Action::ConfigFilesChanged`. The reducer turns it into `Effect::ReloadConfig` when `auto_reload` is on. The watcher is created in `run()` next to the input task and uses the same channel. If the watcher cannot start (no directory, no inotify), the app runs without it and shows one status message; `:config reload` still works. A missing directory is not created.

**Self-writes are skipped by content, not by timing.** The app keeps a hash of each file as last loaded or last written by itself (`SeenHashes`, in the reload task's shared state). After the debounce the effect hashes the three files; if all equal the stored hashes it stops and sends nothing. `write_atomic` records the new hash only when the file's content before the write matched the stored hash. If an editor change landed in between, the stored hash stays old, the file differs, and the change reloads. Alternatives: an ignore window after our own writes (races with a fast editor save), or a flag set by the pages (couples every writer to the watcher).

**Failure reporting reuses the loader's `Report`.** The status row shows the first problem as `file:line key: message` plus `(+N more)`. `:config reload` after a failure shows the same line again. The full list is not printed anywhere else, and no message carries the file's text, so no token leaks. Startup keeps the error screen.

**Undo is one slot.** `:config undo` swaps current and previous, so a second `:config undo` redoes. A successful reload fills the slot; a failed one does not. Alternative: a history stack. Rejected as more state than the problem needs.

**`auto_reload` is a `Live` catalog entry.** It is read when a change event arrives, so the settings page applies it at once. The watcher stays running while it is off and its events are dropped; this keeps the toggle free of task start and stop logic.

## Risks / Trade-offs

- [A valid keymap the user dislikes applies the moment it is saved] → the lockout guard blocks the traps, and `:config undo` restores the old keymap.
- [Half-written editor saves] → debounce plus read-after-settle; a half file usually fails validation and keeps the old config. One that happens to parse applies, and undo covers it.
- [A self-write swallows an external edit made just before it] → the hash is recorded only if the file matched before the write.
- [Closing pages on reload loses an in-progress edit in the settings page] → accepted, the user just edited the files by hand; the spec says so.
- [Runtime warnings] (`config.toml` readable by others, token over http) come from the connection and file mode, so they are recomputed from the file mode only on a reload and the http warning is kept from startup.
- [`notify` adds a dependency and a platform backend] → only inotify (Linux) and fsevent (macOS) are used; failure to start degrades to `:config reload` only.

## Migration Plan

None. The new key has a default, and nothing is written to the user's files. Rollback is reverting the change.

## Open Questions

- Whether the debounce should be configurable. It starts as a constant, and a key can be added later without changing the specs.
