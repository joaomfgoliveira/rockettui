# Proposal

## Why

The only way to restyle rockettui today is to hand-write `theme.toml` against 106 element names. There are no ready-made looks to start from, and trying one means overwriting the file that holds the user's own theme. A gallery of ready-made themes, picked from a list on screen, makes the look easy to change without risking the current one.

## What Changes

- Ship a set of ready-made themes embedded in the binary (candidates: Catppuccin Macchiato/Mocha/Latte, Nord, Gruvbox dark, Solarized, Dracula, Tokyo Night; the final list is decided in the design).
- Add a `:theme` command. With no argument it opens an overlay listing every available theme, with the current one marked. `j`/`k` move and preview the theme live, `Enter` keeps it and saves the choice, `Esc` restores the previous one.
- `:theme <name>` applies a theme directly; an unknown name shows a status error listing the valid names.
- Add a `theme = "<name>"` key to `config.toml`, validated at startup and written with the existing atomic writer.
- Load user theme files from `~/.config/rockettui/themes/*.toml`; they appear in the list next to the built-in ones.
- The user's current `theme.toml` is never modified. It becomes the gallery theme named `rockettui` and stays the default, so nothing changes until another theme is chosen.
- A one-time backup copy of `theme.toml` to `theme.toml.bak` is made as part of implementing this change.

## Capabilities

### New Capabilities
- `theme-gallery`: the set of named themes (built-in, user files and the `rockettui` theme from `theme.toml`), how they are named and resolved, and the `theme` setting that selects one.
- `theme-picker`: the `:theme` command and its overlay: listing, live preview, keep, revert and direct application by name.

### Modified Capabilities
- `configuration`: `config.toml` gains the `theme` key, with validation, a default of `rockettui`, and saving through the existing writer.
- `theme`: a selected gallery theme takes the place of the built-in defaults that `theme.toml` elements inherit from, and the vocabulary-stability rule covers the gallery names.

## Impact

- Code: `src/config/` (theme resolution, the `theme` setting, user theme directory), `src/app/` (picker state and reducer, `:theme` command, a `Theme` swap action), `src/ui/` (picker overlay, help entry), embedded theme files.
- Files: reads `~/.config/rockettui/themes/`; writes only `theme` in `config.toml` through the existing writer, and the one-time `theme.toml.bak`. `theme.toml` itself is never written.
- No new dependencies and no network access. Docs: `:theme` in help, and the Obsidian Features list when archived.
- Out of scope: a theme editor, importing themes from the web, per-room themes.
