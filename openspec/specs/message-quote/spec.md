# message-quote Specification

## Purpose

Shows the message another message quotes, and lets the user quote a message from the keyboard, in the room and in a thread, so a channel reply keeps its context.

## Requirements

### Requirement: The quote is carried on messages
The client SHALL keep, for a message that carries a quote attachment (`message_link`, `author_name` and `text`), the quoted author, the quoted text and the link to the quoted message, when the server reports them. A message with no quote attachment, or whose attachment lacks the quoted text or author, SHALL be shown as before. The quoted text, author and link SHALL NOT be printed, logged or formatted into an error.

#### Scenario: Message with a quote
- **WHEN** a message arrives, from history or live, with a quote attachment that reports an author, a text and a link
- **THEN** the message keeps them

#### Scenario: Incomplete attachment
- **WHEN** a message arrives with an attachment that has a link but no text
- **THEN** it is drawn as a message without a quote

#### Scenario: Debug output
- **WHEN** a message with a quote is formatted with `Debug`
- **THEN** no author, text or link appears

### Requirement: The quote is drawn above the body
A message with a quote SHALL be drawn with the quoted author and the quoted text on rows above its own body, marked as a quote, in the compact and the two-line layouts, in the main flow and in the thread pane. The quoted text SHALL be plain text, wrapped to the message width and cut after three rows with `...`. A message without a quote SHALL be drawn exactly as before.

#### Scenario: Quote in the main flow
- **WHEN** bob's message quotes alice saying `deploy at 5`
- **THEN** rows above bob's text show alice and `deploy at 5` as a quote

#### Scenario: Long quote
- **WHEN** the quoted text needs more than three rows
- **THEN** three rows are drawn and the last ends with `...`

#### Scenario: Both layouts
- **WHEN** `message_layout` is `compact`, then `two_line`
- **THEN** the quote rows are above the body in both, aligned with the body

#### Scenario: Thread pane
- **WHEN** a reply in the open thread carries a quote
- **THEN** the pane draws it the same way

### Requirement: The quote link is not shown in the body
A message that carries a quote SHALL NOT show the link the server keeps at the start of its text for that quote. The link SHALL be taken off the body only when it is the same link as the quote's own, with the space after it, and SHALL NOT be listed among the message's links for opening. Any other link in the text SHALL stay.

#### Scenario: Quoting message
- **WHEN** a message's text is a quote link followed by `agreed` and it has the matching quote
- **THEN** the body shows `agreed` with no leading link or blank

#### Scenario: Other link
- **WHEN** the text also holds a link to another page
- **THEN** that link is drawn and can be opened as usual

#### Scenario: No matching quote
- **WHEN** a message starts with a link but has no quote attachment
- **THEN** the body is drawn as before

### Requirement: Quote rows belong to their message
The quote rows SHALL be highlighted with their message when the cursor is on it, and SHALL NOT change the cursor, the scrolling or the row count of any other message.

#### Scenario: Cursor on a quoting message
- **WHEN** the cursor is on a message with a quote
- **THEN** the highlight covers the quote rows and the body

#### Scenario: Neighbours
- **WHEN** a message gets a quote
- **THEN** only its own height changes

### Requirement: Quoting a message
The key bound to `quote_message` in Normal mode, with the message pane or the thread pane focused, SHALL make the message under the cursor the quote of the draft that pane writes to, and move focus to its input bar in Insert mode. On a system message, a deleted message or in an encrypted room it SHALL refuse with a status message and change nothing. Quoting again SHALL replace the pending quote of that draft.

#### Scenario: Quote from the room
- **WHEN** the cursor is on bob's message in the message pane and the user presses `gq`
- **THEN** the room's input bar is focused in Insert mode and its title says it is quoting `@bob`

#### Scenario: Quote from the thread pane
- **WHEN** the thread pane is focused with the cursor on a reply and the user presses `gq`
- **THEN** the thread's input bar is focused in Insert mode, quoting that reply

#### Scenario: System message
- **WHEN** the cursor is on a system message and the user presses `gq`
- **THEN** nothing is quoted and the status bar says it cannot be quoted

