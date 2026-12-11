# message-sending Specification

## Purpose

Defines how users compose and send messages to the open room, how delivery states are shown and recovered, and how undelivered messages affect quitting.

## Requirements

### Requirement: Optimistic send
Pressing `Enter` in Insert mode SHALL clear the input, stay in Insert mode and append the message immediately as a pending row marked "sending". Empty or whitespace-only input SHALL NOT be sent. The newline key keeps its separate, rebindable binding.

#### Scenario: Send
- **WHEN** the user types text and presses `Enter`
- **THEN** a pending row appears authored by the user's own username and the input is empty

### Requirement: Confirmation in place
On success the pending row SHALL be replaced by the server message in the same position, without refetching history. The client SHALL supply the message id so that a later realtime echo of the same message is not duplicated.

#### Scenario: Sent
- **WHEN** the server accepts the message
- **THEN** the "sending" marker disappears and the row stays in place

### Requirement: Per-room ordered queue
Sends SHALL be serialized per room with at most one in flight, preserving order. A failed or unconfirmed message SHALL NOT block later queued messages.

#### Scenario: Slow network
- **WHEN** the user sends three messages quickly
- **THEN** they are delivered in order

### Requirement: Failed and unconfirmed
A rejected send (4xx, unreachable, TLS) SHALL mark the row "failed". A timeout, lost connection, 5xx answer or unreadable or oversized answer SHALL mark it "unconfirmed", since the server may have stored it. Either outcome SHALL show a fixed status-bar error, never server text or message body; the unconfirmed text says the message may not have been sent.

#### Scenario: Server error
- **WHEN** the server answers 500
- **THEN** the row is marked unconfirmed

### Requirement: Retry and discard
In Normal mode with the messages pane focused, `r` on the failed or unconfirmed row under the cursor SHALL retry it, and `dd` (the `delete_message` action, see `message-editing`) SHALL discard it; `discard_send` remains a bindable action that only discards. Both are rebindable. A retry SHALL first check whether the server already has the message and SHALL NOT resend if it does, and if the resend errors SHALL check once more before marking it failed or unconfirmed.

#### Scenario: Already delivered
- **WHEN** the user retries an unconfirmed message the server already stored
- **THEN** it is marked sent and not posted again

#### Scenario: Discard a failed row
- **WHEN** the user presses `dd` on a failed message
- **THEN** it is removed locally with no prompt and no request to the server

### Requirement: Reconciliation with incoming messages
A message arriving with an id already known SHALL be ignored when that message is sent, and SHALL replace and confirm the row when it is still pending.

#### Scenario: Echo of own message
- **WHEN** the same id arrives for an already sent message
- **THEN** nothing changes

### Requirement: Send guards
Sending in an encrypted room SHALL be refused with an "encrypted, not supported" status message. Sending with no room open SHALL show a "No room open" error. The app SHALL NOT pre-check permissions, and rejections SHALL surface as a failed row.

#### Scenario: Encrypted room
- **WHEN** the user sends in an encrypted room
- **THEN** nothing is sent and the status bar shows the refusal

### Requirement: Drafts
Each room SHALL keep its own draft in memory (not on disk), restored when switching back to the room.

#### Scenario: Switch rooms
- **WHEN** the user leaves a half-typed message and returns
- **THEN** the draft is restored

### Requirement: Quit warning
If any message in any room is queued, sending, failed or unconfirmed, `:q` SHALL show a one-line warning with the count of undelivered messages (never their text) and not quit. A repeated `:q`, or `:q!`, SHALL quit. Any other command SHALL disarm the warning; an empty command line leaves it armed. `:reconnect` SHALL NOT affect sends.

#### Scenario: Undelivered quit
- **WHEN** a message is failed and the user runs `:q`
- **THEN** a warning is shown and the app stays open, and a second `:q` quits

### Requirement: Own username
The logged-in username SHALL be fetched once per connection and on `:reconnect`, kept in memory only, and used as author of pending rows. Until it is known, pending rows use a placeholder author that is renamed when it arrives; a failed fetch leaves it unset.

#### Scenario: Reconnect
- **WHEN** the user runs `:reconnect`
- **THEN** the username is fetched again

### Requirement: Edits and deletes are not sends
An edit or a delete of an existing message SHALL NOT enter the per-room send queue, SHALL NOT change the send state of any message, and SHALL NOT wait for or hold back queued sends.

