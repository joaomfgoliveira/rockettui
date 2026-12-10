# Tasks

## 1. Clipboard reading

- [x] 1.1 Add a `clipboard` module with a runner trait, the Wayland (`wl-paste`) and X11 (`xclip`) command lines, target selection (PNG, then JPEG), the 10 MiB limit while reading and a timeout; verify with unit tests on a fake runner (image, text only, empty, too large, tool missing, timeout)
- [x] 1.2 Add `Effect::ReadClipboard` and `Action::ClipboardImage` / `ClipboardText` with redacting `Debug` (lengths only); verify the existing `Debug` leak tests in `action.rs` and `effect.rs` cover the new variants
- [x] 1.3 Add the `paste_clipboard` action and default bindings (`<C-v>` Insert, `p` Normal on the input bar), rebindable; verify keymap tests, and that help and context popups list it (update their snapshots)

## 2. Chips in the draft

- [x] 2.1 Add images and the chip unit to `InputBuffer` (insert at cursor, number counter, atomic motion and deletion, a limit of 5 chips, `take()` returning text plus images, cleared with the draft, moved with it on switches); verify with unit tests for each scenario of `clipboard-image-paste`
- [x] 2.2 Draw the chip in `ui/input.rs` with a distinct theme style and handle narrow widths; verify with insta snapshots at 80x24 and the smallest size
- [x] 2.3 Wire the reducer: `ClipboardImage` adds a chip, `ClipboardText` falls back to the paste path, errors give the status messages of the spec; verify with reducer tests (no image in Normal mode, missing tool text, too large)

## 3. Upload and send

- [x] 3.1 Enable reqwest's `multipart` feature and add `Client::upload_image` (`rooms.media/{rid}` then `rooms.mediaConfirm/{rid}/{fileId}`, fixed file name, caption, `tmid`); verify with wiremock contract tests (the check against the local Docker server is task 3.4)
- [x] 3.2 Extend `send::submit` so a draft with chips (even with no text) queues one pending row per image with the caption on the first, honoring the guards and thread target; verify with `send.rs` tests including thread and encrypted room (draft kept)
- [x] 3.3 Extend `pump`, `on_sent`, `on_failed`, retry and discard to uploads, including the realtime-before-answer and answer-before-realtime orders; verify with tests for both orders, failure and retry
- [x] 3.4 Run the whole suite and `cargo clippy`, then ask the user to check the two upload calls and paste a real screenshot in kitty against the local Docker server and report the result (never the company server)

## Workflow follow-up

- Archive the change with `/openspec-archive-change` and update the Obsidian Features list (new feature: paste images from the clipboard and send them).
