# Proposal

## Why

Sharing a screenshot in chat is a daily need, and today rockettui can only send text. A terminal never delivers image bytes through a normal paste, so the image has to be read from the clipboard by the app itself. Images come first; general file attachments follow in a later change and reuse the upload path built here.

## What Changes

- A new paste key, `<C-v>` in Insert mode and `p` in Normal mode with the input bar focused, reads an image from the clipboard and puts an `[Image #N]` chip in the draft. With no image on the clipboard, `<C-v>` pastes text as before and `p` says there is no image.
- The clipboard is read by running `wl-paste` (Wayland) or `xclip` (X11). A missing tool or an empty clipboard gives a clear status message, never a crash.
- A chip is one unit: the cursor steps over it, and one delete key removes it. It belongs to the draft, so it moves with the draft between rooms and threads.
- On send, each image is uploaded to the open room (or thread) as a Rocket.Chat file upload, in order, with the draft text as the caption. The upload shows as a pending row like a message, and fails, retries and discards like one.
- Image size is capped; bytes are never logged or printed.

## Capabilities

### New Capabilities
- `clipboard-image-paste`: reading an image from the system clipboard into the draft as a chip, and the rules for chips (numbering, deletion, size cap, missing tool).

### Modified Capabilities
- `message-sending`: a draft with images is sent as uploads, with its text as caption, and the send guards, queue and failure states apply to it.

## Impact

- `src/app/input_buf.rs` (chips as units of the draft), `src/ui/input.rs` (drawing the chip), `src/app/send.rs` and `src/effect.rs` (an upload send), `src/api/mod.rs` (a multipart upload call), `src/input/keymap.rs` and `src/action.rs` (new action), help and context popups.
- New module for clipboard access (spawns the external tool).
- `reqwest` gains its `multipart` feature; no new crate.
- Specs: new `clipboard-image-paste`, delta on `message-sending`; `keymap` and `help` text follow from the generated help.
