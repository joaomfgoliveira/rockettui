# Proposal

## Why

`config.toml`, `keymap.toml` and `theme.toml` are read once, before the terminal starts, so every hand edit needs a restart. That is slow for tuning a theme or a keymap, and a restart drops the open room, drafts and the realtime connection. The loader, the validators and the lockout guard already exist, and the settings page, keymap page and theme picker already swap live values into `App`, so applying a re-read config is a small step.

## What Changes

- Watch the three config files and reload them when one changes (debounced, read after the file settles).
- Add a `:config reload` command for a manual reload, and `:config undo` to restore the config that was running before the last reload.
- A reload runs the same loader as startup. If it fails, the running config stays and the status row shows the first problem and how many more there are. A reload never shows the startup error screen and never exits.
- A successful reload replaces `settings`, `keymap`, `theme` and the theme gallery in the running app, closes open pickers and pages, and drops any pending key sequence. A reload wins over a theme picked with `:theme` and not saved.
- The app's own writes (settings page, keymap page, theme picker) do not trigger a reload.
- The server URL, user id and token are never re-read and the connection is never touched.
- Add `auto_reload` to `config.toml` (boolean, default `true`) to turn the watcher off. `:config reload` keeps working with it off.
- Out of scope: a staged "save" step on the keymap page, and any change to how startup errors are shown.

## Capabilities

### New Capabilities
- `config-reload`: reloading the config files into the running app, by file watch or `:config reload`, with failure handling, one-step undo and the rules for what a reload does to open UI.

### Modified Capabilities
- `configuration`: adds the `auto_reload` setting to the supported `config.toml` keys.

## Impact

- `src/config/`: a re-read entry point that skips the connection variables, and a `catalog` entry for `auto_reload`.
- `src/effect.rs`, `src/action.rs`, `src/app/`: a reload effect and its result actions, the previous-config slot for undo, and the `:config reload` command.
- A file-watching dependency (`notify`), and a small task that sends a change action into the one channel.
- `src/app/settings_page.rs`, `keymap_page.rs`, theme picker: mark their own writes so the watcher skips them.
- Help and command lists gain `:config reload`; the Obsidian `Features.md` list is updated when this is archived.
