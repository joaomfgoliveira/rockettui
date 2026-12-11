# Proposal

## Why

Every setting lives in a hand-edited `config.toml` that is read once at startup, and a typo
refuses to start the app. Finding out which keys exist, what range they take and what they do
means reading the docs and restarting after each try. A settings page inside the TUI makes the
simple settings discoverable and safe to change, without leaving the keyboard.

## What Changes

- Add a settings overlay, opened with `:settings`, listing the scalar settings of `config.toml`
  (booleans, enums, bounded numbers and strings) with their current value, default and allowed range.
- Navigation follows the modal vocabulary: `j`/`k` move, `Space` (or `h`/`l`) toggles or cycles,
  `Enter` edits a number or string inline, `Esc` closes.
- Saving writes the change back to the real `config.toml` through `toml_edit`, so comments and key
  order survive. The new text is run through the same validator as startup before it replaces the
  file; if it fails, the old file stays and the page shows the error with the allowed range.
- The page creates `config.toml` when it is missing, on an explicit save only, with mode 600 from the
  start. An existing file keeps its mode. This replaces the current "the app never writes or creates
  config files" behavior for this one path.
- A change applies live where the value is read each frame (for example `sidebar_width`,
  `message_layout`, `inline_images`, `ffmpeg`) and is marked "restart to apply" where it is not
  (`keymap_preset`).
- The token is never shown, logged or put in an error message, even though the file may hold it.
- Out of scope for v1: `keymap.toml`, `theme.toml`, and the `[open]`, `[notifications]` and
  `[emoji_aliases]` tables stay file-only.

## Capabilities

### New Capabilities
- `settings-page`: the `:settings` overlay, its navigation and editing keys, per-setting apply
  behavior (live or restart), and error display for rejected values.

### Modified Capabilities
- `configuration`: add the rule for writing `config.toml` from the app (explicit save only,
  validate before replace, mode kept or 600 on create, no token exposure).

## Impact

- Code: new `src/app/settings_page.rs` and `src/ui/settings_page.rs`, a writer in `src/config/`
  next to `settings.rs`, a `:settings` entry in `src/app/command.rs`, new `Action` variants and a
  `Mode` variant, and a keymap section for the overlay.
- Dependencies: adds `toml_edit` (same family as the existing `toml`).
- Specs: new `settings-page`; `configuration` gains a write requirement; `help` lists the new command.
- Security: first code that writes a file that may hold the token; see design for the permission
  and logging constraints.
- Docs: `Features.md` in the Obsidian vault is updated at archive time.
