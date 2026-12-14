# theme Specification

## Purpose

Defines how users restyle every UI element, borders, markers and author colors through `theme.toml`.

## Requirements

### Requirement: Colors
Colors SHALL accept named ANSI colors (e.g. `cyan`, `light-blue`), a 256-color index and `#rrggbb`. Named colors SHALL remain the defaults.

#### Scenario: Hex color
- **WHEN** `theme.toml` sets `fg = "#ff8800"` on an element
- **THEN** that element is drawn in that color

### Requirement: Per-element styles
`theme.toml` SHALL offer per-element tables grouped by pane (for example `[sidebar.cursor]`, `[status.error]`), each with optional `fg`, `bg` and `modifiers`. Unset fields SHALL inherit the built-in style. Every styled element SHALL be themeable.

#### Scenario: Partial override
- **WHEN** only `fg` is set for `sidebar.cursor`
- **THEN** its other attributes keep the default

### Requirement: Borders and markers
The theme SHALL control border style and the marker strings (fold, unread, encrypted, sending, failed, unconfirmed, and similar). Markers SHALL be rejected when sanitizing would change them, and SHALL be at most 4 columns wide (12 for the encrypted marker).

#### Scenario: Wide marker
- **WHEN** a marker exceeds its width limit
- **THEN** the config error screen reports it

### Requirement: Author palette
`author_palette` SHALL accept 1-64 colors that replace the default per-author colors. Each username SHALL map to a stable palette entry. An explicit `fg` on `messages.author` SHALL win over the palette.

#### Scenario: Stable author color
- **WHEN** the same author appears on several messages
- **THEN** every row shows the author in the same color

### Requirement: Vocabulary stability
Theme element names and marker keys SHALL be treated as user-facing vocabulary. Renaming one is a breaking change.

#### Scenario: Error screen style
- **WHEN** the config error screen is shown
- **THEN** it uses fixed built-in styles and does not read the user theme

### Requirement: Search match style
`theme.toml` SHALL offer a `[search.match]` element with optional `fg`, `bg` and `modifiers` that styles the matched text of an active search in the messages pane. Its built-in default SHALL make a match stand out from body text, from the message cursor row and from a dimmed row.

#### Scenario: Themed match
- **WHEN** `theme.toml` sets `bg = "#ff8800"` on `search.match`
- **THEN** the matched text of an active search is drawn on that background

#### Scenario: Match on the cursor row
- **WHEN** a match is on the row under the message cursor
- **THEN** the match is still drawn in the match style and is distinguishable from the rest of the cursor row

### Requirement: Search results style
`theme.toml` SHALL offer the elements `[results.border]`, `[results.title]` and `[results.selected]`, each with optional `fg`, `bg` and `modifiers`, that style the border, the title and the selected row of the server search results list. Their built-in defaults SHALL keep the list readable and make the selected row stand out from the others.

#### Scenario: Themed selected row
- **WHEN** `theme.toml` sets `bg = "#334455"` on `results.selected`
- **THEN** the selected result is drawn on that background

#### Scenario: Defaults
- **WHEN** `theme.toml` does not mention `results`
- **THEN** the list is drawn with the built-in styles and the selected row is distinguishable from the rest

### Requirement: Reaction row style
`theme.toml` SHALL offer the elements `[messages.reactions]` for the reaction row and `[messages.reactions_own]` for the reactions the user gave, each with optional `fg`, `bg` and `modifiers`. The built-in defaults SHALL keep the row readable, make the user's own reactions stand out from the others, and not depend on the terminal drawing the emoji.

#### Scenario: Themed reaction row
- **WHEN** `theme.toml` sets `fg = "yellow"` on `messages.reactions`
- **THEN** the reaction row is drawn in that color

#### Scenario: Own reaction in the row
- **WHEN** `theme.toml` does not mention reactions and the user has reacted to a message
- **THEN** that reaction in the row is distinguishable from the others

