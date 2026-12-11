# Design

## Context

Uploads exist already for clipboard images (`clipboard-image-paste`, `message-sending`):

- `InputBuffer` keeps chips as private-use characters in the draft text (`CHIP_FIRST..CHIP_LAST`) plus a side table `images: Vec<(u32, ClipboardImage)>`. `take_parts()` returns the caption and the images in chip order. `MAX_CHIPS` is 5.
- `send.rs` makes one pending row per image and stores a `PendingUpload { image, name, caption }` by row id. `pump` turns it into `Effect::UploadImage`, which calls `Client::upload_image` (`rooms.media` multipart, then `rooms.mediaConfirm`).
- `ClipboardImage { kind: Png|Jpeg, bytes: Arc<[u8]> }` fixes the MIME type and the file name (`image-N.ext`).
- The room switcher is the model for an overlay that takes every key. External programs (links, attachments) are started by effects that run them without a shell (`OpenFile`, `OpenUrl`).

See proposal.md for motivation and the specs for behavior.

## Goals / Non-Goals

**Goals:**
- Reuse the whole upload pipeline; the only new work on the wire side is a different request body source.
- One path-check function that both entry points call, written and tested once.
- Nothing about a file (path, name, contents) reaches a log or a `Debug` string.

**Non-Goals:**
- Drag-and-drop or detecting a pasted path (a pasted path stays text).
- Streaming uploads, progress bars, previews in the picker.
- Changing how clipboard images behave or look.

## Decisions

### D1. One attachment type behind the existing chips
Replace `images: Vec<(u32, ClipboardImage)>` with `attachments: Vec<(u32, Attachment)>`, where `Attachment` is `Image(ClipboardImage)` or `File(FileRef)`. A file chip uses the same chip-character range and numbering, so cursor motion, one-unit deletes, the "typed lookalike" protection and draft save/restore need no new code. The label depends on the variant: `[Image #N]` as today, `[File: name size]` for files.

`FileRef { path, name, size, mime }` holds the checked path, the sanitized name, the size seen at attach time and the MIME type. `Debug` prints lengths only.

*Alternative: a second chip range and table for files.* More code in every motion and delete path for no gain.

### D2. The chip holds the path, the read happens in the effect
`UploadImage` becomes `UploadFile { room, id, text, tmid, source, file_name, mime }` where `source` is either shared clipboard bytes or a `FileRef`. The effect reads a `FileRef` with `tokio::fs` just before the request, rechecks it is a regular file within the cap (a changed file is judged by what it is now), and drops the bytes when the request ends. A read error becomes `SendFailed` with a fixed message and no request.

Reading at send time keeps a draft of many large files light. Retry rereads, so the user can fix the file and press `r`.

*Alternative: read the bytes into the chip.* Simplest, and what images do, but 5 files of 20 MiB would sit in memory for as long as the draft lives.

*Alternative: stream the body.* `reqwest::multipart::Part::stream_with_length` works but adds complexity; the cap is small enough to buffer for the duration of one request.

### D3. `resolve(path)` is the single gate
A pure function in a new `attach` module: `canonicalize`, `metadata` (follows symlinks), require a regular file, non-empty, `len <= ATTACH_MAX_BYTES` (20 MiB), and open for reading once to prove access. It returns `FileRef` or an `AttachRefused` enum (`NotAFile`, `Unreadable`, `TooLarge`, `Empty`) that maps to fixed status messages with no path. The picker calls it when a file is marked or chosen; the effect calls its recheck half at send time. (A first version also had `:attach <path>` with Tab completion; it was dropped, so the picker is the one way to attach a file.)

The size cap is a constant, not a setting: the server's own limit (`FileUpload_MaxFileSize`) still applies and shows as a failed row.

MIME comes from the extension through a small built-in table, falling back to `application/octet-stream`. A crate such as `mime_guess` would be more complete, but a table of the dozen common types keeps the dependency list as it is; the server sniffs content anyway.

