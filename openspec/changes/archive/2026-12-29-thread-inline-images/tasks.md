## 1. Fetch

- [x] 1.1 Turn `attach.enabled` and `video_enabled` on in `App::thread_row_ctx` (`src/app/mod.rs`) and fix the comment on `row_ctx`
- [x] 1.2 Make `attachments::request_images` and `video::request_posters` also walk the open thread's messages (same room, no `in_main_flow` filter for them)
- [x] 1.3 Tests: a thread-only reply's image is asked for once the pane is open and not before; still once per path; nothing asked for without graphics or with `inline_images` off

## 2. Placement

- [x] 2.1 Give `wanted_placements` a surface (room pane or thread pane) with its messages, viewport and view; add the thread surface using `thread::viewport` and `thread::view`
- [x] 2.2 Give the thread surface its own kitty id and `placed` size per path (transmit on first use, delete when it leaves the neighbourhood or the pane closes)
- [x] 2.3 Merge both surfaces' wanted paths in `prepare_frame` for the near set and the `MAX_UPLOADED` bound; skip the room surface while the pane replaces the main pane (narrow terminal)
- [x] 2.4 Tests: the parent shown in both panes places at each pane's own cells; scrolling the pane frees and re-places; closing the pane deletes its placements; the room's placements are unchanged

## 3. Drawing and full-size view

- [x] 3.1 Check `ui/thread.rs` draws the reserved box and caption rows (render test in the thread pane with a ready image and with a failed one)
- [x] 3.2 `image_view::message_under_cursor` returns the pane's cursor message when `Focus::Thread`; the overlay finds its message with `thread::held_message`
- [x] 3.3 Tests: `gp` from the pane opens the overlay and `Esc` returns to the pane at the same reply; no image under the cursor gives the notice

## 4. Wrap-up

- [x] 4.1 `cargo test`, `cargo clippy`
- [x] 4.2 User check in kitty against the local Docker server: image in a reply, scroll the pane, close it, narrow terminal, `gp`
- [x] 4.3 Update `Features.md` (Obsidian) when archived