### Requirement: Reactions popup style
`theme.toml` SHALL offer the elements `[reactions.border]`, `[reactions.title]`, `[reactions.name]`, `[reactions.users]` and `[reactions.own]`, each with optional `fg`, `bg` and `modifiers`, that style the border, the title, the shortcode column, the user list and the user's own entries of the reactions popup. Their built-in defaults SHALL keep the popup readable.

#### Scenario: Themed user list
- **WHEN** `theme.toml` sets `fg = "cyan"` on `reactions.users`
- **THEN** the usernames in the popup are drawn in that color

#### Scenario: Defaults
- **WHEN** `theme.toml` does not mention reactions
- **THEN** the popup is drawn with the built-in styles and the user's own entries are distinguishable

### Requirement: Reaction picker style
`theme.toml` SHALL offer the elements `[picker.border]`, `[picker.title]`, `[picker.input]`, `[picker.item]`, `[picker.selected]`, `[picker.own]`, `[picker.hint]`, `[picker.tab]`, `[picker.tab_current]`, `[picker.heading]` and `[picker.footer]`, each with optional `fg`, `bg` and `modifiers`, for the border, the title, the search line, an emoji cell, the selected cell, the entries the user already gave, the hint and empty-state text, a category tab, the tab of the current section, a section heading and the footer line. The defaults SHALL make the selected cell, the current tab and the user's own entries stand out without relying on colour.

#### Scenario: Themed selected row
- **WHEN** `theme.toml` sets `bg = "#334455"` on `picker.selected`
- **THEN** the selected result is drawn on that background

#### Scenario: Defaults
- **WHEN** `theme.toml` does not mention the picker
- **THEN** the picker is drawn with the built-in styles and the selected row is distinguishable from the others

#### Scenario: Themed tab
- **WHEN** `theme.toml` sets `fg = "#ffaa00"` on `picker.tab_current`
- **THEN** the tab of the current section is drawn in that colour

#### Scenario: Existing themes keep working
- **WHEN** a `theme.toml` written before these elements existed is loaded
- **THEN** it loads without error and the new elements use the built-in styles

### Requirement: Unread divider style
`theme.toml` SHALL offer the element `[messages.unread_divider]` for the unread divider line, with optional `fg`, `bg` and `modifiers`. The built-in default SHALL draw it in red, distinct from the date divider.

#### Scenario: Custom color
- **WHEN** `theme.toml` sets `fg = "yellow"` on `messages.unread_divider`
- **THEN** the unread divider is drawn in yellow

#### Scenario: Default
- **WHEN** `theme.toml` does not mention `messages.unread_divider`
- **THEN** the divider is red

### Requirement: Mention badge style
`theme.toml` SHALL offer the element `[sidebar.mention]` for the mention badge in the sidebar, with optional `fg`, `bg` and `modifiers`. The built-in default SHALL draw it in red and bold, distinct from the unread name.

#### Scenario: Styled badge
- **WHEN** `theme.toml` sets `fg = "yellow"` on `sidebar.mention`
- **THEN** the mention badge is drawn in yellow

#### Scenario: Default badge
- **WHEN** `theme.toml` does not mention `sidebar.mention`
- **THEN** the badge is red and bold

### Requirement: Thread style
`theme.toml` SHALL offer the elements `[messages.thread]` for the thread marker row, `[messages.thread_reply_hint]` for the `[thread]` tag at the start of a channel-visible reply, and `[thread_pane.border]` for the border of the thread pane, each with the options the other elements of its kind have. The built-in defaults SHALL keep the rows readable and distinguishable from the message body, and SHALL show which pane has focus the same way the other panes do.

#### Scenario: Themed marker
- **WHEN** `theme.toml` sets `fg = "cyan"` on `messages.thread`
- **THEN** the thread marker row is drawn in that color

#### Scenario: Defaults
- **WHEN** `theme.toml` does not mention threads
- **THEN** the marker row is readable and the focused pane's border differs from an unfocused one

#### Scenario: Unknown element
- **WHEN** `theme.toml` names `messages.threads`
- **THEN** the config error screen reports the unknown element

