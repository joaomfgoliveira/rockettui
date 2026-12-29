# Proposal

## Why

Images and video posters are drawn inline in a room's message flow, but not in the thread pane: a reply with a picture shows only its `[attachment: name]` caption, its image is never fetched, and `gp` (`show_image`) does nothing from the pane. Threads are where a lot of the conversation happens, so images there should work like in the main flow.

## What Changes

- The thread pane draws image attachments (and video posters) inline under the message, in a box reserved from the reported dimensions, with the same rules as the main flow (aspect ratio, `image_max_rows`, blank box until ready, failure removes the box once).
- Images of the open thread's messages (the parent and the replies, including replies that are not in the main flow) are fetched, through the same cache, once-per-path rule and concurrency limit as the room's.
- Kitty placements are worked out for the thread pane's own viewport and scroll, so the pane's images sit in its cells and are freed when they scroll away or the pane closes.
- `show_image` (`gp`) works from the thread pane, on the message under the pane's cursor.
- Out of scope: playing video from the thread pane, and changing the room's own image behavior.

## Capabilities

### New Capabilities

### Modified Capabilities
- `message-attachments`: images are drawn inline in the thread pane as well as the main flow, are fetched for the open thread's messages, and `show_image` acts on the thread pane's cursor message.

## Impact

- `src/app/mod.rs` (`thread_row_ctx` turns attachments on), `src/app/attachments.rs` (`request_images`, `wanted_placements`, `prepare_frame`), `src/app/video.rs` (`request_posters`), `src/app/image_view.rs` (`message_under_cursor`), `src/ui/thread.rs` (drawing).
- No new dependency, no server call beyond the attachment fetches the room already makes, same privacy rules (no paths or names in logs or `Debug`).
