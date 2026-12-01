# Spec Delta

## MODIFIED Requirements

### Requirement: Attachment opener settings
`config.toml` SHALL support an `[open]` table with the optional keys `image`, `video`, `audio`, `link` and `default`, each a non-empty array of strings: the program and its arguments. The program SHALL be the key for the kind of attachment, or `link` for a link, else `default`, else `xdg-open` (`open` on macOS). An empty array, an empty program name, a non-string entry or a NUL character SHALL be config errors. Values SHALL NOT go through a shell and SHALL run only when an attachment or a link is opened.

#### Scenario: Video player
- **WHEN** the user sets `[open]` with `video = ["mpv", "--force-window"]`
- **THEN** opening a video runs `mpv --force-window <file>`

#### Scenario: Fallback
- **WHEN** only `default = ["xdg-open"]` is set and the user opens an audio file
- **THEN** `xdg-open <file>` runs

#### Scenario: Nothing set
- **WHEN** the table is absent
- **THEN** the platform's opener (`xdg-open` on Linux) is used

#### Scenario: Empty list
- **WHEN** the user sets `video = []`
- **THEN** the error screen reports the key and that a program is required

#### Scenario: Not an array
- **WHEN** the user sets `video = "mpv"`
- **THEN** the error screen reports the key and that an array of strings is expected

#### Scenario: Link program
- **WHEN** the user sets `link = ["firefox", "--new-tab"]` and opens a link
- **THEN** `firefox --new-tab <url>` runs, and an attachment still uses its own key or `default`

#### Scenario: Link falls back
- **WHEN** only `default = ["xdg-open"]` is set and the user opens a link
- **THEN** `xdg-open <url>` runs