### Requirement: Thread unread style
`theme.toml` SHALL offer the elements `[sidebar.thread_badge]` for the thread badge, `[sidebar.thread_badge_mention]` for a thread badge with a mention, and `[messages.thread_unread]` for the marker row, thread list line and border label of unread threads, each with optional `fg`, `bg` and `modifiers`. The plain badge SHALL default to the style of the room's row and the unread style SHALL default to the red of the unread divider. The mention variant SHALL stand out from the plain badge.

#### Scenario: Themed badge
- **WHEN** `theme.toml` sets `fg = "magenta"` on `sidebar.thread_badge`
- **THEN** the thread badge is drawn in that color

#### Scenario: Defaults
- **WHEN** `theme.toml` does not mention these elements
- **THEN** the mention variant is distinguishable from the plain badge

#### Scenario: Unknown element
- **WHEN** `theme.toml` names `sidebar.thread_badges`
- **THEN** the config error screen reports the unknown element

### Requirement: Mention and channel styles
`theme.toml` SHALL offer the elements `[messages.mention]` for another user's `@name`, `[messages.mention_self]` for the user's own `@name`, `[messages.mention_group]` for `@here` and `@all`, and `[messages.channel]` for `#channel`, each with optional `fg`, `bg` and `modifiers`. The built-in defaults SHALL draw the four visibly different from the body text and from each other, with the user's own mention the most prominent.

#### Scenario: Styled mention
- **WHEN** `theme.toml` sets `fg = "yellow"` on `messages.mention`
- **THEN** another user's `@name` is drawn in yellow and the user's own is not

#### Scenario: Styled channel
- **WHEN** `theme.toml` sets `modifiers = ["underlined"]` on `messages.channel`
- **THEN** `#channel` references are underlined

#### Scenario: Defaults
- **WHEN** `theme.toml` does not mention these elements
- **THEN** the four kinds are drawn in their built-in styles, and the user's own mention stands out most

#### Scenario: Highlight on the cursor row
- **WHEN** a mention is on the cursor message's rows
- **THEN** it stays distinguishable from the surrounding text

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

### Requirement: Block markdown styles
`theme.toml` SHALL offer the elements `[messages.heading]`, `[messages.quote]`, `[messages.code_block]`, `[messages.rule]` and `[messages.list_marker]`, each with optional `fg`, `bg` and `modifiers`, for headings, the quote gutter, the lines of a fenced block, the horizontal rule and the bullet, number or checkbox of a list item. Their built-in defaults SHALL make each visibly different from the body text.

#### Scenario: Themed code block
- **WHEN** `theme.toml` sets `bg = "#222222"` on `messages.code_block`
- **THEN** the lines of a fenced block are drawn on that background

#### Scenario: Defaults
- **WHEN** no block element is set
- **THEN** a heading is bold, and a quote gutter, a rule, a list marker and a code block each differ from the body

### Requirement: Block markdown markers
`theme.toml` SHALL offer the marker strings `bullet` and `quote` in its marker table, for the bullet of an unordered list item and the gutter of a quote, defaulting to `•` and `│`. They SHALL follow the rules of the other markers: rejected when sanitizing would change them, and at most 4 columns wide.

#### Scenario: Another bullet
- **WHEN** `theme.toml` sets `bullet = "*"`
- **THEN** unordered items start with `*`

#### Scenario: Wide marker
- **WHEN** `quote` is wider than 4 columns
- **THEN** the config error screen reports it

### Requirement: Table styles
`theme.toml` SHALL offer the elements `[messages.table_header]`, for the header row of a table in a message, and `[messages.table_border]`, for the lines of its box, each with optional `fg`, `bg` and `modifiers`. Their built-in defaults SHALL make the header bold and the box lines visibly different from the body text.

#### Scenario: Themed header
- **WHEN** `theme.toml` sets `fg = "cyan"` on `messages.table_header`
- **THEN** the header row of a table is drawn in that color

#### Scenario: Themed border
- **WHEN** `theme.toml` sets `fg = "red"` on `messages.table_border`
- **THEN** the lines of a table's box, the line under the header included, are red

#### Scenario: Defaults
- **WHEN** no table element is set
- **THEN** the header row is bold and the box lines differ from the body

