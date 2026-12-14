# Proposal

## Why

Rebinding a key means knowing the action vocabulary, Vim key notation and the safe-override rules,
then editing `keymap.toml` and restarting to find out whether it was accepted. The settings page
already shows how to make config editable from inside the app; the keymap is the next file people
edit by hand, and the one where a typo costs the most (a refused start). A keymap page makes
rebinding discoverable and checks each change before it is saved.

## What Changes

- Add a keymap overlay, opened with `:keymap`, with one tab each for the normal, insert and command
  modes. Each tab lists the built-in actions of that mode with their current keys, and marks the
  ones changed from the preset.
- Per action: `Enter` records new keys that replace its keys, `a` records an extra key, `x` removes
  the selected key, `r` goes back to the preset. `/` filters the list by name.
- Recording keys is a "press the keys now" state that ends after a pause of `key_timeout_ms` and is
  cancelled with `Ctrl-c`, so `Esc` and `Enter` can themselves be bound.
- Each change is saved to `keymap.toml` through `toml_edit` (comments, other rows, `[video]` and
  `cmd:` rows kept), checked with the keymap validator before the file is replaced, and applied
  live by rebuilding the running keymap. A refused change shows the validator's message and leaves
  the file and the running keymap alone.
- `keymap.toml` is created when it is missing, on an explicit save only, with mode 600.
- `keymap_preset` on the settings page becomes a live setting: saving it rebuilds the keymap.
- Out of scope: the `[video]` table and `cmd:` bindings (they stay file-only and are kept as they
  are), `theme.toml`, and offering to remove a clashing binding automatically.

## Capabilities

### New Capabilities
- `keymap-page`: the `:keymap` overlay, its tabs, rows, recording of keys, set/add/remove/reset,
  conflict display, and live apply.

### Modified Capabilities
- `configuration`: writing `keymap.toml` from the app (explicit save from the keymap page only,
  one row at a time, validate before replace, 600 on create); the "nothing else writes" rule now
  names both pages.
- `settings-page`: `keymap_preset` applies at once, so it is no longer the restart-only example.

## Impact

- Code: new `src/app/keymap_page.rs` and `src/ui/keymap_page.rs`; the `config::write` writer
  generalised to a second file and to rows inside a `[mode]` table; a function that rebuilds the
  keymap from the preset and the new text; `:keymap` in `src/app/command.rs`; new `Action`,
  `Effect` and `App` state; the settings page's `keymap_preset` row moves to live.
- Dependencies: none new (`toml_edit` is already in).
- Specs: new `keymap-page`; `configuration` and `settings-page` change as above; help lists `:keymap`.
- Risk: a keymap edit can change the keys that run the app. The page's own keys are fixed and never
  go through the keymap, and the validator's lockout rule stays in force.
- Docs: `Features.md` in the Obsidian vault at archive time.
