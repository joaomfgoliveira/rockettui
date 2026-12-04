# Tasks

## 1. Data model and wire mapping

- [x] 1.1 Add `LinkPreview { url, title, description }` and a private `previews` field on `Message` with a count-only `Debug`; verify with a unit test that `Debug` shows no title, description or URL
- [x] 1.2 Parse `urls[].url` and `urls[].meta` (`ogTitle`, `pageTitle`, `ogDescription`) in `src/api/wire.rs` and map them in `src/api/map.rs` for history, live stream and thread messages, dropping entries with no title or description, ignoring `ogImage` and `headers`, and truncating at 200 and 500 characters; verify with mapping tests for full meta, title-only, empty `urls`, absent `urls` and oversized text
- [x] 1.3 Carry previews through live edits so an edited message gets the new metadata; verify with a reducer test that an edit replacing a link replaces its preview

## 2. Configuration and theme

- [x] 2.1 Add `LinkPreviewMode` (`off`, `compact`, `normal`) and the `link_preview` key to `src/config/settings.rs`, default `compact`, with an error naming the key and the allowed values; verify with settings tests for each value, the default, an invalid string and a wrong type
- [x] 2.2 Add the `[messages.link_preview]` element to `src/config/theme.rs`, dim by default; verify with theme tests for the default, a custom `fg` and an invalid color
- [x] 2.3 Document `link_preview` and the theme element in the project's config documentation, and verify the documented example parses

## 3. Rendering

- [x] 3.1 Add `src/ui/link_preview.rs` that picks the previews to show (links from `ui::links::of_message` joined to `message.previews` by URL, capped at 3 with `+N more`) and derives the host from the URL; verify with tests for order, de-duplication, unopenable schemes, missing metadata and the host coming from the URL
- [x] 3.2 Build compact rows (`> {title} - {host}`, ellipsis cut, host-only fallback) with sanitizing; verify with tests for a narrow pane, wide characters, a hostile title and no title
- [x] 3.3 Build normal rows (gutter, bold title, dim host, description wrapped and cut at 3 lines) with sanitizing; verify with tests for title-only, a long description and a hostile description
- [x] 3.4 Pass `link_preview` through `RowCtx` and append the rows in `render_rows`, with `off` adding none; verify that `message_rows` equals the drawn rows in each mode, that cursor and scroll tests still pass, and add snapshot tests for compact and normal
- [x] 3.5 Check previews in thread views and search-result context where messages are drawn in full; verify with a test per view

## 4. Finish

- [x] 4.1 Run `cargo fmt`, `cargo clippy` and `cargo test`, and verify they pass
- [x] 4.2 Hand the user the steps to check live against their local Docker server: post a link, confirm the preview in both modes. The assistant makes no live call.

## Workflow follow-up

- Archive the change with `/openspec-archive-change` once reviewed, then tick the entry in the Obsidian `Features.md`, refresh `Progress` and `Last updated`.
