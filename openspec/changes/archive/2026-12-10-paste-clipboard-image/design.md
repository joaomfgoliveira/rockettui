# Design

## Context

The draft is `InputBuffer` (plain lines, `col` a byte index, units = graphemes or custom emoji, see `draft-emoji`). Sends go through `send::submit` → a queued `Message` → `send::pump` → an `Effect` run in `lib.rs` that calls `Client::send_message` and answers with `Action::Sent/Failed`. `Action::Paste(String)` carries terminal paste text and its `Debug` redacts. The reducer stays pure: IO is an `Effect`. The user is on Wayland (kitty); `wl-paste` is installed, `xclip` is not.

## Goals / Non-Goals

**Goals:** paste an image into the draft as a chip, send it as an upload, with the existing send semantics.

**Non-Goals:** sending files by path (next change, reuses the upload call and the chip), previewing the image in the draft, drag and drop, multiple clipboard formats beyond PNG/JPEG, copying images out.

## Decisions

- **Clipboard via external tool, run as an `Effect`.** `paste_clipboard` pushes `Effect::ReadClipboard`; a task lists targets (`wl-paste --list-types` / `xclip -selection clipboard -t TARGETS -o`), picks `image/png` (else `image/jpeg`), reads bytes with a size limit (read at most cap+1 bytes, kill the child past it) and replies `Action::ClipboardImage(Result<ClipboardImage, ClipboardError>)` or `ClipboardText(String)` when there is no image (Insert only, then handled exactly as `Paste`). Reading is async, so the reducer never blocks. Alternative `arboard`: rejected by the user (heavier, shaky on Wayland). Session type from `WAYLAND_DISPLAY` / `DISPLAY`, not from any secret variable.
- **Image bytes live in `InputBuffer`, the chip is text with a marker.** The buffer keeps `images: Vec<DraftImage { n, bytes: Arc<[u8]>, mime }>`. The visible text of a chip is `[Image #N]`, stored in the line using a private-use sentinel pair around it (like the hidden markdown delimiters it is a *unit*), so layout, wrapping and the cursor reuse the unit machinery; sanitizing already strips private-use input from typing and paste, so a typed `[Image #1]` stays plain text. Numbers come from a counter on the draft that only goes up until the draft is cleared. Alternative: a separate cursor-less list of chips at the end of the draft: rejected, the user wants the chip where the cursor is.
- **Quote-like lifetime.** Images move with the draft the way `quote` does (every switch that moves the text), and `take()` hands out text plus images together.
- **Upload API: `rooms.media` then `rooms.mediaConfirm`.** `Client::upload_image(room, text, thread, image, file_name)` sends the image as a multipart `file` to `POST rooms.media/{rid}`, reads the stored file's id, then `POST rooms.mediaConfirm/{rid}/{fileId}` with JSON `msg` (the caption, left out when empty) and, in a thread, `tmid`. `rooms.upload` is not used: the Rocket.Chat docs list it as deprecated since 6.10 and slated for removal in 8.0, replaced by this pair. The file id comes from the server and is only ever a percent-encoded path segment. Needs reqwest's `multipart` feature (which pulls in `mime_guess` and `unicase` as transitive crates). The file name is fixed (`image-N.png` / `.jpg`), never taken from anywhere else. Redirects stay off as for every call. The answer carries the message, mapped like `send_message`. `tshow` (also to the channel) is not a parameter of `mediaConfirm`, so a reply with an image is thread-only. The exact fields are checked against the author's local Docker server (8.9.1 / 9.0.0) in the last task.
- **One pending row per image.** `Message` gets an optional pending-upload payload (`Arc` bytes, mime, ordinal) kept only while unsent, with a redacting `Debug`; the row body shows `[Image]` plus the caption on the first. This keeps queue, retry, discard and quit warning working unchanged. A retry first checks for an existing message as today; since the server picks the id for an upload, the check is skipped and the failure is marked `Unconfirmed` on timeout, with the status text saying it may have been sent.
- **No client id on uploads → dedupe on arrival.** If the realtime copy arrives before the HTTP answer, `on_sent` finds the server id already held and just drops the pending row; if the answer comes first the realtime copy is ignored by id. Both paths get a test.
- **Size cap** 10 MiB (below the common server default of 20 MiB for uploads), also enforced while reading, so a huge clipboard never fills memory.
- **Normal-mode `p`** acts on the focused input bar only; the other `p` keys of the keymap are free today (checked in the defaults).

## Risks / Trade-offs

- [`rooms.media` / `rooms.mediaConfirm` fields differ between versions, or the confirm window is short] → measure on 8.9.1 and 9.0.0 locally; contract test with wiremock.
- [No client id, so a lost answer can duplicate on retry] → retry of an unconfirmed upload asks the user through the status text; acceptable for a first version.
- [Clipboard tool hangs] → timeout of a few seconds on the child, killed on expiry.
- [Memory: a 10 MiB image per chip kept until sent] → cap, and the cap on chips per draft (5).
- [`xclip` path cannot be tested on the author's machine] → the tool call is behind a small trait with fake runners in tests; the X11 command line is covered by a unit test only.

## Migration Plan

None: additive. Rolling back is removing the key binding; drafts are not persisted.