#### Scenario: Replace
- **WHEN** a quote is pending and the user quotes another message
- **THEN** the title names the new author and the first quote is gone

### Requirement: Cancelling a quote
In Insert mode, the key bound to `cancel_quote` SHALL drop the pending quote of the draft the input bar writes to and keep its text. With no quote pending it SHALL do nothing. `Esc` SHALL leave Insert mode as usual and keep the quote.

#### Scenario: Cancel
- **WHEN** a quote is pending, the text is `ok` and the user presses `<C-q>`
- **THEN** the title no longer says it is quoting and the text is still `ok`

#### Scenario: Leave and return
- **WHEN** the user presses `Esc` and later `i` again
- **THEN** the quote and the text are still there

### Requirement: A quote belongs to its draft
A pending quote SHALL belong to the draft it was made for: a room's input or one thread's reply. Switching rooms, switching between the room input and a thread reply, closing the pane or opening another thread SHALL keep each quote with its draft and SHALL NOT move one to another. Quotes SHALL stay in memory only and SHALL NOT be written to disk or logged. A draft with a quote and no text SHALL keep the quote and SHALL NOT be sent.

#### Scenario: Two drafts
- **WHEN** the user has a quote pending in the room input and another in a thread reply and closes the pane
- **THEN** the room input still holds its quote and reopening the thread brings back the other

#### Scenario: Other room
- **WHEN** a quote is pending, the user opens another room and returns
- **THEN** the quote is pending again

#### Scenario: Empty text
- **WHEN** a quote is pending, the text is empty and the user presses `Enter`
- **THEN** nothing is sent and the quote is kept

### Requirement: Sending a quote
`Enter` with a quote pending SHALL send the typed text with the quoted message's permalink in front of it, as `[ ](permalink) text`, so the server stores the message as a quote and every client draws it. The draft SHALL never show the permalink, and the pending quote SHALL be cleared when the send starts.

#### Scenario: Send in the room
- **WHEN** the user quotes bob's message, types `agreed` and presses `Enter`
- **THEN** a row `agreed` appears at the bottom with bob's quote above it, and after the confirmation it is the same row

#### Scenario: Send in a thread
- **WHEN** the user quotes a reply in the thread pane and sends `yes`
- **THEN** the reply is sent to that thread with the quote and appears in the pane

#### Scenario: Cleared
- **WHEN** the message has been sent
- **THEN** the next message in the same draft has no quote unless the user quotes again

### Requirement: The permalink comes from the server's own address
The permalink SHALL be built from the server's `Site_Url` setting, read as a normal user, and the quoted message's room and id, and never from the address the client connects to. When `Site_Url` is not known, the send SHALL be refused with a status message and the draft text and the quote SHALL be kept.

#### Scenario: Site address differs from the connection
- **WHEN** the client connects to one address and the server's `Site_Url` is another
- **THEN** the permalink starts with `Site_Url`

#### Scenario: No site address
- **WHEN** the server's `Site_Url` is not known to the client
- **THEN** nothing is sent, the status bar says why, and the text and the quote are kept

### Requirement: A quote send is a send
A message sent with a quote SHALL follow every rule of any send: optimistic row, confirmation in place, the per-room ordered queue, failed and unconfirmed states, retry and discard, reconciliation with the incoming copy and the quit warning. The optimistic row SHALL show the quote, and a retry SHALL carry the same quote.

#### Scenario: Optimistic row
- **WHEN** the user sends a quoting message
- **THEN** the row appears at once with its quote

#### Scenario: Failed send
- **WHEN** the send fails and the user retries it
- **THEN** the retry carries the same quote

### Requirement: Editing a quoting message
Editing the user's own message that has a quote SHALL change its text only. The edit input SHALL hold the message's own text without the quote link, and the saved text SHALL carry the same link in front of it, so the message keeps its quote.

#### Scenario: Edit text
- **WHEN** the user edits their message that quotes bob and saves a new text
- **THEN** the message shows the new text and still quotes bob

#### Scenario: Edit input
- **WHEN** the user starts editing it
- **THEN** the input holds only the text, with no link
