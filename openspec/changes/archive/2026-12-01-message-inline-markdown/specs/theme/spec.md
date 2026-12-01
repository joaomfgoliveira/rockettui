# Spec Delta

## ADDED Requirements

### Requirement: Markdown styles
`theme.toml` SHALL offer the elements `[messages.bold]`, `[messages.italic]`, `[messages.strike]`, `[messages.code]` and `[messages.link]`, each with optional `fg`, `bg` and `modifiers`, for bold, italic and struck-through text, inline code and links in message text and in the draft.

#### Scenario: Themed code
- **WHEN** `theme.toml` sets `bg = "#222222"` on `messages.code`
- **THEN** inline code is drawn on that background

### Requirement: Markdown style defaults and combination
The built-in defaults SHALL be the bold, italic and crossed-out modifiers, a distinct color for code, and an underlined distinct color for links. A character with several styles SHALL show all of them, and where two of them set the same `fg` or `bg`, the later one in the order bold, italic, strike, code, link SHALL win.

#### Scenario: Style combination
- **WHEN** text is both bold and italic and the theme sets only `fg` on `messages.italic`
- **THEN** the text is drawn bold and italic in that color

#### Scenario: Colour from the later style
- **WHEN** text is bold and a link, and the theme sets `fg` on both `messages.bold` and `messages.link`
- **THEN** the text is drawn in the link's colour and keeps the bold modifier

#### Scenario: Default look
- **WHEN** no markdown element is set
- **THEN** bold text is bold, italic text is italic, struck text is crossed out, code is visibly different from the body and links are underlined
