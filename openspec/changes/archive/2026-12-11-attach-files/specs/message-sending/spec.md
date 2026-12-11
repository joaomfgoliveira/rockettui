# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
