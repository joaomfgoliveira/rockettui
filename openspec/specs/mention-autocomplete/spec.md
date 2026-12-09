# mention-autocomplete Specification

## Purpose

Lets the user mention a person or point at a room from the keyboard: typing `@` or `#` in Insert mode opens a box already searching, and choosing an entry writes the mention into the draft where the sigil was.

## Requirements

### Requirement: A sigil opens the mention box
Typing `@` or `#` in Insert mode SHALL put the character in the draft and open the mention box above the input bar, in the searching state with an empty search, when the character could start a mention. `@` opens the box of people, `#` the box of rooms. The box SHALL work in the room's input bar, in a thread's input bar and while editing a message. A paste SHALL NOT open it. At most one box (this one or the emoji box) SHALL be open at a time.

#### Scenario: At opens people
- **WHEN** the user is in Insert mode and types `@` at the start of the draft or after a space
- **THEN** the draft holds `@`, the box of people is open above the input bar and the cursor is on its search line

#### Scenario: Hash opens rooms
- **WHEN** the user types `#` after a space
- **THEN** the draft holds `#` and the box of rooms is open

#### Scenario: Thread and edit
- **WHEN** the user types `@` in a thread's input bar or while editing a message
- **THEN** the box opens above that bar, offering the people of the room the thread or message belongs to

#### Scenario: Paste
- **WHEN** the user pastes text that holds an `@` or a `#`
- **THEN** the box does not open

### Requirement: Sigils that do not open the box
A sigil SHALL NOT open the box when the character before it is a letter or digit, when it is the same sigil, or when the cursor is inside inline code or a fenced block (an odd number of backticks before it).

#### Scenario: Email
- **WHEN** the user types `bob@example.com`
- **THEN** the box does not open

#### Scenario: Code
- **WHEN** the user types `@` after an opening backtick that is not closed yet
- **THEN** the box does not open

#### Scenario: Doubled sigil
- **WHEN** the user types `@@`
- **THEN** the box opens on the first `@` only

#### Scenario: After punctuation
- **WHEN** the user types `(@` or `,#`
- **THEN** the box opens

### Requirement: What is typed goes to the search
While the box is open, letters, digits, `_` and `-` SHALL be added to its search and not to the draft, so `j` and `k` are text, and the entries SHALL follow at once. `.` SHALL be added to the search of the box of people and of rooms only while the search with it still has an entry, and otherwise SHALL be treated as a character that is not part of a name. `Backspace` SHALL delete a character of the search. `<C-n>`, `<C-p>`, the arrows, `<Tab>` and `<S-Tab>` SHALL move the selection. No key SHALL reach the keymap.

#### Scenario: Typing searches
- **WHEN** the user types `@` and then `bo`
- **THEN** the search holds `bo`, the entries are those that match it and the draft holds only `@`

#### Scenario: Move and pick
- **WHEN** the user types `@bo`, presses `<Down>` and then `Enter`
- **THEN** the second entry is put in the draft

#### Scenario: Dot in a name
- **WHEN** the room has a member `ana.silva` and the user types `@ana.`
- **THEN** the search holds `ana.` and `ana.silva` is an entry

#### Scenario: Dot ends a sentence
- **WHEN** the user types `@bob.` and no entry matches `bob.`
- **THEN** the box closes and the draft holds `@bob.` with the text typed in the search after the `@`

#### Scenario: Empty search
- **WHEN** the user types `@` and presses `Enter` at once
- **THEN** the selected entry, the first one, is put in the draft

### Requirement: Choosing puts the mention in the draft
`Enter` SHALL replace the typed sigil with the selected entry, written as the sigil and the name, followed by one space unless the character after the cursor is already whitespace, and close the box, leaving the user in Insert mode with the cursor after the mention (and the space that was added). When nothing matches, `Enter` SHALL close the box and change nothing else.

#### Scenario: Person
- **WHEN** the draft is `thanks ` plus `@` and the user picks the member `bob`
- **THEN** the draft is `thanks @bob ` and the cursor is after the space

#### Scenario: Room
- **WHEN** the draft is `see #` and the user picks the room `dev-chat`
- **THEN** the draft is `see #dev-chat `

#### Scenario: Group mention
- **WHEN** the user picks `here`
- **THEN** the draft holds `@here `

#### Scenario: In the middle of a draft
- **WHEN** the draft is `a @ b` with the cursor after the `@` and the user picks `bob`
- **THEN** the draft is `a @bob b`, with the cursor right after `@bob`

#### Scenario: No match
- **WHEN** the search matches nothing and the user presses `Enter`
- **THEN** the box closes and the draft keeps its sigil

