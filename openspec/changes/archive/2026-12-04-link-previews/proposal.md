# Proposal

## Why

A message with a link shows only the raw URL, so the user has to open it (or `gx` it) to learn what it is. Rocket.Chat already fetches each link's page on the server and attaches its title and description to the message, but rockettui ignores that data. Showing it makes busy channels easier to read, without the client contacting any host other than the user's own server.

## What Changes

- Read the server-provided link metadata of a message (`urls[].meta`: `ogTitle`, `pageTitle`, `ogDescription`) into the message model. The client never fetches a URL itself.
- Draw a preview under the message text for each link that has metadata, in one of two modes:
  - `compact` (default): one dim line `> {title} - {domain}` per link, cut to the pane width.
  - `normal`: a quote-style card per link with a bold title, a dim domain and a description wrapped and capped at 3 lines.
- Show at most 3 previews per message in `normal` mode, then a `+N more` line.
- Match the order and de-duplication of `link-open`, so previews and the `gx` picker agree.
- Add a `link_preview` setting in `config.toml` (`off`, `compact`, `normal`; default `compact`); an invalid value is a config error.
- Sanitize and length-cap every previewed field (control characters, direction overrides), and never log previews.
- Out of scope for now: thumbnails (`ogImage`), a live toggle key, previews in the `gx` picker, and any client-side fetching.

## Capabilities

### New Capabilities
- `link-preview`: the server-provided title, domain and description of a message's links, drawn under the message in a compact or normal mode.

### Modified Capabilities
- `configuration`: a new `link_preview` display setting with the values `off`, `compact` and `normal`.
- `theme`: a new `[messages.link_preview]` element, dim by default.

## Impact

- `src/api/wire.rs`, `src/api/map.rs`: parse `urls[].meta` and `urls[].url` on history, live and thread messages.
- `src/data/mod.rs`: a private `previews` field on `Message`, with `Debug` that prints nothing of it.
- `src/ui/messages.rs` and a new `src/ui/link_preview.rs`: layout and drawing, reusing `ui::links` for the link list and `ui::sanitize` for text.
- `src/config/settings.rs`: the new setting and its validation.
- `src/config/theme.rs`: new element `[messages.link_preview]` for the preview style, defaulting to dim.
- No new dependency and no new network request.
