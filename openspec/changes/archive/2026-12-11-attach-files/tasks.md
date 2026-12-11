# Tasks

## 1. Path checks and file listing

- [x] 1.1 Add an `attach` module with `resolve(path) -> Result<FileRef, AttachRefused>` (`~` expansion, canonicalize, regular file, non-empty, readable, at most 20 MiB), the sanitized file name, the extension-to-MIME table and the fixed refusal messages; verify unit tests cover a file, a directory, a FIFO, a symlink to a file, an empty file, an unreadable file, an oversized file, a name with control characters and an unknown extension.
- [x] 1.2 Add `list_dir(dir, show_hidden)` (directories first, case-insensitive name order, sizes, entry cap with a truncated flag); verify unit tests cover order, hidden entries, the cap and an unreadable directory.
- [x] 1.3 Implement lengths-only `Debug` for `FileRef` and `AttachRefused`; verify a test formats them and asserts no part of the path or name appears.

## 2. Draft chips

- [x] 2.1 Replace the image table of `InputBuffer` with `Attachment` (`Image` or `File`), keeping chip numbering, one-unit motions and deletes, and the typed-lookalike protection; verify the existing image-chip tests still pass unchanged.
- [x] 2.2 Add `insert_file(FileRef)` with the `[File: name size]` label (name sanitized) and let `take_parts()` return attachments in chip order; verify tests for insert, delete, motion over the chip, mixed file and image order, the `MAX_CHIPS` refusal, and draft save/restore on room switch.

## 3. Upload pipeline

- [x] 3.1 Generalise `Client::upload_image` into a file upload taking a MIME type, name and body bytes; verify the existing wiremock tests pass for images and a new one checks a PDF's filename and content type in the multipart body.
- [x] 3.2 Rename `Effect::UploadImage` to `UploadFile` with a source of clipboard bytes or a `FileRef`; the effect rechecks and reads a `FileRef` with `tokio::fs`, drops the bytes after the request, and answers `SendFailed` with no request when the file cannot be read; verify effect tests for a good file, a deleted file, a file grown over the cap and an image.
- [x] 3.3 Update `send.rs` so `PendingUpload` and the pending rows carry either kind, with the row body showing the file name sanitized and retry rereading the file; verify tests for caption on the first upload, files mixed with images, a thread reply, an encrypted room keeping the chips, retry after a failure, and discard letting the entry go.
- [x] 3.4 Extend the redaction tests to the new types; verify `Debug` of `PendingUpload` and `Effect::UploadFile` prints no path, name or bytes.

## 4. System file chooser

- [x] 4.1 Add `attach::choose` (zenity and kdialog, first installed, cancel as an empty answer, absolute paths only, at most 50) and `Effect::ChooseFiles` answering `Action::FilesChosen`; verify tests with fake chooser scripts for the arguments, the zenity and kdialog output formats, cancel, a crash, the order of choosers, none installed and the cap.
- [x] 4.2 Add the `o` key of the picker, the `chooser_open` guard, attaching what was picked and the fixed status messages; verify tests for the effect on the listed folder, a second press while open, picked files becoming chips and the picker closing, cancel leaving it open, a refused path, the two errors, `o` as text on the filter line, and `Debug` printing no path.

## 5. File picker

- [x] 5.1 Add the picker state on `App` (directory, entries, hidden toggle, filter, selection, marks, error, in-memory last directory) with navigation, the `/` filter line, marking and choosing, taking every key like the switcher; verify reducer tests for every scenario of the `file-attach` picker requirements, including the unreadable directory, the mark limit at `MAX_CHIPS` and a refused file.
- [x] 5.2 Draw the picker overlay (path line, filter line, list with sizes and marks, status line) with sanitized names; verify a snapshot test in the style of the switcher's and that names with escape sequences render sanitized.
- [x] 5.3 Add the `attach_file` action, its default `<C-o>` binding in Insert mode, config parsing and rebind/unbind, and the help and context-help entries; verify keymap tests, that `<C-o>` collides with no default in any preset, and that a user rebind works.

## 6. Refused uploads

- [x] 6.1 Give a refused upload its own fixed status text (`UPLOAD_REJECTED`) while a refused text message keeps its own; verify tests for a refused file upload (no file name in the text) and for a refused text message.

## 7. Integration and docs

- [ ] 7.1 Check the whole flow by hand against the local Docker server (run by the user): attach a PDF with the picker (`<C-o>`), press `o` in it to pick files in the chooser dialog, send it in a room and in a thread, retry a failed one, and attach a file then delete it before sending; verify each outcome and that `<C-o>` works in kitty.
- [x] 7.2 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`; verify all three are clean.

## Workflow follow-up

- Update the "general file attachments are out of scope" line in `openspec/config.yaml` when archiving.
- Update `~/Documents/Obsidian Vault/Personal/Projects/Rockettui/Features.md` when archiving (tick or add the line, refresh `Progress` and `Last updated`).
- Archive the change with `/openspec-archive-change` once implemented and verified.
