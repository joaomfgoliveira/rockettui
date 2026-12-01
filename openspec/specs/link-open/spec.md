# link-open Specification

## Purpose

Lets the user open a link of the message under the cursor from the keyboard with their own program, after seeing where it really goes, and only for the kinds of link that are safe to open.

## Requirements

### Requirement: The links of a message
The links of a message SHALL be its markdown links `[text](url)` and `<url|text>` and its bare `scheme://` URLs, found in paragraphs, quotes, list items, headings and table cells of an ordinary message, in the order they appear. A link whose target is the same as an earlier one SHALL be listed once. The text of code spans and of fenced blocks SHALL NOT be searched. A link with no text, `[](url)`, SHALL be listed by its URL.

#### Scenario: Several kinds
- **WHEN** a message says `see [docs](https://example.com/d) and https://example.org/x`
- **THEN** it has two links, in that order

#### Scenario: In a list and a table
- **WHEN** a list item and a table cell each hold a link
- **THEN** both are links of the message

#### Scenario: Code is literal
- **WHEN** a URL appears in a code span or a fenced block
- **THEN** it is not a link of the message

#### Scenario: Same target twice
- **WHEN** two links have the same URL
- **THEN** it is listed once

### Requirement: Open a link
The Normal-mode action `open_link` SHALL, on a message that has links, show a picker of them in the messages pane. The picker SHALL always be shown, also for one link, and SHALL list each link's text and its target. A message with no link SHALL show a status notice and change nothing, and another pane or Insert mode SHALL do nothing.

#### Scenario: One link
- **WHEN** the cursor message has one link and the user presses `gx`
- **THEN** a picker with that link, its text and its target, is shown and nothing opens until `Enter`

#### Scenario: Text that hides the target
- **WHEN** a message says `[github.com](https://evil.example/login)`
- **THEN** the picker shows `github.com` and `https://evil.example/login`

#### Scenario: No link
- **WHEN** the cursor message has no link and the user presses `gx`
- **THEN** a status notice says there is nothing to open and nothing else changes

#### Scenario: Not in the messages pane
- **WHEN** the user presses `gx` with another pane focused or in Insert mode
- **THEN** nothing happens

### Requirement: The link picker
In the picker, the motion keys of the active keymap (`j` and `k` by default) SHALL move the choice, `Enter` SHALL open the chosen link with the user's own program, and `Esc`, `q` or `Ctrl-c` SHALL close the picker without opening anything. Another key SHALL do nothing while it is open.

#### Scenario: Choosing
- **WHEN** the picker lists three links and the user presses `j`, `j` and `Enter`
- **THEN** the third link opens

#### Scenario: Closing
- **WHEN** the user presses `Esc` in the picker
- **THEN** it closes and nothing opens

#### Scenario: Other keys
- **WHEN** the user presses `dd` or `i` in the picker
- **THEN** nothing happens to any message and the mode does not change

### Requirement: What may be opened
Only a link whose scheme is `http`, `https` or `mailto` SHALL be offered and opened, the scheme compared without regard to case. A URL SHALL be refused when it holds a space, a control character or an invisible or direction-changing character, or is longer than 2048 bytes, and an `http` or `https` URL SHALL have a host. A refused link SHALL NOT be listed. When a message has links but none may be opened, the status notice SHALL say so.

#### Scenario: Other scheme
- **WHEN** a message says `[x](javascript:alert(1))` or `[x](file:///etc/passwd)`
- **THEN** the link is not listed and cannot be opened

#### Scenario: Mail
- **WHEN** a message says `[write](mailto:a@example.com)`
- **THEN** the link is listed and can be opened

#### Scenario: Hostile target
- **WHEN** a URL holds a line break, an escape character or a right-to-left override
- **THEN** it is not listed

#### Scenario: Only refused links
- **WHEN** every link of a message is refused
- **THEN** a status notice says that none can be opened

### Requirement: The program is run safely
The program SHALL be run directly with its configured arguments followed by the URL as the last argument, and never through a shell. Its standard input, output and error SHALL be detached from the terminal, and the client SHALL NOT wait for it to finish before taking input.

#### Scenario: Arguments
- **WHEN** the program is `["firefox", "--new-tab"]` and the link is `https://example.com`
- **THEN** it runs `firefox --new-tab https://example.com`, directly

#### Scenario: Shell characters
- **WHEN** a URL holds `;`, `&` or `$(...)`
- **THEN** it reaches the program as one argument and nothing is run by a shell

#### Scenario: Window program
- **WHEN** the program opens its own window
- **THEN** the client's terminal is not disturbed

### Requirement: The program does not start
A program that cannot be started, or that exits with an error right away, SHALL give a status notice that does not hold the URL or any server text, and the client SHALL go on. The URL SHALL NOT be put in the program's environment, and nothing from the user's credentials SHALL be in its arguments.

#### Scenario: Program not installed
- **WHEN** the configured program does not exist
- **THEN** a status notice says the program could not be started and the client goes on

#### Scenario: Nothing of the user's
- **WHEN** the program is started
- **THEN** its arguments are the configured arguments and the URL, and nothing from the user's credentials

### Requirement: Links are never logged
A status notice, a log line or the `Debug` output of the picker or of the action that opens a link SHALL NOT hold a URL or the text of a link. The URL SHALL be drawn only in the picker.

#### Scenario: Notices
- **WHEN** a link opens, fails to open or is refused
- **THEN** the status notice uses fixed words without the URL

#### Scenario: Debug output
- **WHEN** the picker or the open-link effect is printed with `Debug`
- **THEN** only the number of links is shown