#### Scenario: Edit while a send is in flight
- **WHEN** the user saves an edit while a message of the same room is being sent
- **THEN** the edit request goes out without waiting and the send queue is unaffected

### Requirement: Thread replies are sends
A reply to a thread SHALL be sent with the same rules as any message: optimistic row, confirmation in place, the per-room ordered queue, failed and unconfirmed states, retry and discard, reconciliation with the incoming copy, the send guards and the quit warning. A reply SHALL carry its thread. Replies and room messages of the same room SHALL share one queue so their order is kept.

#### Scenario: Ordered with room messages
- **WHEN** the user sends a room message and then a thread reply in the same room
- **THEN** they reach the server in that order

#### Scenario: Reconcile
- **WHEN** the live copy of a pending reply arrives
- **THEN** the pending row in the pane is confirmed in place, not duplicated

#### Scenario: Encrypted room
- **WHEN** the user replies in an encrypted room
- **THEN** nothing is sent and the status bar shows the refusal

### Requirement: Send pasted images
Pressing `Enter` on a draft that holds attachment chips (pasted images or attached files, see `file-attach`) SHALL upload each one, in chip order, as a file upload to the open room (or the thread the input is aimed at). The draft text, chips removed, SHALL be the caption of the first upload. A draft with only chips SHALL be sent; a draft with no text and no chips SHALL NOT.

#### Scenario: Text and one image
- **WHEN** the draft is `look [Image #1]` and the user presses `Enter`
- **THEN** one pending row appears, the image is uploaded with the caption `look`, and the input is empty

#### Scenario: Image only in a thread
- **WHEN** the input is aimed at a thread and the draft holds one chip
- **THEN** the image is uploaded as a reply to that thread

#### Scenario: Upload refused
- **WHEN** the server rejects the upload
- **THEN** the row is marked failed with the fixed status-bar error, and `r` retries it with the same image

#### Scenario: Encrypted room
- **WHEN** the user sends images in an encrypted room
- **THEN** nothing is sent and the status bar shows the refusal, and the draft keeps its images

#### Scenario: Attached file with a caption
- **WHEN** the draft is `the report ` followed by a chip for `report.pdf` and the user presses `Enter`
- **THEN** one pending row appears and `report.pdf` is uploaded with the caption `the report`

#### Scenario: Files and images mixed
- **WHEN** the draft holds a file chip and then an image chip
- **THEN** two uploads are queued in that order, the first carrying the caption

#### Scenario: Retry rereads the file
- **WHEN** a failed file upload is retried with `r`
- **THEN** the file is read again at that moment and uploaded under the same name

### Requirement: Uploads behave like messages
Each upload, whether of a pasted image or of an attached file, SHALL appear at once as a pending row and SHALL follow the per-room queue, the send guards, the failed and unconfirmed states, retry and discard of an ordinary message. The server's answer SHALL confirm the row, and a realtime copy of the same message SHALL NOT show twice, whichever arrives first. An upload's file contents SHALL be held in memory only while its request is being made.

#### Scenario: Realtime copy first
- **WHEN** the realtime copy of an upload arrives before the server's answer
- **THEN** the pending row is replaced by it and the answer adds nothing

#### Scenario: Ordered with messages
- **WHEN** the user sends a text message and then a file in the same room
- **THEN** they reach the server in that order

#### Scenario: Discard a failed file row
- **WHEN** the user presses `dd` on a failed file upload row
- **THEN** it is removed locally and no request is made

### Requirement: Attached files are read when sent
An attached file SHALL be read when its upload starts, and again on each retry. If it can no longer be read, is no longer a regular file or is over the size cap, that row SHALL be marked failed with a fixed status-bar error that does not include the path, and no request SHALL be sent for it.

#### Scenario: File gone at send time
- **WHEN** the file was deleted after the chip was added and its upload starts
- **THEN** the row is marked failed and no request is sent

### Requirement: Refused uploads
A file upload that the server refuses (a 4xx answer) SHALL mark its row failed and SHALL show the fixed status-bar text "file not sent: the server refused it (type or size not allowed)", holding no file name and no server text. A refused text message SHALL keep its own text, since a refused upload is usually the server's file policy and not a read-only or muted room.

#### Scenario: Blocked type
- **WHEN** the server refuses an SVG upload
- **THEN** the row is marked failed, the status bar shows the refused-file text, and `r` retries it

#### Scenario: Refused text message
- **WHEN** the server refuses a plain text message
- **THEN** the status bar keeps the read-only, muted or too long text
