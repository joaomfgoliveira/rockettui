# Design

## Context

`config.toml` is parsed once by `config::settings::parse` (called from `load_from_sources`) into a
plain `Settings` struct held on `App`. Nothing in the app writes config files: `paths.rs` documents
that nothing is created, written or chmodded (D-04). The same file may hold the token
(`connection.rs` warns when it is not mode 600). Overlays such as help are `Option` fields on
`App`, not `Mode` variants; the page follows that pattern. See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- Edit scalar settings in place without losing comments, order or the token line.
- Reuse the startup validator so the page and the loader can never disagree.
- Never leave `config.toml` in a state that makes the next start fail.

**Non-Goals:**
- Editing keymap, theme or the `[open]`, `[notifications]`, `[emoji_aliases]` tables.
- Watching the file for outside edits or hot-reloading it.
- Mouse input.

## Decisions

**1. Write through `toml_edit`, not re-serialize `Settings`.** `toml_edit::DocumentMut` keeps
comments, key order and unknown keys. Serializing `Settings` would drop all of that and would also
need to carry the token. Alternative: a separate `state.toml` of overrides (rejected by the author:
two sources of truth).

**2. Validate by re-running the real loader on the new text.** The writer builds the new document
text, then calls `settings::parse(Some(&text), &mut problems)`. Any problem aborts the save. One
validator means no second copy of the ranges. The page also reads ranges for display from a single
table of setting descriptors (name, kind, default, range text) that the tests check against
`parse`, so the displayed range cannot drift from the enforced one.

**3. Atomic write that keeps the mode.** Write a temp file in the same directory, set its mode to
the original's (or 0600 when creating), `fsync`, then `rename` over `config.toml`. The temp file is
created with mode 0600 from the start (`OpenOptions::mode`), then widened only to match an
existing, more permissive original, so the token is never briefly exposed. Alternative: write in
place (rejected: a crash mid-write can truncate the file).

**4. Apply one setting after a successful save.** On success the reducer copies just the saved
key from the freshly parsed `Settings` into `app.settings` (a whole swap could pull in an outside
edit of another key that the user never saw). Live settings are the ones already read from `app.settings` on use
(sidebar width, layout, images, grouping, timestamps, follow on send, link preview, presence). Each
descriptor carries an `apply: Live | Restart` flag; `Restart` rows are saved and tagged, and the
running value is left alone. Alternative: restart-only for all (simpler, worse feel).

**5. TEA shape.** New `Action` variants for open, move, change, edit-key, save-result. Saving is an
`Effect` (file I/O off the reducer) that returns `Action::SettingsSaved(Result<…>)`. The page state
(`cursor`, optional inline edit buffer, per-row error) lives in `App.settings_page: Option<…>`.
Keys route to it before the normal keymap while it is `Some`, like help.

**6. No credential handling in the page.** The descriptor table lists only scalar settings, so the
token is never a row. The writer treats the document opaquely and touches one key. Errors carry the
key name and the validator message only, never document text. No `Debug` print of the document.

**7. Creating the file.** When `config.toml` is absent the writer starts from an empty document,
sets the one key, creates the config directory if needed, and creates the file with mode 0600. This
happens only from an explicit save.

## Risks / Trade-offs

- [A bug in the writer corrupts or exposes the config] → validate-before-replace, atomic rename,
  mode copy, and tests for comments kept, token byte-identical, mode kept and mode 600 on create.
- [The file changed on disk since startup] → the writer re-reads the file at save time and edits
  that text, so outside edits to other keys are kept; only the saved key is overwritten.
- [Live apply of a setting that is not really live] → each descriptor's `apply` flag is explicit and
  covered by a test that changes it and checks the rendered effect or the restart tag.
- [Running `Settings` and file disagree after a restart-only change] → the row shows "restart to
  apply" until the next launch.
- [`toml_edit` adds a dependency] → same family and maintainers as `toml`, small surface.

## Migration Plan

No data migration. Rollback is reverting the change; files the page wrote are ordinary
`config.toml` files the old version reads unchanged.

## Open Questions

- Exact key for `:settings` shortcuts, if any, beyond the command (can be chosen at apply time).
- Which individual scalar keys count as live versus restart; the descriptor table decides this
  during implementation and can be adjusted without changing the specs.
