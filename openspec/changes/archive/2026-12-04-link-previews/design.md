# Design

## Context

See `proposal.md` for the motivation. Today the wire types ignore the message's `urls` field. A message's rows come from one function, `ui::wrap::render_rows`, configured by `RowCtx`; `message_rows` is just its length, so scrolling, the cursor and the drawing already agree on the row count. `ui::links` already finds a message's links and filters them to the openable ones, and `ui::sanitize` cleans server text. Rocket.Chat attaches `urls: [{ url, meta: { ogTitle, pageTitle, ogDescription, ogImage, ... }, headers }]` to a message after it fetches the pages itself.

## Goals / Non-Goals

**Goals:**
- Preview rows built in the same place as every other message row, so cursor, scroll and search stay consistent without a second layout path.
- No new network surface: the data is already in the payload.
- The two display modes and `off` share one data model; only the row builder differs.

**Non-Goals:**
- Thumbnails (`ogImage`). The model keeps no image URL, so a later change adds it deliberately.
- A live toggle key, previews in the `gx` picker, and client-side fetching.

## Decisions

**1. Keep a small private `LinkPreview { url, title, description }` list on `Message`.** `title` is the first of `ogTitle`, `twitterTitle`, `oembedTitle`, `pageTitle`; `description` is the first of `ogDescription`, `twitterDescription`, `description` (keys measured on the user's server, where YouTube sends only `oembed*`). The wire mapping drops entries with neither, drops the `ogImage` and `headers`, and truncates at the mapping (200 and 500 characters) and keeps at most 10 entries, so a huge payload is never held but the pane can still say how many it left out. `Debug` prints only the count, like `attachments`. Alternative: keep the raw `meta` JSON and decide at draw time; rejected because it keeps untrusted data longer than needed and puts parsing in the draw path.

**2. Build preview rows inside `render_rows`, driven by a `link_preview` mode in `RowCtx`.** The rows follow the message body and its attachments. `Off` adds none, so `message_rows` is unchanged for it. Alternative: draw previews as an overlay after layout; rejected because the cursor and scroll arithmetic would then miss the extra rows.

**3. Join previews to links at draw time by URL.** The list of links to preview is `ui::links::of_message(body)` (same order, de-duplication and scheme filter as `gx`), and each is looked up in `message.previews` by its target. A preview whose URL is not in the body, for example after a live edit that removed the link, is simply not drawn. Alternative: trust the server's `urls` order; rejected because it would let previews disagree with the picker and would show links that cannot be opened.

**4. The host is derived from the link's URL, never from the metadata.** This keeps a page from claiming to be another site in the line the user reads as the destination. Sanitizing uses `sanitize_line` for the title and host and `sanitize` followed by wrapping for the description.

**5. Compact is one line, cut with an ellipsis; normal wraps.** Both reuse `ui::wrap` helpers for width-aware cutting and wrapping, since emoji and CJK widths are already handled there. Normal mode uses the existing quote gutter marker so the card matches quotes and respects the `quote` marker setting.

**6. The display cap is 3 previews per message in both modes, then `+N more`.** Constants in the preview module, not settings, until a real need appears. The model keeps up to 10 so `N` can be counted.

**7. Config and theme.** `link_preview` is a `LinkPreviewMode` enum parsed like `follow_on_send` (string to enum, error listing the allowed values). The theme gets a `messages_link_preview` style, dim by default, parsed like the other `[messages.*]` elements.

## Risks / Trade-offs

- [Server shows previews for a page that changes later, or for a hostile page] → The text is sanitized and capped, only the server's copy is shown, and the host comes from the URL.
- [Every message grows taller in `normal` mode, so scroll positions shift when a message gains previews on an edit] → Same behavior as an edited message that gains lines; the cursor logic already recomputes rows.
- [A server with link previews turned off gives no previews] → Accepted; no client fallback by design.
- [Message memory grows] → Bounded by the truncation at mapping and by keeping at most 10 previews per message (the pane draws 3 and counts the rest).
- [Fixtures: the stored Docker fixtures have empty `urls`] → Add a fixture with metadata captured from the user's own local server, run by the user, or a hand-written JSON shaped like it.

## Open Questions

- Whether the user's local Docker servers (8.9.1 and 9.0.0) return `urls[].meta` on history and on live stream messages in the same shape. The mapping tolerates absent fields either way; the user can confirm against their local server later.