### Requirement: Who the box of people offers
The box of people SHALL offer the members of the open room (or, in a thread bar or while editing, of that thread's or message's room), `@here` and `@all`, and SHALL NOT offer the user's own name. A person SHALL be matched by username and by real name, without regard to case. When the member list is not known, because it is on its way, could not be had or the room does not allow it, the box SHALL offer the people who wrote the messages loaded for that room instead, and SHALL NOT show an error. When the member list arrives while the box is open, the entries SHALL be replaced and the selected entry SHALL stay selected if it is still offered.

#### Scenario: Room members
- **WHEN** the room has the members `bob`, `carol` and the user, and the user types `@`
- **THEN** `bob`, `carol`, `here` and `all` are offered and the user's own name is not

#### Scenario: Real name
- **WHEN** the member `bob` has the real name `Roberto Dias` and the user types `@rob`
- **THEN** `bob` is an entry, shown with its real name

#### Scenario: Members not known
- **WHEN** the member list could not be had and `carol` wrote one of the loaded messages
- **THEN** the box offers `carol`, `here` and `all` and shows no error

#### Scenario: List arrives
- **WHEN** the box is open on the people of the history and the member list arrives with more people
- **THEN** the entries now include the members and the selected entry is the same one as before

#### Scenario: Direct message
- **WHEN** the open room is a direct message with `bob`
- **THEN** the box offers `bob`, `here` and `all`

### Requirement: Which rooms the box of rooms offers
The box of rooms SHALL offer the rooms of the user's sidebar that are not direct messages, matched by name without regard to case, and SHALL NOT offer a room the user is not subscribed to. It SHALL NOT join any room.

#### Scenario: Subscribed rooms
- **WHEN** the sidebar has `#dev-chat`, `#ops` and a direct message with `bob` and the user types `#`
- **THEN** `dev-chat` and `ops` are offered and `bob` is not

#### Scenario: Not subscribed
- **WHEN** a public room the user has not joined is not in the sidebar
- **THEN** it is not offered

### Requirement: Order of the entries
Entries that match the search SHALL be ordered with `here` and `all` first (only when they match), then by how well they match (the name begins with the search, then a word of the real name begins with it, then it appears inside the name), then by how recently the person wrote in the open room, then alphabetically. Rooms SHALL be ordered by how well they match, then by recent activity (newest first), then alphabetically.

#### Scenario: Group first
- **WHEN** the user types `@` with an empty search
- **THEN** `here` and `all` are the first two entries

#### Scenario: Prefix before inside
- **WHEN** the members are `anabela` and `joana` and the user types `@ana`
- **THEN** `anabela` comes before `joana`

#### Scenario: Recent speakers first
- **WHEN** `carol` wrote more recently than `bob` and the search is empty
- **THEN** `carol` comes before `bob`

### Requirement: Each kind is drawn in its own style
Each entry SHALL be drawn in the style of its kind, using the theme elements that already style mentions in text: another person in `messages.mention`, `@here` and `@all` in `messages.mention_group` and a room in `messages.channel`. No new theme element SHALL be added, so a user's `theme.toml` changes the box the way it changes the text. The selected entry SHALL stand out from the others in any theme. A real name SHALL be drawn dimmer than the username it belongs to.

#### Scenario: Three kinds, three styles
- **WHEN** the box of people shows `bob`, `here` and `all`
- **THEN** `bob` is drawn in the person style and `here` and `all` in the group style, which differ

#### Scenario: Rooms
- **WHEN** the box of rooms shows `dev-chat`
- **THEN** it is drawn in the channel style

#### Scenario: Theme override
- **WHEN** `theme.toml` sets `fg = "yellow"` on `messages.mention`
- **THEN** the people in the box are drawn yellow

### Requirement: A character that is not part of a name falls through
A typed character that cannot be part of a name (a space, punctuation, a second sigil, and `.` as above), other than the keys named above, SHALL close the box and be put in the draft after what had been typed in the search, as if the box had never opened.

#### Scenario: Plain at-sign
- **WHEN** the user types `@` and then a space
- **THEN** the box closes and the draft holds `@ `

#### Scenario: Name then space
- **WHEN** the user types `@` then `bob` and then a space
- **THEN** the box closes and the draft holds `@bob `

#### Scenario: Paste
- **WHEN** the user pastes text with a space while the box is open
- **THEN** the box closes and the draft receives what was typed in the search followed by the pasted text

### Requirement: Leaving the box without choosing
`Esc` and `<C-c>` SHALL close the box, leave the sigil in the draft and keep the user in Insert mode; what was typed in the search SHALL NOT go to the draft. `Backspace` on an empty search SHALL close the box and delete the sigil.

#### Scenario: Escape
- **WHEN** the user types `@bo` and presses `Esc`
- **THEN** the box closes, the draft holds `@` and the mode is still Insert

#### Scenario: Backspace takes the sigil back
- **WHEN** the user types `@` and presses `Backspace`
- **THEN** the box closes and the draft is as it was before the sigil

#### Scenario: Backspace in a search
- **WHEN** the user types `@bo` and presses `Backspace`
- **THEN** the search holds `b` and the box stays open

