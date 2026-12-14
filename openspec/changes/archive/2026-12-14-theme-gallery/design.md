# Design

## Context

Today a theme is one optional file, `theme.toml`, parsed by `config::theme::parse` into a `Theme` (106 element paths in `ELEMENT_PATHS`, markers, borders, author palette) that lives in the loaded config. The loader is read-only; only `config::write` (settings page) and `keymap_edit` write, both through an atomic 0600 writer. The settings and keymap pages are overlays opened by a command and closed with `Esc`. See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- Pick a ready-made theme from an on-screen list, previewed live.
- The user's current `theme.toml` can never be changed or lost by using the gallery.
- Reuse the existing theme parser, writer and overlay pattern; no new dependency.

**Non-Goals:**
- A theme editor, theme import from the web, per-room themes.
- Layering `theme.toml` on top of a gallery theme.

## Decisions

**1. Themes are named TOML files in the existing format (B, chosen in exploration).**
Built-ins are `include_str!` files under `src/config/themes/*.toml`, parsed with the existing `theme::parse`. User files come from `~/.config/rockettui/themes/*.toml`. `theme.toml` is the theme `rockettui`.
Alternatives: overwrite `theme.toml` on every switch (destroys the user's theme, rejected); layer `theme.toml` over the chosen theme (every preview is muddied by old overrides, rejected); a Rust struct per theme (no user extensibility, and a second source of truth).

**2. Selection is one scalar, `theme`, in `config.toml`.**
It is validated at load like the other settings and saved by the existing `config::write` path. An unknown name is a warning and falls back to `rockettui`, because refusing to start over a cosmetic key is too harsh.

**3. A gallery registry resolves names.**
A `ThemeGallery` is built at load from three sources: built-ins, `themes/*.toml`, and `rockettui` (from `theme.toml`). It holds the parsed `Theme` for each name in a stable order (rockettui first, then built-ins, then user files, each alphabetical). Parsing every theme at startup is cheap (small files), and it makes preview a lookup with no IO. Name clashes and unreadable or invalid user files produce `Problem`s with `Severity::Warning` and are skipped; the same size, regular-file and UTF-8 checks as `read_source` apply.

**4. Preview is a state swap, not a write.**
The App holds the active `Theme` plus, while the picker is open, the theme to restore. The picker is `Mode`-level overlay state like the keymap page; `j`/`k` dispatch an action that sets the drawn theme from the registry. `Esc` restores the saved theme; `Enter` emits an effect that writes `theme` (the reducer stays pure, the write runs where the settings page's write runs). On a write error the theme stays applied and the status line shows the message, which carries a key name only and never file text.

**5. `:theme <name>` shares the same action as `Enter`.**
One "apply theme and save" path; an unknown name is a status error listing the registry names.

**6. Picker styling is themeable.**
`theme_picker.{border,title,item,selected,current}` are added to `ELEMENT_PATHS` with defaults that do not rely on colour (reverse/bold for the selected row, a `*` marker for the current one), following the picker and results overlays.

**7. Built-in theme list.**
Start with: `catppuccin-macchiato`, `catppuccin-mocha`, `catppuccin-latte`, `nord`, `gruvbox-dark`, `solarized-dark`, `dracula`, `tokyo-night`. Adding more later is non-breaking; removing or renaming is breaking (names are stored in `config.toml`). Colors use `#rrggbb` because the author uses kitty (truecolor); a 16-color terminal approximates them and is accepted.

## Risks / Trade-offs

- [Light themes clash with defaults tuned for dark terminals, such as the DarkGray cursor row] → each built-in sets its own cursor, borders and author palette; a test asserts the readability requirement (cursor row differs from body text) for every built-in.
- [A new element added to `ELEMENT_PATHS` later is missing from older user theme files] → unset elements inherit the built-in style, as today.
- [The user's `theme.toml` is lost by a bug] → nothing in the gallery writes it; a test checks it is byte-identical after switching and a one-time `theme.toml.bak` is made when implementing.
- [Startup cost of parsing every theme] → small embedded files; measured in the tests only if it shows up.
- [Parse errors in a bundled theme] → a unit test parses every built-in with zero problems.

## Migration Plan

1. Copy `~/.config/rockettui/theme.toml` to `theme.toml.bak` once, never overwriting an existing `.bak` (done by the author, or by the implementation as a task with the author's go-ahead).
2. Ship the code. With no `theme` key the app loads `rockettui` from `theme.toml`, so the look is unchanged.
3. Rollback: delete the `theme` line from `config.toml`, or revert the change; `theme.toml` was never touched.

## Open Questions

- Final built-in list and exact palettes (can be tuned without touching the specs).
- Whether to add `Tab` completion of theme names to `:theme` later.
