# Proposal

## Why

The only thing rockettui can upload today is an image pasted from the clipboard. Sharing a PDF, a log, an archive or a screenshot that already sits on disk means leaving the terminal for the web client, which breaks the "everything from the keyboard" core value. The upload pipeline (`rooms.media` then `rooms.mediaConfirm`, pending rows, retry, threads) already exists, so the missing piece is choosing a file and sending it.

## What Changes

- New file picker overlay, the only way to attach a file, opened from a key (`<C-o>` in Insert mode, rebindable): browse directories with Vim keys, filter with `/`, toggle hidden files, select one or several files with `Space`, and press `o` to pick the files in the system's own file chooser (`zenity` or `kdialog`) instead, opened on the folder being browsed.
- Every file goes through one path check: it must be a regular, readable file under the size cap. Directories, devices and FIFOs are refused. The name shown and sent is the sanitized basename.
- A file chip holds the path, name and size, not the bytes. The file is read when the upload runs; if it is gone or changed by then, that row fails with a fixed status message.
- `Enter` sends each file as one upload, in chip order, with the same caption, queue, retry/discard and thread rules as pasted images.
- The upload request and the pending-upload record become file-general (any MIME type) instead of PNG/JPEG only. Clipboard images keep their chip and behaviour.
- The project context line "general file attachments are out of scope" in `openspec/config.yaml` no longer holds once this ships and should be updated when the change is archived.

## Capabilities

### New Capabilities
- `file-attach`: choosing files on disk to attach to a draft, through the file picker, choosing files in the system's file chooser, the file chip, and the path checks that guard both.

### Modified Capabilities
- `message-sending`: "Send pasted images" and "Uploads behave like messages" widen from image chips to any attachment chip; reading the file at send time adds a failure case.

## Impact

- New `src/app/` module and `src/ui/` overlay for the picker, modelled on the room switcher; new keymap action and help entry.
- `src/app/input_buf.rs` and `src/app/send.rs`: a second chip kind and `PendingUpload` holding either clipboard bytes or a file source.
- `src/effect.rs` and `src/api/mod.rs`: `UploadImage` / `upload_image` generalised to a file upload with a MIME type; the multipart code is reused.
- No new dependencies expected (`reqwest` already has `multipart`).
- Security: paths and file contents are never logged or printed; `Debug` of every new type prints lengths only. Encrypted rooms keep refusing sends.
- Out of scope: a `:attach <path>` command (tried and dropped: the picker is the one way), a chooser on systems with neither `zenity` nor `kdialog` (macOS has none yet), drag-and-drop or path-paste detection, streaming uploads, image/video previews in the picker, downloading changes.
