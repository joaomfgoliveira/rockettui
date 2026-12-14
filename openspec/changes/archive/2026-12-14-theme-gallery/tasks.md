# Tasks

## 1. Protect the current theme

- [x] 1.1 Copy `~/.config/rockettui/theme.toml` to `theme.toml.bak` without overwriting an existing `.bak`; verify with `cmp` that both files are identical and the original's mtime is unchanged
- [x] 1.2 Add a test that loading the gallery and switching themes leaves a fixture `theme.toml` byte-identical (covers "Theme files are never written")

## 2. Gallery model

- [x] 2.1 Add `src/config/themes/*.toml` for the built-in themes listed in design.md, embedded with `include_str!`; verify a unit test parses every one with zero problems
- [x] 2.2 Add `theme_picker.{border,title,item,selected,current}` to `ELEMENT_PATHS` with defaults that do not rely on colour; verify the theme tests for element coverage pass
- [x] 2.3 Build the gallery registry (rockettui from `theme.toml`, built-ins, `themes/*.toml`) with stable order, the same file checks as `read_source`, and warnings for bad names, clashes and invalid files; verify unit tests for each scenario in `theme-gallery`
- [x] 2.4 Add a readability test over every built-in: cursor row, focused/unfocused border, unread, mention, error and search match differ from body text, and each defines an author palette
- [x] 2.5 Pass-through: `theme.toml` applies only to `rockettui`; verify a test where `nord` is active and `theme.toml` sets `status.error`

## 3. The `theme` setting

- [x] 3.1 Add the `theme` key to the `config.toml` loader and settings catalog: default `rockettui`, unknown name is a warning with the valid names and a fallback; verify the three `configuration` scenarios in tests
- [x] 3.2 Save `theme` through the existing atomic writer; verify the test that other lines, comments and the 0600 mode are kept and the token is untouched

## 4. Picker and command

- [x] 4.1 Add the `:theme` command, picker state, actions and reducer (open on the active theme, `j`/`k` live preview, `Enter` keep and save, `Esc`/`q` restore, no argument vs `<name>`); verify reducer tests for every `theme-picker` scenario, including save failure and a typo
- [x] 4.2 Draw the overlay with scrolling and the `theme_picker.*` styles; verify a render test for a list longer than the overlay and for the default selected row
- [x] 4.3 List `:theme` in help and the context help; verify the help tests

## 5. Docs and integration

- [x] 5.1 Update the user docs or README section on theming with `:theme`, `themes/` and the `rockettui` theme; verify the documented steps work against a temp config dir
- [x] 5.2 Run `cargo fmt --check`, `cargo clippy` and `cargo test`; verify all pass
- [x] 5.3 Manual check by the author in kitty: open `:theme`, browse every theme, `Esc` restores `rockettui`, keep one, restart, return to `rockettui`, and confirm `theme.toml` is unchanged

## Workflow follow-up

- Archive the change with `/openspec-archive-change` after review.
- On archive, tick the theme gallery in `~/Documents/Obsidian Vault/Personal/Projects/Rockettui/Features.md` and refresh `Progress` and `Last updated`.