### Requirement: The box does not hide the draft
The box SHALL be drawn above the input bar it belongs to, ending at the bar's top edge, so the draft stays visible. It SHALL keep one steady height while open and SHALL be usable at the smallest supported size. When nothing matches it SHALL say so instead of being empty.

#### Scenario: Draft visible
- **WHEN** the box is open
- **THEN** the input bar and its draft are drawn below it

#### Scenario: Small terminal
- **WHEN** the terminal is at the smallest supported size
- **THEN** the box is drawn inside the screen and shows its title and the search line

#### Scenario: Nothing matches
- **WHEN** the search matches no entry
- **THEN** the box says that nothing matches

### Requirement: The member list is fetched once and kept
The first time the box of people opens for a room, the client SHALL ask the server for that room's members and keep the answer for that room for a few minutes. It SHALL NOT ask again while the answer is kept or while a request for that room is on its way, and SHALL NOT make a request on any key typed in the search. A room whose request failed SHALL NOT be asked again for the same few minutes, and the failure SHALL NOT be shown. The request SHALL carry the room and paging numbers and nothing the user typed, and the list SHALL be bounded in the number of people read, whatever the server says it has.

#### Scenario: Once per room
- **WHEN** the user opens the box of people twice in the same room within a few minutes
- **THEN** one request was made

#### Scenario: Typing makes no request
- **WHEN** the user types `@` and then four letters
- **THEN** no request is made after the first

#### Scenario: Failure is quiet and not repeated
- **WHEN** the request fails
- **THEN** no error is shown, the box offers the history's people, and opening the box again soon after makes no new request

#### Scenario: Huge room
- **WHEN** the server reports more members than the limit
- **THEN** only up to the limit are read and kept, and the box still works

#### Scenario: Refreshed later
- **WHEN** the kept list is older than a few minutes and the box of people opens
- **THEN** the old list is offered at once and a new request replaces it when it arrives

### Requirement: Names stay private
Usernames, real names and room names in the box, in the member list and in the request SHALL NOT be written to logs or to any `Debug` or `Display` output, and a failure SHALL NOT carry them.

#### Scenario: Debug output
- **WHEN** the member list or the answer that carries it is formatted with `Debug`
- **THEN** no username or real name appears in the output, only a count

#### Scenario: Hostile name
- **WHEN** a member's name holds control characters or a terminal escape sequence
- **THEN** the box draws it sanitized, and a name that is not a valid mention name is not offered

### Requirement: Presence dot in the box of people
While author dots are on (see `configuration`), each person in the box of people SHALL show a presence dot after the name, in one column that starts after the widest name of all the entries and ends before the real name, when the person's status is known. The dot SHALL be the one the sidebar uses for the same status: the same markers and the same four styles, hollow for offline. `@here` and `@all` SHALL never show a dot. The box of rooms SHALL show no dot and have no such column.

#### Scenario: Online person
- **WHEN** `alice` is online and the box of people lists her
- **THEN** her entry reads the name, then the dot in the online style, then her real name

#### Scenario: Offline person
- **WHEN** `bob` is offline
- **THEN** his entry shows the hollow dot in the offline style

#### Scenario: Group entries
- **WHEN** the box lists `here` and `all`
- **THEN** neither has a dot

#### Scenario: Rooms
- **WHEN** the user types `#`
- **THEN** the box of rooms shows no dot and no extra column

### Requirement: The dot cell is reserved for every person
While author dots are on, every entry of the box of people, including `@here`, `@all` and people whose status is not known, SHALL reserve the cell of the dot, plus one space, so the real names line up in one column and nothing moves when a status arrives or changes. The width SHALL come from the theme's presence markers, as in the sidebar. A box too narrow for the widest name and the cell SHALL leave the cell out and be drawn as without dots.

#### Scenario: Mixed entries
- **WHEN** the box lists a person with a known status, one with none, and `here`
- **THEN** all their real names, where they have one, start in the same column

#### Scenario: Status arrives
- **WHEN** the status of a listed person arrives while the box is open
- **THEN** the dot appears and no text moves

#### Scenario: Narrow box
- **WHEN** the box is too narrow for the widest name and the dot cell
- **THEN** no dot is drawn and the entries are as they were without dots

### Requirement: The selected entry keeps the dot's style
The selected entry SHALL be reversed as before, but its dot SHALL keep the style of its status, so the status can still be told on the selected row.

#### Scenario: Selected person
- **WHEN** the selected entry is a busy person
- **THEN** the rest of the row is reversed and the dot is in the busy style

### Requirement: Live dots in the box
While the box of people is open, a status change reported by the server SHALL redraw the dot of that person without any key press, SHALL NOT change which entries are offered, their order or the selected entry, and SHALL NOT change the number of rows.

#### Scenario: Goes away while open
- **WHEN** the box is open and the server reports that a listed person is away
- **THEN** that entry's dot changes to the away style and the selection stays where it was
