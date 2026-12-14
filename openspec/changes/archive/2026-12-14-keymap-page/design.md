# Design

## Context

`config::keymap::build(preset, text, &mut problems)` is pure: preset rows plus the user's rows from
`keymap.toml`, validated (duplicates, prefixes, lockout, plain-char sequences in insert and
command). The result is held in `App.keymap` and read by the matcher through `trie(mode)`. Help is
generated from `App.keymap`, so a swapped keymap shows up there at once. `input::actions` maps
names to actions and back. The settings page (see the archived `settings-page` change) added
`config::write`, an atomic writer that keeps comments, validates before replacing, and keeps or
sets the file mode. See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- Rebind built-in actions in the normal, insert and command modes from inside the app.
- Reuse `keymap::build` as the only validator, and the settings page's writer for the file.
- Apply a change live by swapping `App.keymap`.

**Non-Goals:**
- Editing `[video]` or `cmd:` rows, `theme.toml`, or `keymap_preset` on this page.
- Resolving a clash for the user.
- Importing or exporting whole keymaps.

## Decisions

**1. The page edits rows, never the whole file.** A save for action A in mode M computes a small
edit script against the current `keymap.toml` text and applies it with `toml_edit`:
- the keys A should have after the change are the target set;
- for each key in the target set not already bound to A by the preset, write `"key" = "A"` (this
  also replaces a user row that bound that key to another action, so the key is never written twice);
- for each preset key of A that is not in the target set, write `"key" = "none"`;
- any other user row that maps to A (or a `none` row on a key that is now bound) is deleted.
Reset deletes every row of A and every `none` row on A's preset keys. Rows the page did not touch
(other actions, `cmd:` rows, `[video]`, comments, unknown keys) are left byte for byte. Alternative:
regenerate the whole file from `Keymap` (rejected: it drops comments and the `cmd:` rows).

**2. The page asks what A's keys are from the built keymap, not the file.** The list is
`Keymap::bindings(mode)` grouped by action name, and "customized" compares that set with the set
the preset alone gives (`preset_rows`). The file is only read when saving, so a row written by hand
and a row written by the page look the same.

**2b. Which actions a tab lists.** The vocabulary is not per mode (the loader accepts any name in any
table), so a tab lists the actions the preset binds in that mode, those bound there now (so a
user's own choice stays visible), and, on the normal tab only, those the preset binds in no mode
(`close_thread`, `show_help` and the like). That keeps the insert and command tabs short.

**3. Validate by building.** After the edit the text goes to `keymap::build(preset, Some(text))`; any
error-severity problem aborts the save with its key path and message, so lockout and prefix rules
are enforced by the one validator. The result of a good build is the new `Keymap`.

**4. Save is an `Effect`, answered by `Action::KeymapSaved`.** The effect reads `keymap.toml`, edits,
validates, writes atomically, and returns the text it wrote (or a message). `Keymap` is not `Clone`
or `PartialEq`, which `Action` needs, so the action carries the text and the reducer builds the
keymap from it with the pure `keymap::build`, swaps `App.keymap` and resets the matcher so a
half-typed sequence cannot straddle two keymaps. The page rows are rebuilt from the new keymap.

**5. The writer is generalised.** `config::write` takes the file and a small "edit" function instead
of one scalar key: `write_atomic` and the permission rules are shared, `save_setting` becomes one
caller and `save_keymap_edit` another. The 0600-on-create and mode-kept rules apply to both files.

**6. Recording is page state.** `Recording { target, chords, since }` collects every `Key` event as a
chord (modifiers kept). The reducer already gets `Action::KeyTimeout` on the key timeout, which ends
the recording; `Ctrl-c` cancels. Because the recording bypasses the matcher, `Esc` and `Enter` record
like any key. Recorded text is a key notation, never message text, but `Debug` stays redacting like
`Chord`.

**7. `keymap_preset` becomes live.** Saving it from the settings page now also rebuilds the keymap
from the new preset and the existing `keymap.toml`; that build is part of the validation, so a preset
that would make the user's rows invalid is refused before `config.toml` changes. The effect answers
with `SettingSaved` and then `KeymapSaved` (the text of `keymap.toml`), in that order, so the reducer
builds the keymap with the new preset. The restart-only
machinery of the settings page stays for any future setting that needs it.

**8. A key taken from another action moves.** The edit script deletes the other action's row for
that key (or writes `none` over its preset key), and the page reports it from the diff of the old
and new keymap: "`move_up` lost `k`". No confirmation prompt; `r` on that action restores it.

## Risks / Trade-offs

- [A rebinding locks the user out] → the validator's lockout rule, the page's own fixed keys
  (`Esc`, `q`, `Ctrl-c` never go through the keymap) and `:q` always work.
- [The edit script leaves two rows for one key] → a test that builds the result and checks
  `keymap::build` has no problems, over generated edits of every action.
- [Rebuilding drops a pending chord or count] → the matcher is reset on swap.
- [The user edits `keymap.toml` by hand while the app runs] → the file is re-read at every save, so
  their rows are kept; the running keymap only changes through the page.
- [Terminals report some chords differently, such as `<C-i>` as `Tab`] → recording stores what the
  terminal sent; the notation round-trip test from `key.rs` covers the notation, and a chord that
  does not round-trip is refused with "cannot be written as a key".

## Migration Plan

No data migration. Files written by the page are ordinary `keymap.toml` files that older versions
read unchanged. Rollback is reverting the change.

## Open Questions

- The final keys for tab switching and the sub-selection of a row's keys can change at implementation
  time (`Tab`/`Shift-Tab` and `h`/`l` are the starting choice); the specs name them but nothing else
  depends on them.