### D4. The picker is a switcher-shaped overlay with its own state
`Picker { dir, entries, show_hidden, filter, filtering, selected, marked: Vec<PathBuf>, error }` lives on `App` next to `Switcher`, takes every key while open and is drawn as a popup. It has two states, like Vim: navigating, where `h`/`j`/`k`/`l` and `.` are commands, and filtering (opened with `/`), where every printable key is text. This is why the picker does not copy the switcher's always-typing line: `j`, `k`, `h`, `l` and `.` are letters of file names and would otherwise be impossible to filter on. Listing is a synchronous `read_dir` of one directory, which is fast and local. This is the one place that does filesystem IO on the reducer thread; a directory of tens of thousands of entries could stall a frame, so the listing is capped (for example 5,000 entries, with a "truncated" line). A slow network mount is the known limit.

The last directory is a field on `App`, in memory only.

*Alternative: list on a blocking thread and answer with an `Action`.* Correct for slow mounts but adds an effect, an action and a loading state for a case that rarely matters. Revisit if it bites.

### D5. The system's file chooser is an effect that waits for the person
`o` pushes `Effect::ChooseFiles { dir }`. It runs `attach::choose` on a blocking thread: the first installed of `zenity --file-selection --multiple` and `kdialog --getopenfilename --multiple` is started without a shell, with the picker's folder as the start place, and its standard output is read (capped) until the person is done. `Action::FilesChosen` carries the paths, an empty list for a cancelled dialog (exit code 1, nothing said), or a `ChooseError` (`NoChooser`, `Failed`). The reducer then runs each path through `resolve_path` and adds chips, exactly as the picker's own `Enter` does, and closes the picker; on cancel or error the picker stays. `chooser_open` on the app state stops a second dialog while one is up. The directory and the paths are the user's own text: `FolderPath` and the `Debug` of the action print only lengths.

zenity separates paths with a character no real path holds (U+001F), kdialog with newlines; both are split as bytes, so a path that is not valid UTF-8 survives. Only absolute paths are taken, at most 50.

*Alternative: the xdg-desktop-portal (`org.freedesktop.portal.FileChooser`).* The right answer on sandboxed or Wayland-only desktops, but it needs D-Bus and a request/response protocol; `zenity` and `kdialog` are one command each. The portal can be a later change.

*Alternative: only opening the folder in the file manager* (`xdg-open`), which was tried first and dropped: it cannot hand the files back.

### D6. Chip count
`MAX_CHIPS` is 5, which also limits multi-select in the picker. The picker stops marking at the remaining room and says so on the status bar; raising the cap is a separate change, since each chip is a send and a row.

### D7. Default key
`attach_file` is bound to `<C-o>` in Insert mode only, rebindable, with a help entry. Normal mode has no default, because every nearby letter is taken. The tasks should confirm `<C-o>` is free in the terminal (kitty) and in every preset.

## Risks / Trade-offs

- [A file chosen by mistake is uploaded (for example a key file)] -> the chip shows name and size, nothing uploads until `Enter`, `dd` and backspace remove it, and only regular files are accepted.
- [Path or name leaks through an error, `Debug` or a log] -> fixed status messages, lengths-only `Debug`, and tests that format each new type and assert the path is absent, as the redaction tests do for URLs.
- [File changes between chip and send] -> the effect rechecks and rereads; a failure is a failed row, not a partial upload.
- [Picker listing blocks on a huge or slow directory] -> entry cap; accepted for now (D4).
- [Terminals and `<C-o>`] -> rebindable.
- [`UploadImage` rename touches many tests] -> mechanical, behavior of images unchanged and covered by the existing tests.

## Migration Plan

No data or config migration. The new keymap action name `attach_file` is an addition, so existing keymaps keep working. At archive time, update the "general file attachments are out of scope" line in `openspec/config.yaml` and the Features list note.

## Open Questions

- Whether `<C-o>` collides with anything in kitty or the presets (check during implementation).
- Whether a later change should unify the chip labels with a `[Image #N]`-style numbering for files too.
