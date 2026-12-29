## Context

The thread pane already lays its rows out with the same machinery as the main flow (`wrap::block_lines`, `App::thread_row_ctx`, `thread::row_starts`), so box heights, scrolling and the cursor are shared. Three things keep images out of it today, all in code, none in a spec:

- `App::row_ctx` builds `ctx.attach` disabled; only `pane_row_ctx` (the open room's own pane) turns it on, and `thread_row_ctx` starts from `row_ctx`.
- `attachments::request_images` and `video::request_posters` look only at `app.messages[room]` and skip `!in_main_flow()` replies.
- `attachments::wanted_placements` / `prepare_frame` place images from `messages::viewport` and `messages::view`, the main pane's geometry.

Kitty images here are transmitted once per path under one id with one remembered `placed` cell size (`ImageState::Ready { id, uploaded, placed }`).

## Goals / Non-Goals

**Goals:** inline images and video posters in the thread pane; fetching for the open thread's messages; placement and freeing against the pane's own viewport; `show_image` from the pane.

**Non-Goals:** playing video from the pane (the player is tied to the room's pane and message list); any change to the room's behavior; the context popup's lists for the thread pane.

## Decisions

1. **Turn attachments on in `thread_row_ctx`** (`enabled`/`video_enabled` from settings, as `pane_row_ctx` does). This is the one place both the drawing and the reducer's row model measure from, so reserved boxes and scrolling agree without extra work.

2. **Fetch from both lists.** `request_images` and `request_posters` also walk `app.thread` messages when the pane belongs to the current room, without the `in_main_flow` filter for them (the filter stays for the room's own list: replies there are not drawn). Same `requested` set, queue and `MAX_IN_FLIGHT`, so a path is still asked for once per session.

3. **Placements per surface.** `wanted_placements` takes the surface (room pane or thread pane), its messages, viewport and view. The parent message and any image shared by both panes have different box widths, so one id with one `placed` size cannot serve both. Chosen: a thread-pane copy gets its own kitty id, transmitted the first time the thread pane wants it and deleted when the pane closes or the image leaves its neighbourhood; the room's id and bookkeeping stay as they are. Cost: a second upload only for images that are visible in both panes. Alternative rejected: re-placing one id on every frame, which would flicker between the two sizes.

4. **`prepare_frame` merges both surfaces' wanted lists** for the near-viewport set, so the freeing and the `MAX_UPLOADED` bound count the thread's images too and never free one that is near either pane. Closing the pane clears its placements through the existing `pending_deletes` queue.

5. **`show_image` reuses `thread::under_pane_cursor` / `held_message`**, the same way `gx` does now: `image_view::message_under_cursor` returns the pane's cursor message when `Focus::Thread`, and the overlay finds its message with `held_message` so a thread-only reply is found. The overlay has its own id, so it does not interact with decision 3.

## Risks / Trade-offs

- Placement code is the most delicate part (ids, `placed` caching, deletes). Mitigation: unit tests for placement per surface, and a check by the user in kitty, since only they can see the result (see tasks).
- Memory: images visible in both panes are held once decoded but transmitted twice. Bounded by the existing `MAX_UPLOADED`.
- Narrow terminals, where the pane replaces the main pane: the room's images are then not on screen and must not be placed; `wanted_placements` for the room must return nothing while the pane covers it.
