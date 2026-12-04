# Link previews

When a message holds a link, Rocket.Chat fetches the page on the server and attaches its title and
description to the message. rockettui draws that under the message text. It never fetches a link
itself: a preview exists only when the server sent one, and it is built only from what the server
sent. If your server has link previews turned off, nothing is drawn.

## Settings

One optional key in `~/.config/rockettui/config.toml`, shown here at its default:

```toml
link_preview = "compact"
```

- `"compact"`: one dim line per link under the message, `> Title - host`, cut to the width of the
  pane.
- `"normal"`: a card per link with the quote gutter, the title in bold, the host, and the
  description wrapped to the pane and cut at 3 lines.
- `"off"`: no preview.

Either mode draws at most 3 previews for a message, then a `+N more` line. The previews follow the
links of the message in the order `gx` lists them, so the two agree.

```toml
link_preview = "normal"
```

The style of the preview text is the `[messages.link_preview]` element of `theme.toml`, dim by
default:

```toml
[messages.link_preview]
fg = "cyan"
```

## What is shown

The title is the page's Open Graph title, else its Twitter title, its oEmbed title (what YouTube gives) or its page title. The description is the Open Graph, Twitter or plain `description`, in that order. A page the server could not fetch (some sites block it) has no preview. The host is always taken from the
link itself, never from what the page says about itself, so a page cannot pass as another site.
Everything the page wrote is cleaned of control and direction characters and cut to a sane length
before it is drawn. Images are not shown.