### Requirement: Link preview element
`theme.toml` SHALL offer the element `[messages.link_preview]` with optional `fg`, `bg` and `modifiers`, for the text of a link preview. Its built-in default SHALL be dim, so a preview reads as secondary to the message text. The title of a normal-mode card SHALL stay bold on top of it.

#### Scenario: Default
- **WHEN** `theme.toml` has no `[messages.link_preview]`
- **THEN** previews are drawn dim

#### Scenario: Custom color
- **WHEN** the user sets `[messages.link_preview]` with `fg = "cyan"`
- **THEN** preview text is drawn in cyan

#### Scenario: Invalid color
- **WHEN** `fg` is not a valid color
- **THEN** the error screen reports the element and the value

### Requirement: Presence elements
`theme.toml` SHALL offer the elements `[sidebar.presence_online]`, `[sidebar.presence_away]`, `[sidebar.presence_busy]` and `[sidebar.presence_offline]`, each with optional `fg`, `bg` and `modifiers`, for the presence dot of a direct message. Their built-in defaults SHALL be green, yellow, red and dim, so the four statuses are told apart without any configuration.

#### Scenario: Defaults
- **WHEN** `theme.toml` sets none of them
- **THEN** the dot is green for online, yellow for away, red for busy and dim for offline

#### Scenario: Custom color
- **WHEN** the user sets `[sidebar.presence_online]` with `fg = "cyan"`
- **THEN** the online dot is drawn in cyan

#### Scenario: Invalid color
- **WHEN** `fg` of a presence element is not a valid color
- **THEN** the error screen reports the element and the value

### Requirement: Presence marker
`theme.toml` SHALL offer the marker strings `presence`, defaulting to `●`, for the dot of a direct message whose user is online, away or busy, and `presence_offline`, defaulting to `○`, for an offline user. They SHALL follow the rules of the other markers: rejected when sanitizing would change them, and at most 4 columns wide. The status SHALL also be told by the element's style, so ASCII markers such as `*` and `o` still work.

#### Scenario: Default
- **WHEN** `theme.toml` has no `presence` marker
- **THEN** the dot is `●`

#### Scenario: Hollow offline default
- **WHEN** `theme.toml` has no `presence_offline` marker
- **THEN** an offline user's dot is `○`

#### Scenario: ASCII fallback
- **WHEN** the user sets `presence` to `*` and `presence_offline` to `o`
- **THEN** DM rows show `*` in the status's style, and `o` for an offline user

#### Scenario: Wide marker
- **WHEN** the `presence` or `presence_offline` marker is wider than 4 columns
- **THEN** the config error screen reports it

### Requirement: Presence styles apply to message authors too
The `sidebar.presence_online`, `sidebar.presence_away`, `sidebar.presence_busy` and `sidebar.presence_offline` elements and the `presence` and `presence_offline` markers SHALL style the dot after a message author exactly as they style the dot of a direct message in the sidebar. No new key is added.

#### Scenario: Custom colour
- **WHEN** the user sets `[sidebar.presence_busy]` with `fg = "magenta"`
- **THEN** the busy dot is magenta in the sidebar and after a busy author's name

#### Scenario: ASCII markers
- **WHEN** the user sets `presence` to `*` and `presence_offline` to `o`
- **THEN** the dots after authors are `*` and `o`, and the reserved compact column is as wide as the wider of the two

### Requirement: theme.toml is the rockettui theme
`theme.toml` SHALL keep its format and every existing rule, and SHALL define the theme named `rockettui`. It SHALL apply only while that theme is active. A `theme.toml` written before the gallery existed SHALL load unchanged.

#### Scenario: Existing file
- **WHEN** a `theme.toml` from before the gallery is loaded and no other theme is chosen
- **THEN** it loads without error and looks as it did before

### Requirement: Gallery names are vocabulary
Built-in theme names SHALL be treated as user-facing vocabulary because `config.toml` stores them. Renaming or removing one SHALL be a breaking change.

#### Scenario: Stored name
- **WHEN** `config.toml` has `theme = "nord"` from an earlier version
- **THEN** the same theme is selected after an upgrade
