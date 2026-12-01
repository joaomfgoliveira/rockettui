# Spec Delta

## ADDED Requirements

### Requirement: Markdown reference
The help overlay SHALL have a Markdown section listing the inline formats the app draws: what to type and how it is drawn, each example drawn in the real style, including bold, italic, strikethrough, inline code and links. The section SHALL be built into the app and SHALL follow the active theme. The `:markdown` command, with the alias `:md`, SHALL open the help overlay scrolled to that section, and the command SHALL be listed with the other commands.

#### Scenario: Open at the section
- **WHEN** the user runs `:markdown`
- **THEN** the help overlay opens with the Markdown section in view

#### Scenario: Alias
- **WHEN** the user runs `:md`
- **THEN** it behaves as `:markdown`

#### Scenario: Examples drawn in style
- **WHEN** the Markdown section is shown
- **THEN** the example for bold is drawn bold, and each other example in its own style, without its delimiters

#### Scenario: Themed
- **WHEN** `theme.toml` sets `fg` on `messages.code`
- **THEN** the code example in the section uses that color

#### Scenario: Listed command
- **WHEN** the user opens help
- **THEN** `:markdown` (with `:md`) appears in the commands section
