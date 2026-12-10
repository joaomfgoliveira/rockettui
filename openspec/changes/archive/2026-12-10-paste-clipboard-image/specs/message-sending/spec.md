# Spec Delta

## ADDED Requirements

### Requirement: Send pasted images
Pressing `Enter` on a draft that holds image chips SHALL upload each image, in chip order, as a file upload to the open room (or the thread the input is aimed at). The draft text, chips removed, SHALL be the caption of the first upload. A draft with only chips SHALL be sent; a draft with no text and no chips SHALL NOT.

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

### Requirement: Uploads behave like messages
Each upload SHALL appear at once as a pending row and SHALL follow the per-room queue, the send guards, the failed and unconfirmed states, retry and discard of an ordinary message. The server's answer SHALL confirm the row, and a realtime copy of the same message SHALL NOT show twice, whichever arrives first.

#### Scenario: Realtime copy first
- **WHEN** the realtime copy of an upload arrives before the server's answer
- **THEN** the pending row is replaced by it and the answer adds nothing
