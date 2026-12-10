//! Message wrapping: one function turns a message into styled rows, so the reducer (scroll math)
//! and the renderer (drawing) can never disagree about a message's height.

use crate::config::settings::TimeFormat;
use crate::data::{Message, MessageKind, SendState};
use crate::ui::palette::author_color;
use crate::ui::sanitize::{sanitize, sanitize_line};
use crate::ui::timefmt::{Zone, day_of, format_ts};
use ratatui::text::{Line, Span};
use std::borrow::Cow;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// How a message is laid out (D-10). Compact is the built-in default; config.toml
/// `message_layout` selects it (D-12).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageLayout {
    /// `time author  text`. The time is padded to the room's widest formatted time and the author
    /// to the room's shared author column, so every body starts at the same x, and continuation
    /// rows hang under the body. The author name is bold and colored by `palette::author_color`.
    #[default]
    Compact,
    /// An `author ... time` header row (the time at the right edge), then the body indented by 2.
    TwoLine,
}

/// The marker drawn after the body of an edited message, and the text of a deleted message's line.
/// Fixed strings; the styles are the theme's `messages.edited` and `messages.deleted`.
pub const EDITED_MARKER: &str = " (edited)";
pub const DELETED_TEXT: &str = "message deleted";

/// Narrowest body column the wrapper will use, however narrow the pane gets (A9). The Compact
/// author column is capped so the body keeps this many columns; below an inner width of 19 that
/// leaves no author column at all.
pub const MIN_BODY: usize = 10;

/// Wrap `text` to `width` display columns. Sanitized first, so width math matches what is drawn.
/// Always returns at least one row.
pub fn wrap_body(text: &str, width: usize) -> Vec<String> {
    wrap_clean(&sanitize(text), width)
}

/// `wrap_body` for text that is already sanitized, and so may hold the client's own emoji cells
/// (`ui::emoji`), which sanitising would remove.
pub(crate) fn wrap_clean(clean: &str, width: usize) -> Vec<String> {
    let mut rows: Vec<String> = textwrap::wrap(clean, width.max(1))
        .into_iter()
        .map(Cow::into_owned)
        .collect();
    if rows.is_empty() {
        rows.push(String::new());
    }
    rows
}

/// Fit an already-sanitized `author` into `col` display columns. An author that fits is returned
/// unchanged; `col == 0` yields an empty string; otherwise whole grapheme clusters are kept while
/// they fit in `col - 1` columns and an ellipsis is appended. A wide cluster straddling the limit
/// is dropped, never split, so the result is at most `col` wide.
pub(crate) fn fit_author(author: &str, col: usize) -> Cow<'_, str> {
    if author.width() <= col {
        return Cow::Borrowed(author);
    }
    if col == 0 {
        return Cow::Borrowed("");
    }
    let limit = col - 1;
    let mut out = String::new();
    let mut used = 0;
    for cluster in author.graphemes(true) {
        let w = cluster.width();
        if used + w > limit {
            break;
        }
        out.push_str(cluster);
        used += w;
    }
    out.push('\u{2026}');
    Cow::Owned(out)
}

/// Display width of the widest author among `msgs`, or 0 for an empty slice. Authors are
/// sanitized before the width is measured (threat T-01-16), so the column matches what is drawn.
pub fn author_column(msgs: &[Message]) -> usize {
    msgs.iter()
        .map(|m| sanitize_line(&m.author).width())
        .max()
        .unwrap_or(0)
}

/// Everything `render_rows` needs besides the message and the width. `App::row_ctx` is the only
/// place the app builds one, so the renderer and the reducer's row model cannot diverge.
#[derive(Clone, Copy)]
pub struct RowCtx<'a> {
    pub layout: MessageLayout,
    /// The room's author column (see `author_column`).
    pub author_col: usize,
    /// The room's time column (see `time_column`).
    pub time_col: usize,
    pub time_format: &'a TimeFormat,
    pub zone: Zone,
    /// The theme: the author palette now, the messages element styles next (D-09, D-10).
    pub theme: &'a crate::config::Theme,
    /// The query of the active search, whose matches are drawn in `theme.search_match`. Only the
    /// styling of spans depends on it: the number of rows never does.
    pub search: Option<&'a str>,
    /// The `[emoji_aliases]` of config.toml: the text drawn for a reaction by shortcode name.
    pub aliases: &'a std::collections::HashMap<String, String>,
    /// The server's custom emojis and how they are drawn now (`app::emoji`): asked after the
    /// aliases and the unicode table.
    pub emoji: crate::app::emoji::EmojiView<'a>,
    /// The attachment images and whether they are drawn (`app::attachments`): their box rows
    /// follow the caption and the text of a message that has an image.
    pub attach: crate::ui::attachment::AttachView<'a>,
    /// The user's own username, to tell their reactions from the others (`None` until known).
    pub own_user: Option<&'a str>,
    /// The id of the message the `unread` divider is drawn above, when this list is the open
    /// room (`App::pane_row_ctx`); `None` for every other list.
    pub unread_before: Option<&'a str>,
    /// The ids of the threads the server lists as unread for the room this list belongs to, which
    /// give a thread marker row its `new` mark; `None` for a list with no room of its own.
    pub unread_threads: Option<&'a std::collections::HashSet<String>>,
    /// True when the list is the thread pane: every message there is of the thread, so a reply
    /// shown in the channel carries no `[thread]` tag.
    pub in_thread: bool,
    /// The user's own id, to tell whether they follow a thread (`None` until known).
    pub own_id: Option<&'a str>,
    /// The longest pause, in seconds, between two messages of one author that still share a
    /// header (`continues`); `None` draws every message with its own. Set only for the room pane
    /// in the two-line layout and for the thread pane.
    pub grouping: Option<u32>,
    /// How the previews of a message's links are drawn (`link_preview` of config.toml).
    pub link_preview: crate::config::settings::LinkPreviewMode,
    /// The statuses of the users, for the dot after an author.
    pub presence: &'a crate::app::presence::Presence,
    /// The `author_presence` setting: no dot and no reserved column when false.
    pub author_presence: bool,
}

/// Display width of the widest formatted time among `msgs`, or 0 for an empty slice. Compact pads
/// every time to it, so bodies stay aligned at one x even for variable-width formats (A24).
pub fn time_column(msgs: &[Message], format: &TimeFormat, zone: Zone) -> usize {
    msgs.iter()
        .map(|m| format_ts(format, m.ts, zone).width())
        .max()
        .unwrap_or(0)
}

/// The status of the dot after the author of `msg`: only a normal, confirmed message with a real
/// author has one, only when the status is known and only while author dots are on.
fn author_status(msg: &Message, ctx: &RowCtx) -> Option<crate::data::Status> {
    if !ctx.author_presence
        || msg.kind != MessageKind::Normal
        || msg.send != SendState::Sent
        || msg.author == crate::api::map::UNKNOWN_AUTHOR
    {
        return None;
    }
    ctx.presence.get(&msg.author)
}

/// The author column and the gap after it in the compact layout at `width`. The gap is the two
/// spaces before the body, or, while author dots are on, one space and the dot cell (the wider
/// marker and a space) so the dots share one column. The author column is capped so the body keeps
/// `MIN_BODY`, and the dot cell goes with the author column when none is left.
fn compact_columns(ctx: &RowCtx, time_col: usize, width: usize) -> (usize, usize) {
    let dotted = if ctx.author_presence {
        1 + ctx.theme.presence_width()
    } else {
        2
    };
    let col = ctx
        .author_col
        .min(width.saturating_sub(time_col + 1 + dotted + MIN_BODY));
    (col, if col > 0 { dotted } else { 2 })
}

/// The columns the body of `msg` has at `width` columns in layout `ctx`: what is left of the row
/// after the prefix (Compact) or the two-column indent (TwoLine) and the thread tag, never fewer
/// than `MIN_BODY`. The one place this is worked out: `render_rows` uses it for the rows and the
/// terminal placement of an attachment image uses it to size the box the rows reserved.
pub fn body_width(msg: &Message, width: usize, ctx: &RowCtx) -> usize {
    let layout = if ctx.in_thread {
        MessageLayout::TwoLine
    } else {
        ctx.layout
    };
    match layout {
        MessageLayout::Compact => {
            let (time, _) = send_look(msg, ctx);
            let time_col = ctx.time_col.max(time.width());
            let (col, gap) = compact_columns(ctx, time_col, width);
            width
                .saturating_sub(time_col + 1 + col + gap + tag_width(msg, ctx))
                .max(MIN_BODY)
        }
        MessageLayout::TwoLine => width.saturating_sub(2 + tag_width(msg, ctx)).max(MIN_BODY),
    }
}

/// The styled rows of one message at `width` columns, laid out as `ctx` says.
///
/// Compact pads every author to `ctx.author_col` and every time to `ctx.time_col` so all bodies
/// start at the same x; TwoLine ignores both, because its body already sits at a shared column 2
/// (and its header keeps the full-length author and the unpadded time).
///
/// In both layouts the author name, and only the name, takes `theme.messages_author` (bold by
/// default) with its color from `palette::author_color` over `theme.author_palette`, keyed on the
/// full sanitized name, so truncation never changes a user's color. The time takes
/// `theme.messages_time` and body text `theme.messages_body`; padding and indent stay raw spans.
/// A `MessageKind::System` message takes `theme.messages_notice` for its author and its text.
///
/// An edited message (`msg.edited`) ends with `EDITED_MARKER` in `theme.messages_edited`: on the
/// last body row when it fits in the body width, on a row of its own otherwise. A
/// `MessageKind::Deleted` message is always one row, in both layouts: its author, its time and
/// `DELETED_TEXT`, all in `theme.messages_deleted`; it never shows a body.
///
/// The send state decides the rest (`send_look`, D-01, D-06): a `Queued` or `Sending` message draws
/// `theme.markers.sending` where its time would be and a `Failed` one `markers.failed`, an
/// `Unconfirmed` one `markers.unconfirmed`; the time cell, the author and the body then all take
/// `theme.messages_pending` (Queued, Sending) or `theme.messages_failed` (Failed, Unconfirmed).
/// The marker is padded and measured exactly like the time, so no body moves.
///
/// Compact caps the author column at `width - (time_col + 1 + 2 + MIN_BODY)` (saturating), so the
/// body keeps at least `MIN_BODY` columns. An author wider than the capped column is cut on a
/// grapheme boundary and ends in an ellipsis. When the width leaves no room the column is 0 and
/// the author is omitted; the body keeps `MIN_BODY` and the paragraph clips any overflow. The cap
/// lives here, so the renderer and the reducer's row model always use the same value.
pub fn render_rows(msg: &Message, width: u16, ctx: &RowCtx) -> Vec<Line<'static>> {
    let (time, state_style) = send_look(msg, ctx);
    let author = sanitize_line(&msg.author).into_owned();
    let deleted = msg.kind == MessageKind::Deleted;
    let time_style = if deleted {
        ctx.theme.messages_deleted
    } else {
        state_style.unwrap_or(ctx.theme.messages_time)
    };
    let system = msg.kind == MessageKind::System;
    let body_style = if deleted {
        ctx.theme.messages_deleted
    } else {
        state_style.unwrap_or(if system {
            ctx.theme.messages_notice
        } else {
            ctx.theme.messages_body
        })
    };
    // Keyed on the full sanitized name, before Compact truncates it, so a name keeps its color
    // at every width. An explicit fg on messages.author wins over the palette for every author.
    // A system message (D-15) draws its author dim like its text, outside the palette.
    let name = if deleted {
        ctx.theme.messages_deleted
    } else if let Some(style) = state_style {
        style
    } else if system {
        ctx.theme.messages_notice
    } else if ctx.theme.messages_author.fg.is_some() {
        ctx.theme.messages_author
    } else {
        ctx.theme
            .messages_author
            .fg(author_color(&author, &ctx.theme.author_palette))
    };
    let width = usize::from(width);
    // The thread pane always uses the two-line layout, whatever the setting.
    let layout = if ctx.in_thread {
        MessageLayout::TwoLine
    } else {
        ctx.layout
    };
    match layout {
        MessageLayout::Compact => {
            // A time wider than the room's column (not possible for a room's own messages) keeps
            // its own width, so the hanging indent still matches the first row.
            let time_col = ctx.time_col.max(time.width());
            let time = format!("{time}{}", " ".repeat(time_col - time.width()));
            let (col, gap) = compact_columns(ctx, time_col, width);
            let author = fit_author(&author, col).into_owned();
            // The dot cell takes the place of the last gap columns when the dots are on.
            let dotted = ctx.author_presence && col > 0;
            let cell_width = if dotted {
                ctx.theme.presence_width()
            } else {
                0
            };
            let pad = " ".repeat(col - author.width() + gap - cell_width);
            let dot = if dotted {
                ctx.theme
                    .presence_cell(author_status(msg, ctx), ratatui::style::Style::default())
            } else {
                Vec::new()
            };
            let prefix_width = time_col + 1 + col + gap;
            let body_width = body_width(msg, width, ctx);
            let indent = " ".repeat(prefix_width);
            quote_and_body_rows(msg, body_width, body_style, ctx)
                .into_iter()
                .enumerate()
                .map(|(i, mut spans)| {
                    if i == 0 {
                        let mut prefix =
                            vec![Span::styled(time.clone(), time_style), Span::raw(" ")];
                        prefix.push(Span::styled(author.clone(), name));
                        prefix.push(Span::raw(pad.clone()));
                        prefix.extend(dot.clone());
                        spans.splice(0..0, prefix);
                    } else {
                        spans.insert(0, Span::raw(indent.clone()));
                    }
                    Line::from(spans)
                })
                .collect()
        }
        MessageLayout::TwoLine => {
            let body_width = body_width(msg, width, ctx);
            // The author at the left and the time at the right edge, as in the thread pane. A
            // tombstone is one row: its text follows the author.
            let mut header = vec![Span::styled(author, name)];
            if let Some(status) = author_status(msg, ctx) {
                // Nothing is reserved for it: the gap before the time takes up the room.
                header.push(Span::raw(" "));
                header.push(Span::styled(
                    ctx.theme.markers.presence_dot(status).to_string(),
                    ctx.theme.presence_style(status),
                ));
            }
            if deleted {
                header.push(Span::raw("  "));
                header.push(Span::styled(DELETED_TEXT, body_style));
            }
            let used: usize = header.iter().map(|s| s.content.width()).sum();
            let gap = width.saturating_sub(used + time.width()).max(2);
            header.push(Span::raw(" ".repeat(gap)));
            header.push(Span::styled(time, time_style));
            if deleted {
                return vec![Line::from(header)];
            }
            std::iter::once(Line::from(header))
                .chain(
                    quote_and_body_rows(msg, body_width, body_style, ctx)
                        .into_iter()
                        .map(|mut spans| {
                            spans.insert(0, Span::raw("  "));
                            Line::from(spans)
                        }),
                )
                .collect()
        }
    }
}

/// The most rows of quoted text a message shows; a longer quote is cut and ends with `...`.
const QUOTE_MAX_ROWS: usize = 3;

/// The quote rows of `msg` at `width` columns, as spans without any prefix, above its body: the
/// quoted author and text as plain text behind the quote gutter of `theme.markers.quote`, in
/// `theme.messages_quote`, wrapped to `width` and cut after `QUOTE_MAX_ROWS` rows with `...`. A
/// message without a quote has none.
fn quote_rows(msg: &Message, width: usize, ctx: &RowCtx) -> Vec<Vec<Span<'static>>> {
    let Some(quote) = msg
        .quote
        .as_ref()
        .filter(|_| msg.kind == MessageKind::Normal)
    else {
        return Vec::new();
    };
    let gutter = format!("{} ", sanitize_line(&ctx.theme.markers.quote));
    let inner = width.saturating_sub(gutter.width()).max(MIN_BODY);
    let text = format!(
        "@{}: {}",
        sanitize_line(&quote.author),
        sanitize_line(&quote.text)
    );
    let mut rows = wrap_body(&text, inner);
    if rows.len() > QUOTE_MAX_ROWS {
        rows.truncate(QUOTE_MAX_ROWS);
        if let Some(last) = rows.last_mut() {
            while last.width() + 3 > inner {
                last.pop();
            }
            last.push_str("...");
        }
    }
    rows.into_iter()
        .map(|row| {
            vec![Span::styled(
                format!("{gutter}{row}"),
                ctx.theme.messages_quote,
            )]
        })
        .collect()
}

/// The quote rows of `msg` followed by its body rows, the thread-reply tag on the body's first row.
fn quote_and_body_rows(
    msg: &Message,
    width: usize,
    body_style: ratatui::style::Style,
    ctx: &RowCtx,
) -> Vec<Vec<Span<'static>>> {
    let mut rows = quote_rows(msg, width, ctx);
    rows.extend(tag_reply(msg, body_rows(msg, width, body_style, ctx), ctx));
    rows
}

/// The body rows of `msg` at `width` columns, as spans without any prefix. A deleted message is
/// the one `DELETED_TEXT` row. An edited message gets `EDITED_MARKER` (in `theme.messages_edited`)
/// after its last row when it fits in `width`, on a new row of its own (without the leading space)
/// when it does not. The body is drawn with its emoji shortcodes as emoji (see `draw_shortcodes`).
/// The reaction rows (`reaction_rows`) follow the last body row.
fn body_rows(
    msg: &Message,
    width: usize,
    body_style: ratatui::style::Style,
    ctx: &RowCtx,
) -> Vec<Vec<Span<'static>>> {
    if msg.kind == MessageKind::Deleted {
        return vec![vec![Span::styled(DELETED_TEXT, body_style)]];
    }
    let query = ctx
        .search
        .filter(|_| crate::app::search::highlightable(msg));
    // The emoji shortcodes of an ordinary message are drawn as emoji before the text is wrapped, so
    // widths are measured on what is on screen and the row model agrees with the pane. The stored
    // text is not changed. A system message is fixed text the client wrote itself.
    // Sanitising comes first: the emoji cells the next step writes are the client's own, and server
    // text must never be able to hold one.
    let clean = sanitize(&msg.body);
    let drawn = if msg.kind == MessageKind::Normal {
        crate::ui::emoji::draw_shortcodes(&clean, ctx.aliases, &ctx.emoji)
    } else {
        clean
    };
    let mut rows = text_rows(msg, &drawn, width, body_style, query, ctx);
    // The image boxes of the attachments come after the caption and the text (and the edited
    // marker), before the reactions. Their rows are decided from metadata, never from the bytes.
    rows.extend(crate::ui::attachment::image_rows(
        msg,
        width,
        &ctx.attach,
        ctx.theme.messages_notice,
    ));
    rows.extend(crate::ui::attachment::video_rows(
        msg,
        width,
        &ctx.attach,
        ctx.theme.messages_notice,
    ));
    // The link previews come after the attachments and before the reactions.
    rows.extend(crate::ui::link_preview::rows(msg, width, ctx));
    // The blocks an app attached (a poll) come after the previews.
    rows.extend(crate::ui::app_blocks::rows(msg, width, ctx));
    rows.extend(reaction_rows(msg, width, ctx));
    rows.extend(thread_rows(msg, width, ctx));
    rows
}

/// The text rows of a message body: what is left of `body_rows` once the emoji shortcodes are
/// drawn (`drawn`) and before the attachment, video, reaction and thread rows. They are the
/// expensive part of laying a message out (scanning, marking, wrapping, styling) and a function of
/// the values `TextEntry` holds, so they are kept between frames: a frame lays out every message
/// of the room twice, and an animated image makes one every `ANIMATION_TICK`.
///
/// Text that holds one of the client's own emoji cells is not kept: those cells name the frame of
/// an animated emoji, which changes with the clock.
fn text_rows(
    msg: &Message,
    drawn: &str,
    width: usize,
    body_style: ratatui::style::Style,
    query: Option<&str>,
    ctx: &RowCtx,
) -> Vec<Vec<Span<'static>>> {
    // A character of the range the emoji cells live in starts with the byte 0xF4 in UTF-8.
    let keep = !drawn.as_bytes().contains(&0xf4);
    if !keep {
        return compute_text_rows(msg, drawn, width, body_style, query, ctx);
    }
    let normal = msg.kind == MessageKind::Normal;
    let key = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        drawn.hash(&mut hasher);
        width.hash(&mut hasher);
        hasher.finish()
    };
    let same = |e: &TextEntry| {
        e.drawn == drawn
            && e.width == width
            && e.body_style == body_style
            && e.normal == normal
            && e.edited == msg.edited
            && e.refs.as_ref() == msg.refs.as_ref().filter(|_| normal)
            && e.query.as_deref() == query
            && e.own.as_deref() == ctx.own_user.filter(|_| normal)
    };
    let hit = TEXT_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if !cache.look.as_ref().is_some_and(|l| l.matches(ctx.theme)) {
            cache.entries.clear();
            cache.look = Some(TextLook::of(ctx.theme));
        }
        cache
            .entries
            .get(&key)
            .filter(|e| same(e))
            .map(|e| e.rows.clone())
    });
    if let Some(rows) = hit {
        return (*rows).clone();
    }
    let rows = compute_text_rows(msg, drawn, width, body_style, query, ctx);
    TEXT_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.entries.len() >= TEXT_CACHE_MAX {
            cache.entries.clear();
        }
        cache.entries.insert(
            key,
            TextEntry {
                drawn: drawn.to_string(),
                width,
                body_style,
                normal,
                edited: msg.edited,
                refs: msg.refs.clone().filter(|_| normal),
                query: query.map(str::to_string),
                own: ctx.own_user.filter(|_| normal).map(str::to_string),
                rows: std::rc::Rc::new(rows.clone()),
            },
        );
    });
    rows
}

/// The most text rows kept. When it is reached the cache starts again, which is cheaper than
/// working out which are old, and a room that fits keeps all its messages.
const TEXT_CACHE_MAX: usize = 8192;

thread_local! {
    /// The text rows of the messages drawn so far, by the hash of their text and width. Only the
    /// thread that draws uses it.
    static TEXT_CACHE: std::cell::RefCell<TextCache> = std::cell::RefCell::new(TextCache::default());
}

#[derive(Default)]
struct TextCache {
    /// The styles the cached rows were made with; another look empties the cache.
    look: Option<TextLook>,
    entries: std::collections::HashMap<u64, TextEntry>,
}

/// The theme values the text rows read besides the body style, which is part of the entry: the
/// styles of what they draw, and the two marker strings they put in front of a bullet and a quote.
#[derive(Clone, PartialEq)]
struct TextLook {
    edited: ratatui::style::Style,
    search_match: ratatui::style::Style,
    custom_emoji: ratatui::style::Style,
    mentions: [ratatui::style::Style; 4],
    markdown: [ratatui::style::Style; 5],
    blocks: [ratatui::style::Style; 7],
    bullet: String,
    quote: String,
}

impl TextLook {
    fn of(theme: &crate::config::Theme) -> TextLook {
        TextLook {
            edited: theme.messages_edited,
            search_match: theme.search_match,
            custom_emoji: theme.messages_custom_emoji,
            mentions: [
                theme.messages_mention,
                theme.messages_mention_self,
                theme.messages_mention_group,
                theme.messages_channel,
            ],
            markdown: [
                theme.messages_bold,
                theme.messages_italic,
                theme.messages_strike,
                theme.messages_code,
                theme.messages_link,
            ],
            blocks: [
                theme.messages_heading,
                theme.messages_quote,
                theme.messages_code_block,
                theme.messages_rule,
                theme.messages_list_marker,
                theme.messages_table_header,
                theme.messages_table_border,
            ],
            bullet: theme.markers.bullet.clone(),
            quote: theme.markers.quote.clone(),
        }
    }

    /// True when `theme` gives the values this look was made from, without building another.
    fn matches(&self, theme: &crate::config::Theme) -> bool {
        self.edited == theme.messages_edited
            && self.search_match == theme.search_match
            && self.custom_emoji == theme.messages_custom_emoji
            && self.mentions
                == [
                    theme.messages_mention,
                    theme.messages_mention_self,
                    theme.messages_mention_group,
                    theme.messages_channel,
                ]
            && self.markdown
                == [
                    theme.messages_bold,
                    theme.messages_italic,
                    theme.messages_strike,
                    theme.messages_code,
                    theme.messages_link,
                ]
            && self.blocks
                == [
                    theme.messages_heading,
                    theme.messages_quote,
                    theme.messages_code_block,
                    theme.messages_rule,
                    theme.messages_list_marker,
                    theme.messages_table_header,
                    theme.messages_table_border,
                ]
            && self.bullet == theme.markers.bullet
            && self.quote == theme.markers.quote
    }
}

/// One kept text: the inputs the rows were made from, compared whole on every use, so a row is
/// only reused for exactly the same inputs.
struct TextEntry {
    drawn: String,
    width: usize,
    body_style: ratatui::style::Style,
    normal: bool,
    edited: bool,
    refs: Option<crate::data::Refs>,
    query: Option<String>,
    own: Option<String>,
    rows: std::rc::Rc<Vec<Vec<Span<'static>>>>,
}

/// The text rows, made from scratch: see `text_rows`.
fn compute_text_rows(
    msg: &Message,
    drawn: &str,
    width: usize,
    body_style: ratatui::style::Style,
    query: Option<&str>,
    ctx: &RowCtx,
) -> Vec<Vec<Span<'static>>> {
    let mut inside = false;
    let mut rows = if msg.kind == MessageKind::Normal {
        message_block_rows(
            drawn,
            msg.refs.as_ref(),
            ctx.own_user,
            ctx.theme,
            width,
            body_style,
            query,
            &mut inside,
        )
    } else {
        // A system message is fixed text the client wrote itself: no markdown, no blocks.
        let mut open = crate::ui::markdown::Open::default();
        wrap_clean(drawn, width)
            .into_iter()
            .map(|row| {
                let (row, marks) = crate::ui::markdown::strip(&row, &mut open);
                let spans = highlight_row(row, body_style, query, ctx.theme, &marks);
                crate::ui::emoji::expand(spans, ctx.theme.messages_custom_emoji, &mut inside)
            })
            .collect()
    };
    if msg.edited {
        let last_width: usize = rows.last().map_or(0, |row: &Vec<Span<'static>>| {
            row.iter().map(|s| s.content.width()).sum()
        });
        if last_width + EDITED_MARKER.width() <= width {
            if let Some(last) = rows.last_mut() {
                last.push(Span::styled(EDITED_MARKER, ctx.theme.messages_edited));
            }
        } else {
            rows.push(vec![Span::styled(
                EDITED_MARKER.trim_start(),
                ctx.theme.messages_edited,
            )]);
        }
    }
    rows
}

/// What the layout of a table reads besides its cells.
struct TableSpec<'a> {
    refs: Option<&'a crate::data::Refs>,
    own: Option<&'a str>,
    theme: &'a crate::config::Theme,
    width: usize,
    body_style: ratatui::style::Style,
    query: Option<&'a str>,
}

/// The rows of a table, in a box (`ui::table`): a top border, the header in the header style, a line
/// under it, the rows and a bottom border, in columns that are as wide as their widest cell and
/// shrink to fit `spec.width`. The columns are the header's cells; a row with more cells loses the
/// extra ones and one with fewer leaves the rest empty. Every cell goes through the inline pipeline
/// of a paragraph and wraps inside its column, so a row takes as many rows as its tallest cell.
fn table_rows(
    header: &[String],
    aligns: &[crate::ui::blocks::Align],
    body: &[Vec<String>],
    spec: &TableSpec,
    inside: &mut bool,
) -> Vec<Vec<Span<'static>>> {
    use crate::ui::markdown;
    use crate::ui::table::{self, Line};
    let columns = header.len();
    // A cell as marked text: inline markdown and mentions are zero-width markers, as in a paragraph.
    let prepare = |text: &str| -> String {
        let parsed = markdown::scan_line(text);
        let tokens = crate::ui::mention::tokens(text, spec.refs, spec.own);
        markdown::mark(text, &parsed, &tokens).into_owned()
    };
    let head: Vec<String> = header.iter().map(|c| prepare(c)).collect();
    let grid: Vec<Vec<String>> = body
        .iter()
        .map(|row| {
            (0..columns)
                .map(|j| row.get(j).map_or_else(String::new, |c| prepare(c)))
                .collect()
        })
        .collect();
    let drawn_width = |marked: &str| {
        markdown::strip(marked, &mut markdown::Open::default())
            .0
            .width()
    };
    let natural: Vec<usize> = (0..columns)
        .map(|j| {
            std::iter::once(&head[j])
                .chain(grid.iter().map(|row| &row[j]))
                .map(|cell| drawn_width(cell))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let widths = table::column_widths(&natural, spec.width);
    let border_style = spec.body_style.patch(spec.theme.messages_table_border);
    let line = |kind: Line| vec![Span::styled(table::border(&widths, kind), border_style)];
    let header_style = spec.body_style.patch(spec.theme.messages_table_header);
    let mut rows = vec![line(Line::Top)];
    rows.extend(cell_rows(
        &head,
        &widths,
        aligns,
        header_style,
        spec,
        inside,
    ));
    rows.push(line(Line::Middle));
    for row in &grid {
        rows.extend(cell_rows(
            row,
            &widths,
            aligns,
            spec.body_style,
            spec,
            inside,
        ));
    }
    rows.push(line(Line::Bottom));
    rows
}

/// The rows of one row of a table: each cell wrapped at its column and aligned in it, with a border
/// and a blank on each side, the shorter cells padded with blanks, so every row is as wide as the
/// box.
fn cell_rows(
    cells: &[String],
    widths: &[usize],
    aligns: &[crate::ui::blocks::Align],
    style: ratatui::style::Style,
    spec: &TableSpec,
    inside: &mut bool,
) -> Vec<Vec<Span<'static>>> {
    use crate::ui::{markdown, table};
    let border = Span::styled(
        "\u{2502}",
        spec.body_style.patch(spec.theme.messages_table_border),
    );
    let wrapped: Vec<Vec<String>> = cells
        .iter()
        .zip(widths)
        .map(|(cell, &w)| wrap_clean(cell, w))
        .collect();
    let height = wrapped.iter().map(Vec::len).max().unwrap_or(1);
    let mut opens = vec![markdown::Open::default(); cells.len()];
    (0..height)
        .map(|k| {
            let mut out: Vec<Span<'static>> = vec![border.clone()];
            for (j, &w) in widths.iter().enumerate() {
                let (spans, text_width) = match wrapped[j].get(k) {
                    Some(row) => {
                        let (clean, marks) = markdown::strip(row, &mut opens[j]);
                        let text_width = clean.width();
                        let spans = highlight_row(clean, style, spec.query, spec.theme, &marks);
                        let spans = crate::ui::emoji::expand(
                            spans,
                            spec.theme.messages_custom_emoji,
                            inside,
                        );
                        (spans, text_width)
                    }
                    None => (Vec::new(), 0),
                };
                let align = aligns.get(j).copied().unwrap_or_default();
                let (before, after) = table::padding(text_width, w, align);
                out.push(Span::raw(" ".repeat(1 + before)));
                out.extend(spans);
                out.push(Span::raw(" ".repeat(after + 1)));
                out.push(border.clone());
            }
            out
        })
        .collect()
}

/// The rows `text` is drawn as in a message of ordinary text, at `width` columns and over `base`:
/// blocks, inline markdown and all, with no server mention list. For text that is built into the
/// app, such as the help examples, so they are drawn by the layout a message uses.
pub fn markdown_rows(
    text: &str,
    width: usize,
    base: ratatui::style::Style,
    theme: &crate::config::Theme,
) -> Vec<Vec<Span<'static>>> {
    message_block_rows(text, None, None, theme, width, base, None, &mut false)
}

/// The least columns a list item's text keeps however deeply it is nested.
const MIN_ITEM_TEXT: usize = 8;

/// The rows of an ordinary message, a line at a time: every line goes through one path with a
/// prefix (empty for a paragraph) for its first row, the same width of blanks for the rows after it,
/// and its text wrapped at what is left. Inline markdown (`ui::markdown`) and mentions
/// (`ui::mention`) go through the wrapping as zero-width markers, so a style or a token cut by a
/// wrap keeps its style on both rows and hidden delimiters are not measured. The lines of a fenced
/// block are drawn as written, and its fences not at all.
#[allow(clippy::too_many_arguments)]
fn message_block_rows(
    drawn: &str,
    refs: Option<&crate::data::Refs>,
    own: Option<&str>,
    theme: &crate::config::Theme,
    width: usize,
    body_style: ratatui::style::Style,
    query: Option<&str>,
    inside: &mut bool,
) -> Vec<Vec<Span<'static>>> {
    use crate::ui::blocks::{self, Kind, Marker};
    let mut rows = Vec::new();
    let lines = blocks::parse(drawn);
    let mut at = 0;
    while at < lines.len() {
        let line = &lines[at];
        at += 1;
        let content = &drawn[line.content.clone()];
        // The prefix of the first row, the prefix of the rows after it, and the style of the text.
        let (first, rest, style) = match &line.kind {
            Kind::Fence => continue,
            Kind::Rule => {
                rows.push(vec![Span::styled(
                    "\u{2500}".repeat(width),
                    body_style.patch(theme.messages_rule),
                )]);
                continue;
            }
            Kind::Code => {
                let style = body_style.patch(theme.messages_code_block);
                rows.extend(code_rows(content, width, style, query, theme));
                continue;
            }
            // A table is drawn from all its lines together: the header, the delimiter row after it
            // and the rows that follow.
            Kind::Table(blocks::TableLine::Header) => {
                let aligns = match lines.get(at).map(|l| &l.kind) {
                    Some(Kind::Table(blocks::TableLine::Delimiter(aligns))) => aligns.clone(),
                    _ => Vec::new(),
                };
                at += 1;
                let mut body = Vec::new();
                while let Some(l) = lines.get(at) {
                    if !matches!(l.kind, Kind::Table(blocks::TableLine::Row)) {
                        break;
                    }
                    body.push(blocks::cells(&drawn[l.content.clone()]).unwrap_or_default());
                    at += 1;
                }
                let header = blocks::cells(content).unwrap_or_default();
                let spec = TableSpec {
                    refs,
                    own,
                    theme,
                    width,
                    body_style,
                    query,
                };
                rows.extend(table_rows(&header, &aligns, &body, &spec, inside));
                continue;
            }
            // A delimiter row or a row is always reached through its header; one that is not is text.
            Kind::Paragraph | Kind::Table(_) => (Vec::new(), None, body_style),
            Kind::Heading => (Vec::new(), None, body_style.patch(theme.messages_heading)),
            // A bare `>` draws nothing, as in the web client: there is no empty row in a quote.
            Kind::Quote if content.is_empty() => continue,
            Kind::Quote => {
                let gutter = format!("{} ", sanitize_line(&theme.markers.quote));
                let span = Span::styled(gutter, body_style.patch(theme.messages_quote));
                // The gutter is on every row of a quote, wrapped or not.
                (vec![span.clone()], Some(vec![span]), body_style)
            }
            Kind::Item { marker, depth } => {
                let text = match marker {
                    Marker::Bullet => sanitize_line(&theme.markers.bullet).into_owned(),
                    Marker::Ordered(number) => format!("{number}."),
                    Marker::Task(true) => "[x]".to_string(),
                    Marker::Task(false) => "[ ]".to_string(),
                };
                let marker_width = text.width() + 1;
                let indent = (2 * depth).min(width.saturating_sub(marker_width + MIN_ITEM_TEXT));
                let mut spans = Vec::new();
                if indent > 0 {
                    spans.push(Span::raw(" ".repeat(indent)));
                }
                spans.push(Span::styled(
                    format!("{text} "),
                    body_style.patch(theme.messages_list_marker),
                ));
                (spans, None, body_style)
            }
        };
        let prefix_width: usize = first.iter().map(|s| s.content.width()).sum();
        let content_width = width.saturating_sub(prefix_width).max(1);
        let parsed = crate::ui::markdown::scan_line(content);
        let tokens = crate::ui::mention::tokens(content, refs, own);
        let marked = crate::ui::markdown::mark(content, &parsed, &tokens);
        let mut open = crate::ui::markdown::Open::default();
        for (i, row) in wrap_clean(&marked, content_width).into_iter().enumerate() {
            let (row, marks) = crate::ui::markdown::strip(&row, &mut open);
            let spans = highlight_row(row, style, query, theme, &marks);
            let spans = crate::ui::emoji::expand(spans, theme.messages_custom_emoji, inside);
            let mut out = if i == 0 {
                first.clone()
            } else if let Some(rest) = &rest {
                rest.clone()
            } else if prefix_width > 0 {
                // A list item continues under its text.
                vec![Span::raw(" ".repeat(prefix_width))]
            } else {
                Vec::new()
            };
            out.extend(spans);
            rows.push(out);
        }
    }
    rows
}

/// The rows of one line of a fenced block: as written, wrapped at `width`, and padded with blanks
/// in the block's style to `width`, so a background on the style makes a block and not ragged text.
fn code_rows(
    content: &str,
    width: usize,
    style: ratatui::style::Style,
    query: Option<&str>,
    theme: &crate::config::Theme,
) -> Vec<Vec<Span<'static>>> {
    wrap_clean(content, width)
        .into_iter()
        .map(|row| {
            let used = row.width();
            let mut spans = highlight_row(row, style, query, theme, &[]);
            if used < width {
                spans.push(Span::styled(" ".repeat(width - used), style));
            }
            spans
        })
        .collect()
}

/// The text of the thread marker row of a message with replies: `-> 3 replies, last 14:02`, or
/// `-> 1 reply, last 14:02`; without a last-reply time just the count. A thread the user follows
/// ends with `, following`. Plain ASCII, so the row is
/// one cell per character.
fn thread_marker_text(msg: &Message, ctx: &RowCtx) -> String {
    let count = msg.tcount;
    let noun = if count == 1 { "reply" } else { "replies" };
    // The thread pane's title already says it, so its parent's row does not repeat it.
    let following = if !ctx.in_thread && ctx.own_id.is_some_and(|id| msg.followed_by(id)) {
        ", following"
    } else {
        ""
    };
    let new = if thread_is_unread(msg, ctx) {
        THREAD_UNREAD_WORD_SUFFIX
    } else {
        ""
    };
    match msg.tlm {
        Some(tlm) => format!(
            "-> {count} {noun}, last {}{following}{new}",
            format_ts(ctx.time_format, tlm, ctx.zone)
        ),
        None => format!("-> {count} {noun}{following}{new}"),
    }
}

/// What ends the marker row of a thread with replies the user has not read; its last word is drawn
/// in `theme.messages_thread_unread`.
const THREAD_UNREAD_WORD_SUFFIX: &str = ", new";

/// True when the server lists the thread whose parent is `msg` as unread. The state is the
/// server's: it is never worked out from the replies the app holds.
fn thread_is_unread(msg: &Message, ctx: &RowCtx) -> bool {
    ctx.unread_threads
        .is_some_and(|threads| threads.contains(&msg.id))
}

/// What starts the body of a reply that is also shown in the channel, in
/// `theme.messages_thread_reply_hint`. Its width is what the text of such a reply gives up.
const THREAD_REPLY_TAG: &str = "[thread] ";

/// True when the body of `msg` starts with the thread-reply tag: a reply that is also shown in
/// the channel.
fn shows_reply_mark(msg: &Message, ctx: &RowCtx) -> bool {
    !ctx.in_thread && msg.tmid.is_some() && msg.tshow && msg.kind != MessageKind::Deleted
}

/// A reply shown in the channel as body rows: the first row starts with `THREAD_REPLY_TAG`, the
/// others are indented by its width so the text lines up, and every text span is italic. Any other
/// message is returned as it is.
fn tag_reply(
    msg: &Message,
    rows: Vec<Vec<Span<'static>>>,
    ctx: &RowCtx,
) -> Vec<Vec<Span<'static>>> {
    if !shows_reply_mark(msg, ctx) {
        return rows;
    }
    rows.into_iter()
        .enumerate()
        .map(|(i, spans)| {
            let lead = if i == 0 {
                Span::styled(
                    THREAD_REPLY_TAG,
                    ctx.theme
                        .messages_thread_reply_hint
                        .add_modifier(ratatui::style::Modifier::ITALIC),
                )
            } else {
                Span::raw(" ".repeat(THREAD_REPLY_TAG.len()))
            };
            let mut out = vec![lead];
            out.extend(spans.into_iter().map(|mut span| {
                span.style = span.style.add_modifier(ratatui::style::Modifier::ITALIC);
                span
            }));
            out
        })
        .collect()
}

/// Columns the tag takes from the body of `msg`: 0 unless it is a reply shown in the channel.
fn tag_width(msg: &Message, ctx: &RowCtx) -> usize {
    if shows_reply_mark(msg, ctx) {
        THREAD_REPLY_TAG.len()
    } else {
        0
    }
}

/// The thread marker row of `msg` at `width` columns, as spans without any prefix, after the body
/// and the reaction rows: `theme.messages_thread` on a message that has replies, wrapped to
/// `width`. Any other message has none. (A reply shown in the channel is tagged at the start of
/// its body instead, see `tag_reply`.)
fn thread_rows(msg: &Message, width: usize, ctx: &RowCtx) -> Vec<Vec<Span<'static>>> {
    if msg.tmid.is_some() || msg.tcount == 0 {
        return Vec::new();
    }
    let unread = thread_is_unread(msg, ctx);
    // An unread thread's whole marker row takes the unread style, so it stands out in the pane.
    let style = if unread {
        ctx.theme.messages_thread_unread
    } else {
        ctx.theme.messages_thread
    };
    wrap_clean(&thread_marker_text(msg, ctx), width)
        .into_iter()
        .map(|row| vec![Span::styled(row, style)])
        .collect()
}

/// What sits between two reactions of a row.
const REACTION_GAP: &str = "  ";

/// The reaction rows of `msg` at `width` columns, as spans without any prefix: one item per
/// reaction, `glyph count` (the glyph from `ui::emoji::resolve`, the count the number of users),
/// in the order the server lists them, joined by `REACTION_GAP` and wrapped by whole items. An item
/// wider than `width` is cut with an ellipsis. The user's own reactions take
/// `theme.messages_reactions_own`, the others `theme.messages_reactions`. Usernames never appear
/// here (the popup shows them). No reactions, no rows.
fn reaction_rows(msg: &Message, width: usize, ctx: &RowCtx) -> Vec<Vec<Span<'static>>> {
    let mut rows: Vec<Vec<Span<'static>>> = Vec::new();
    let mut used = 0;
    for reaction in &msg.reactions {
        // A custom emoji is written as the client's own cells (its image, a stand-in or its name,
        // see `ui::emoji`) and expanded into spans below; anything else is `resolve`.
        let label =
            match crate::ui::emoji::lookup_found(&reaction.name, ctx.aliases, ctx.emoji.custom) {
                Some(crate::ui::emoji::Found::Glyph(glyph)) => glyph,
                Some(crate::ui::emoji::Found::Custom(own)) => {
                    crate::ui::emoji::custom_cells(&own, ctx.emoji.look(&own))
                }
                None => crate::ui::emoji::resolve(&reaction.name, ctx.aliases),
            };
        let text = format!("{label} {}", reaction.users.len());
        let text = fit_author(&text, width).into_owned();
        let own = ctx
            .own_user
            .is_some_and(|me| reaction.users.iter().any(|user| user == me));
        let style = if own {
            ctx.theme.messages_reactions_own
        } else {
            ctx.theme.messages_reactions
        };
        // Every cell measures one column, like what it is drawn as, so the width is the same
        // before and after the expansion.
        let item = text.width();
        let spans = crate::ui::emoji::expand(
            vec![Span::styled(text, style)],
            ctx.theme.messages_custom_emoji,
            &mut false,
        );
        match rows.last_mut() {
            Some(row) if used + REACTION_GAP.width() + item <= width => {
                row.push(Span::raw(REACTION_GAP));
                row.extend(spans);
                used += REACTION_GAP.width() + item;
            }
            _ => {
                rows.push(spans);
                used = item;
            }
        }
    }
    rows
}

/// One wrapped body row as spans: the text outside a search match in `body_style`, each match in
/// `theme.search_match`, and each of `marks` (the styles and mentions of the row, from
/// `markdown::strip`) laid over `body_style`: the markdown styles first, in their fixed order, then
/// the kind of mention; a search match wins where it meets either. Without a query or a mark in
/// this row it is the one plain span. A search match that crosses a wrap boundary is found in
/// neither row and so is not highlighted (it still counts when jumping, which looks at the whole
/// body).
pub(crate) fn highlight_row(
    row: String,
    body_style: ratatui::style::Style,
    query: Option<&str>,
    theme: &crate::config::Theme,
    marks: &[(std::ops::Range<usize>, crate::ui::markdown::Mark)],
) -> Vec<Span<'static>> {
    let ranges = query.map_or_else(Vec::new, |q| crate::app::search::find(&row, q));
    if ranges.is_empty() && marks.is_empty() {
        return vec![Span::styled(row, body_style)];
    }
    // Cut the row wherever a search match or a mark starts or ends, then style each piece.
    let mut cuts: Vec<usize> = ranges
        .iter()
        .map(|r| (r.start, r.end))
        .chain(marks.iter().map(|(r, _)| (r.start, r.end)))
        .flat_map(|(a, b)| [a, b])
        .chain([0, row.len()])
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|w| (w[0], w[1]))
        .map(|(a, b)| {
            let style = if ranges.iter().any(|r| r.start <= a && b <= r.end) {
                theme.search_match
            } else {
                crate::ui::markdown::piece_style(marks, a, b, body_style, theme)
            };
            Span::styled(row[a..b].to_string(), style)
        })
        .collect()
}

/// What takes the time's place in a message's first row, and the style of the time cell, the
/// author and the body when the send state overrides the normal look (D-01). One match on
/// `msg.send`, so every row of every state is chosen in one place.
fn send_look(msg: &Message, ctx: &RowCtx) -> (String, Option<ratatui::style::Style>) {
    match msg.send {
        SendState::Queued { .. } | SendState::Sending => (
            sanitize_line(&ctx.theme.markers.sending).into_owned(),
            Some(ctx.theme.messages_pending),
        ),
        SendState::Failed => (
            sanitize_line(&ctx.theme.markers.failed).into_owned(),
            Some(ctx.theme.messages_failed),
        ),
        SendState::Unconfirmed => (
            sanitize_line(&ctx.theme.markers.unconfirmed).into_owned(),
            Some(ctx.theme.messages_failed),
        ),
        SendState::Sent => (format_ts(ctx.time_format, msg.ts, ctx.zone), None),
    }
}

/// Number of rows `render_rows` produces for this message.
pub fn message_rows(msg: &Message, width: u16, ctx: &RowCtx) -> usize {
    render_rows(msg, width, ctx).len()
}

/// The day divider drawn above `msg`, or `None` when it falls on the same day as `prev` (the message
/// above it in the list). The first message of a list (`prev` is `None`) gets one, so the list
/// always says what day it starts on. A message whose time cannot be represented gets none. The
/// divider is one row of `width` columns: `── YYYY-MM-DD ───…` in `theme.messages_time`.
pub fn divider_row(
    msg: &Message,
    prev: Option<&Message>,
    width: u16,
    ctx: &RowCtx,
) -> Option<Line<'static>> {
    let day = day_of(msg.ts, ctx.zone)?;
    if prev.and_then(|p| day_of(p.ts, ctx.zone)) == Some(day) {
        return None;
    }
    let mut text = format!("── {} ", day.format("%Y-%m-%d"));
    let width = usize::from(width);
    let fill = width.saturating_sub(text.chars().count());
    text.extend(std::iter::repeat_n('─', fill));
    // Chars are all one column wide here; a width narrower than the label clips it.
    let text: String = text.chars().take(width).collect();
    Some(Line::from(Span::styled(text, ctx.theme.messages_time)))
}

/// The `unread` divider drawn above `msg`, or `None` when the divider is not above this message.
/// It is one row of `width` columns, `── unread ───…`, in `theme.messages_unread_divider`.
pub fn unread_row(msg: &Message, width: u16, ctx: &RowCtx) -> Option<Line<'static>> {
    if ctx.unread_before != Some(msg.id.as_str()) {
        return None;
    }
    let mut text = String::from("── unread ");
    let width = usize::from(width);
    let fill = width.saturating_sub(text.chars().count());
    text.extend(std::iter::repeat_n('─', fill));
    let text: String = text.chars().take(width).collect();
    Some(Line::from(Span::styled(
        text,
        ctx.theme.messages_unread_divider,
    )))
}

/// True when `msg` continues the group `prev` belongs to, whose first message is `head`: it is
/// drawn without a header row. Needs `ctx.grouping`, two `Normal`, `Sent` messages of one author
/// and thread, `msg` no more than that many seconds after `head` (the group's first message, so a
/// long burst splits where the time runs out), no divider above `msg`, and no thread marker row
/// under `prev`. `head` is `prev` itself when `prev` starts its group.
pub fn continues(
    msg: &Message,
    prev: Option<&Message>,
    head: Option<&Message>,
    ctx: &RowCtx,
) -> bool {
    let (Some(gap), Some(prev), Some(head)) = (ctx.grouping, prev, head) else {
        return false;
    };
    let plain = |m: &Message| m.kind == MessageKind::Normal && m.send == SendState::Sent;
    plain(msg)
        && msg.quote.is_none()
        && plain(prev)
        && msg.author == prev.author
        && msg.tmid == prev.tmid
        && msg.ts >= prev.ts
        && (0..=i64::from(gap)).contains(&(msg.ts - head.ts))
        && divider_row(msg, Some(prev), 0, ctx).is_none()
        && ctx.unread_before != Some(msg.id.as_str())
        && !(prev.tmid.is_none() && prev.tcount > 0)
}

/// For every message of `msgs`, whether it continues the one before it (`continues`), tracking
/// where each group started. One pass, so the drawing and the row model share the answer.
pub fn continuation_flags(msgs: &[Message], ctx: &RowCtx) -> Vec<bool> {
    let mut head = 0;
    (0..msgs.len())
        .map(|i| {
            let prev = i.checked_sub(1).map(|p| &msgs[p]);
            let joins = continues(&msgs[i], prev, Some(&msgs[head]), ctx);
            if !joins {
                head = i;
            }
            joins
        })
        .collect()
}

/// The lines `msg` takes in a list: its dividers (0 to 2), then its rows, without the header row
/// when it `continues` the group before it (see `continuation_flags`). The drawing and the
/// reducer's row model both come through here, so scrolling agrees with what is drawn. Also
/// returns how many leading lines are dividers, so a caller can leave them out of the cursor
/// highlight.
pub fn block_lines(
    msg: &Message,
    prev: Option<&Message>,
    continues: bool,
    width: u16,
    ctx: &RowCtx,
) -> (usize, Vec<Line<'static>>) {
    let mut lines: Vec<Line<'static>> = Vec::new();
    lines.extend(divider_row(msg, prev, width, ctx));
    lines.extend(unread_row(msg, width, ctx));
    let dividers = lines.len();
    let mut rows = render_rows(msg, width, ctx);
    if continues {
        rows.remove(0);
    }
    lines.extend(rows);
    (dividers, lines)
}

/// Rows `msg` takes in a list: the length of `block_lines`.
pub fn block_rows(
    msg: &Message,
    prev: Option<&Message>,
    continues: bool,
    width: u16,
    ctx: &RowCtx,
) -> usize {
    block_lines(msg, prev, continues, width, ctx).1.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::config::Theme;
    use crate::data::{RoomId, fake};
    use crate::ui::palette::{DEFAULT_AUTHOR_PALETTE, author_color};
    use ratatui::style::{Color, Modifier, Style};

    fn msg(author: &str, body: &str) -> Message {
        Message {
            edited: false,
            plain_text: true,
            tmid: None,
            tshow: false,
            tcount: 0,
            tlm: None,
            followers: None,
            refs: None,
            quote: None,
            previews: Vec::new(),
            blocks: Vec::new(),
            attachments: Vec::new(),
            reactions: Vec::new(),
            id: "m-0".to_string(),
            room_id: RoomId("general".to_string()),
            author: author.to_string(),
            ts: 0,
            body: body.to_string(),
            kind: MessageKind::Normal,
            send: crate::data::SendState::Sent,
        }
    }

    /// `render_rows` with the Phase 1 context: default format, UTC, a 5-column time.
    fn rows_at(
        m: &Message,
        width: u16,
        layout: MessageLayout,
        author_col: usize,
    ) -> Vec<Line<'static>> {
        let format = TimeFormat::default();
        let theme = Theme::default();
        let ctx = RowCtx {
            layout,
            author_col,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        render_rows(m, width, &ctx)
    }

    /// `render_rows` with `theme` in place of the default one.
    fn rows_themed(
        m: &Message,
        width: u16,
        layout: MessageLayout,
        theme: &Theme,
    ) -> Vec<Line<'static>> {
        let format = TimeFormat::default();
        let ctx = RowCtx {
            layout,
            author_col: solo(m),
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        render_rows(m, width, &ctx)
    }

    fn count_at(m: &Message, width: u16, layout: MessageLayout, author_col: usize) -> usize {
        rows_at(m, width, layout, author_col).len()
    }

    fn text(line: &Line<'_>) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    fn texts(lines: &[Line<'_>]) -> Vec<String> {
        lines.iter().map(text).collect()
    }

    fn assert_clean(rows: &[String]) {
        for row in rows {
            for c in row.chars() {
                assert!(!c.is_control(), "control char U+{:04X}", c as u32);
                assert!(
                    !matches!(c as u32, 0x202a..=0x202e | 0x2066..=0x2069),
                    "bidi char U+{:04X}",
                    c as u32
                );
            }
        }
    }

    /// The author column a room holding only `m` would have.
    fn solo(m: &Message) -> usize {
        author_column(std::slice::from_ref(m))
    }

    #[test]
    fn time_column_alignment() {
        let format = TimeFormat::parse("%B %d").expect("valid");
        let jan = Message {
            ts: 0,
            ..msg("bob", "hi")
        };
        let may = Message {
            ts: 10_368_000,
            ..msg("bob", "hi")
        };
        let msgs = [jan, may];
        assert_eq!(time_column(&msgs, &format, Zone::Utc), 10);
        assert_eq!(time_column(&[], &format, Zone::Utc), 0);
        let theme = Theme::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: 3,
            time_col: 10,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        let bodies: Vec<usize> = msgs
            .iter()
            .map(|m| {
                let t = text(&render_rows(m, 60, &ctx)[0]);
                t.find("hi").expect("body present")
            })
            .collect();
        assert_eq!(bodies, vec![16, 16]);
    }

    #[test]
    fn custom_format_compact_prefix() {
        let format = TimeFormat::parse("%Y-%m-%d %H:%M").expect("valid");
        let m = Message {
            ts: 1_794_614_400,
            ..msg("bob", "hi")
        };
        let msgs = std::slice::from_ref(&m);
        let theme = Theme::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: author_column(msgs),
            time_col: time_column(msgs, &format, Zone::Utc),
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        let rows = render_rows(&m, 60, &ctx);
        let first = &rows[0].spans[0];
        assert_eq!(first.content, "2026-11-14 00:00");
        assert_eq!(first.style.fg, Some(Color::Gray));
        assert_eq!(text(&rows[0]), "2026-11-14 00:00 bob  hi");
    }

    #[test]
    fn compact_author_colored() {
        let rows = rows_at(&msg("bob", "hi"), 60, MessageLayout::Compact, 5);
        assert_eq!(texts(&rows), vec!["00:00 bob    hi".to_string()]);
        let spans = &rows[0].spans;
        assert_eq!(spans[2].content, "bob");
        assert_eq!(
            spans[2].style.fg,
            Some(author_color("bob", &DEFAULT_AUTHOR_PALETTE))
        );
        assert!(spans[2].style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(spans[3].style, Style::default());
        assert_eq!(spans[4].style, Style::default());
        // The time is a plain light grey, not dimmed.
        assert_eq!(spans[0].style.fg, Some(Color::Gray));
        assert!(!spans[0].style.add_modifier.contains(Modifier::DIM));
    }

    #[test]
    fn themed_time_author_body() {
        let theme = crate::test_util::config_from_theme(
            "[messages.time]\nfg = 1\n[messages.body]\nfg = 2\n[messages.author]\nfg = 3\n",
        )
        .theme;
        let m = msg("bob", "hi");
        let rows = rows_themed(&m, 60, MessageLayout::Compact, &theme);
        let spans = &rows[0].spans;
        assert_eq!(spans[0].style.fg, Some(Color::Indexed(1)), "time");
        assert!(!spans[0].style.add_modifier.contains(Modifier::DIM));
        assert_eq!(spans[2].style.fg, Some(Color::Indexed(3)), "author");
        assert!(spans[2].style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(spans[4].style.fg, Some(Color::Indexed(2)), "body");
        // An explicit author fg colors every author the same.
        let other = rows_themed(&msg("alice", "hi"), 60, MessageLayout::Compact, &theme);
        assert_eq!(other[0].spans[2].style.fg, Some(Color::Indexed(3)));
        // Without messages.author fg the author keeps the palette color.
        let theme = crate::test_util::config_from_theme("[messages.time]\nfg = 1\n").theme;
        let rows = rows_themed(&m, 60, MessageLayout::Compact, &theme);
        assert_eq!(
            rows[0].spans[2].style.fg,
            Some(author_color("bob", &DEFAULT_AUTHOR_PALETTE))
        );

        // The continuation and TwoLine body rows take the body style too, padding stays raw.
        let theme = crate::test_util::config_from_theme("[messages.body]\nfg = 2\n").theme;
        let long = msg(
            "bob",
            "the quick brown fox jumps over the lazy dog and keeps on running far away",
        );
        let rows = rows_themed(&long, 30, MessageLayout::Compact, &theme);
        assert!(rows.len() > 2);
        assert_eq!(rows[1].spans[0].style, Style::default(), "indent");
        assert_eq!(rows[1].spans[1].style.fg, Some(Color::Indexed(2)));
        let rows = rows_themed(&long, 30, MessageLayout::TwoLine, &theme);
        assert_eq!(rows[1].spans[0].style, Style::default(), "indent");
        assert_eq!(rows[1].spans[1].style.fg, Some(Color::Indexed(2)));
    }

    #[test]
    fn two_line_author_colored() {
        let body = "the quick brown fox jumps over the lazy dog and keeps on running far away";
        let rows = rows_at(&msg("alice", body), 30, MessageLayout::TwoLine, 0);
        assert_eq!(text(&rows[0]), format!("alice{}00:00", " ".repeat(30 - 10)));
        let spans = &rows[0].spans;
        assert_eq!(
            spans[0].style.fg,
            Some(author_color("alice", &DEFAULT_AUTHOR_PALETTE))
        );
        assert!(spans[0].style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(spans[1].style, Style::default());
        assert_eq!(spans[2].style.fg, Some(Color::Gray), "the time");
        for row in &rows[1..] {
            for span in &row.spans {
                assert_eq!(span.style.fg, None);
            }
        }
    }

    #[test]
    fn truncated_author_keeps_full_name_color() {
        let rows = rows_at(&msg(LONG, "x"), 30, MessageLayout::Compact, 29);
        let span = &rows[0].spans[2];
        assert_eq!(span.content, "firstname.l\u{2026}");
        assert_eq!(
            span.style.fg,
            Some(author_color(LONG, &DEFAULT_AUTHOR_PALETTE))
        );
        assert_ne!(
            author_color(LONG, &DEFAULT_AUTHOR_PALETTE),
            author_color("firstname.l\u{2026}", &DEFAULT_AUTHOR_PALETTE)
        );
    }

    #[test]
    fn hostile_author_colored_by_sanitized_name() {
        let hostile = msg("\u{202e}mallory\u{1b}", "x");
        let rows = rows_at(&hostile, 60, MessageLayout::Compact, solo(&hostile));
        let span = &rows[0].spans[2];
        assert_eq!(span.content, "mallory");
        assert_eq!(
            span.style.fg,
            Some(author_color("mallory", &DEFAULT_AUTHOR_PALETTE))
        );
        let plain = msg("mallory", "x");
        let plain_rows = rows_at(&plain, 60, MessageLayout::Compact, solo(&plain));
        assert_eq!(span.style.fg, plain_rows[0].spans[2].style.fg);
        assert_ne!(
            author_color("mallory", &DEFAULT_AUTHOR_PALETTE),
            author_color("\u{202e}mallory\u{1b}", &DEFAULT_AUTHOR_PALETTE)
        );
    }

    #[test]
    fn author_column_is_widest_sanitized() {
        let authors =
            |names: &[&str]| -> Vec<Message> { names.iter().map(|n| msg(n, "x")).collect() };
        assert_eq!(author_column(&authors(&["alice", "bob", "dave"])), 5);
        assert_eq!(
            author_column(&authors(&["alice", "\u{202e}mallory\u{1b}"])),
            7
        );
        assert_eq!(author_column(&authors(&["日本語"])), 6);
        assert_eq!(author_column(&[]), 0);
    }

    #[test]
    fn short_author_padded_to_column() {
        let bob = rows_at(&msg("bob", "hi"), 60, MessageLayout::Compact, 5);
        assert_eq!(texts(&bob), vec!["00:00 bob    hi".to_string()]);
        let alice = rows_at(&msg("alice", "hello"), 60, MessageLayout::Compact, 5);
        assert_eq!(texts(&alice), vec!["00:00 alice  hello".to_string()]);
    }

    #[test]
    fn short_author_hangs_at_shared_column() {
        let body = "the quick brown fox jumps over the lazy dog and keeps on running far away";
        let rows = texts(&rows_at(&msg("bob", body), 30, MessageLayout::Compact, 5));
        assert!(rows.len() > 2, "{rows:?}");
        assert!(rows[0].starts_with("00:00 bob    "), "{:?}", rows[0]);
        for row in &rows {
            assert!(row.width() <= 30, "{row:?}");
        }
        for row in &rows[1..] {
            assert!(row.starts_with(&" ".repeat(13)), "{row:?}");
            assert!(!row[13..].starts_with(' '), "{row:?}");
        }
    }

    #[test]
    fn two_line_ignores_author_col() {
        let m = msg("alice", "the quick brown fox jumps over the lazy dog");
        assert_eq!(
            texts(&rows_at(&m, 30, MessageLayout::TwoLine, 0)),
            texts(&rows_at(&m, 30, MessageLayout::TwoLine, 20))
        );
    }

    #[test]
    fn compact_single_line() {
        let m = msg("alice", "hello");
        let rows = rows_at(&m, 60, MessageLayout::Compact, solo(&m));
        assert_eq!(texts(&rows), vec!["00:00 alice  hello".to_string()]);
    }

    #[test]
    fn compact_hanging_indent() {
        let body = "the quick brown fox jumps over the lazy dog and keeps on running far away";
        let m = msg("alice", body);
        let rows = texts(&rows_at(&m, 30, MessageLayout::Compact, solo(&m)));
        assert!(rows.len() > 2, "{rows:?}");
        let prefix_width = "00:00 alice  ".len();
        for row in &rows {
            assert!(row.width() <= 30, "{row:?}");
        }
        for row in &rows[1..] {
            assert!(row.starts_with(&" ".repeat(prefix_width)), "{row:?}");
            assert!(!row[prefix_width..].starts_with(' '), "{row:?}");
        }
    }

    #[test]
    fn long_token_splits() {
        let m = msg("bob", &"x".repeat(80));
        let rows = texts(&rows_at(&m, 40, MessageLayout::Compact, solo(&m)));
        assert!(rows.len() >= 3, "{rows:?}");
        for row in &rows {
            assert!(row.width() <= 40, "{row:?}");
        }
        let joined: String = rows
            .iter()
            .map(|r| r.trim_start_matches(|c: char| c != 'x'))
            .collect();
        assert!(joined.ends_with(&"x".repeat(5)), "{joined:?}");
    }

    #[test]
    fn cjk_width() {
        let body = "これはラップの確認に使う日本語のテストメッセージです。";
        let m = msg("dave", body);
        let rows = texts(&rows_at(&m, 30, MessageLayout::Compact, solo(&m)));
        assert!(rows.len() > 1, "{rows:?}");
        for row in &rows {
            assert!(row.width() <= 30, "{row:?} is {} wide", row.width());
        }
    }

    #[test]
    fn newline_in_body() {
        assert_eq!(wrap_body("a\nb\n\nc", 20), vec!["a", "b", "", "c"]);
    }

    #[test]
    fn empty_body_one_row() {
        assert_eq!(wrap_body("", 20), vec![String::new()]);
        let m = msg("alice", "");
        let rows = rows_at(&m, 40, MessageLayout::Compact, solo(&m));
        assert_eq!(rows.len(), 1);
        assert_eq!(count_at(&m, 40, MessageLayout::Compact, solo(&m)), 1);
    }

    const LONG: &str = "firstname.lastname.contractor";

    #[test]
    fn column_capped_keeps_min_body() {
        let body = "the quick brown fox jumps over the lazy dog and keeps on running far away";
        let rows = texts(&rows_at(&msg(LONG, body), 30, MessageLayout::Compact, 29));
        assert!(rows.len() > 2, "{rows:?}");
        assert!(
            rows[0].starts_with("00:00 firstname.l\u{2026}  "),
            "{:?}",
            rows[0]
        );
        for row in &rows {
            assert!(row.width() <= 30, "{row:?}");
        }
        for row in &rows[1..] {
            assert!(row.starts_with(&" ".repeat(20)), "{row:?}");
            assert!(row[20..].width() <= MIN_BODY, "{row:?}");
        }
    }

    #[test]
    fn short_author_padded_when_capped() {
        let rows = texts(&rows_at(&msg("bob", "hi"), 30, MessageLayout::Compact, 29));
        assert_eq!(rows, vec![format!("00:00 bob{}hi", " ".repeat(11))]);
    }

    #[test]
    fn wide_author_truncates_on_grapheme_boundary() {
        let rows = texts(&rows_at(
            &msg("日本語のユーザー", "x"),
            26,
            MessageLayout::Compact,
            16,
        ));
        assert_eq!(rows, vec!["00:00 日本語\u{2026}   x".to_string()]);

        let accented = "e\u{301}".repeat(12);
        let rows = texts(&rows_at(
            &msg(&accented, "x"),
            23,
            MessageLayout::Compact,
            12,
        ));
        let head = rows[0]
            .strip_prefix("00:00 ")
            .and_then(|r| r.split_once('\u{2026}'))
            .map(|(h, _)| h.to_string())
            .expect("ellipsis present");
        assert_eq!(head, "e\u{301}".repeat(4));
        assert!(head.ends_with('\u{301}'));
    }

    #[test]
    fn tiny_width_no_panic() {
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            for width in [0u16, 1, 5] {
                for author_col in [0usize, 5, 40] {
                    let m = msg("alice", "hello wide world");
                    let rows = rows_at(&m, width, layout, author_col);
                    assert!(!rows.is_empty(), "{layout:?} width {width}");
                    assert_eq!(
                        count_at(&m, width, layout, author_col),
                        rows.len(),
                        "{layout:?} width {width} col {author_col}"
                    );
                }
            }
        }
        assert!(!wrap_body("hello", 0).is_empty());
        assert!(!wrap_body("hello", 1).is_empty());
    }

    #[test]
    fn two_line_layout() {
        let body = "the quick brown fox jumps over the lazy dog and keeps on running far away";
        let rows = texts(&rows_at(&msg("alice", body), 30, MessageLayout::TwoLine, 0));
        assert_eq!(rows[0], format!("alice{}00:00", " ".repeat(30 - 10)));
        assert!(rows.len() > 2, "{rows:?}");
        for row in &rows[1..] {
            assert!(row.starts_with("  "), "{row:?}");
            assert!(row.width() <= 30, "{row:?}");
        }
    }

    #[test]
    fn sanitize_before_wrap() {
        let body = "red\u{1b}[31m evil\u{202e}text\there";
        let rows = wrap_body(body, 40);
        assert_clean(&rows);
        let joined = rows.join("\n");
        assert!(!joined.contains('\t'));
        assert!(joined.contains("red"), "{joined:?}");
        assert!(joined.contains("eviltext"), "{joined:?}");
        assert!(joined.contains("text    here"), "{joined:?}");
        let m = msg("\u{202e}mallory\u{1b}", body);
        let rendered = texts(&rows_at(&m, 60, MessageLayout::Compact, solo(&m)));
        assert_clean(&rendered);
    }

    #[test]
    fn fake_long_message_wraps() {
        let general: Vec<Message> = fake::seed()
            .into_iter()
            .find_map(|a| match a {
                Action::MessagesLoaded(id, m) if id.0 == "general" => Some(m),
                _ => None,
            })
            .expect("general is seeded");
        let long = &general[30];
        let rows = texts(&rows_at(
            long,
            50,
            MessageLayout::Compact,
            author_column(&general),
        ));
        assert!(rows.len() > 5, "{} rows", rows.len());
        for row in &rows {
            assert!(row.width() <= 50, "{row:?}");
        }
    }

    #[test]
    fn system_row_style() {
        let theme = Theme::default();
        let notice = theme.messages_notice;
        assert_ne!(notice, theme.messages_body, "the notice style must differ");
        let m = Message {
            kind: MessageKind::System,
            ..msg("carol", "* joined the room")
        };
        for (layout, author_span, body_span) in [
            (MessageLayout::Compact, 2, 4),
            (MessageLayout::TwoLine, 0, 1),
        ] {
            let rows = rows_themed(&m, 60, layout, &theme);
            assert_eq!(
                rows.len(),
                if layout == MessageLayout::Compact {
                    1
                } else {
                    2
                }
            );
            let line = &rows[rows.len() - 1];
            let body = line.spans[body_span].clone();
            assert_eq!(body.content, "* joined the room");
            assert_eq!(body.style, notice, "{layout:?} body");
            let head = &rows[0].spans[author_span];
            assert_eq!(head.content, "carol");
            assert_eq!(head.style, notice, "{layout:?} author");
        }
    }

    fn with_state(send: crate::data::SendState, author: &str, body: &str) -> Message {
        Message {
            send,
            ..msg(author, body)
        }
    }

    #[test]
    fn pending_row_compact() {
        let theme = Theme::default();
        let format = TimeFormat::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        let sent = render_rows(&msg("alice", "hello there"), 60, &ctx);
        for state in [
            crate::data::SendState::Sending,
            crate::data::SendState::Queued { reconcile: false },
        ] {
            let rows = render_rows(&with_state(state, "alice", "hello there"), 60, &ctx);
            assert_eq!(rows.len(), 1);
            let first = text(&rows[0]);
            assert_eq!(first, "\u{2026}     alice  hello there", "{state:?}");
            // The body starts at the same column as a Sent message's body.
            let body_x = |line: &Line<'_>| {
                let t = text(line);
                t[..t.find("hello").expect("body")].width()
            };
            assert_eq!(body_x(&rows[0]), body_x(&sent[0]));
            // Marker, author and body all carry messages_pending.
            for span in [0usize, 2, 4] {
                assert_eq!(rows[0].spans[span].style, theme.messages_pending, "{span}");
            }
        }
    }

    #[test]
    fn pending_rows_count_equals_render() {
        let theme = Theme::default();
        let format = TimeFormat::default();
        let long = "word ".repeat(30);
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let ctx = RowCtx {
                layout,
                author_col: 5,
                time_col: 5,
                time_format: &format,
                zone: Zone::Utc,
                theme: &theme,
                search: None,
                aliases: &crate::ui::emoji::NO_ALIASES,
                emoji: crate::app::emoji::EmojiView::none(),
                attach: crate::ui::attachment::AttachView::none(),
                own_user: None,
                unread_before: None,
                unread_threads: None,
                in_thread: false,
                grouping: None,
                link_preview: crate::config::settings::LinkPreviewMode::default(),
                presence: &crate::app::presence::Presence::default(),
                author_presence: false,
                own_id: None,
            };
            for state in [
                crate::data::SendState::Sending,
                crate::data::SendState::Queued { reconcile: true },
            ] {
                let m = with_state(state, "alice", &long);
                assert_eq!(message_rows(&m, 40, &ctx), render_rows(&m, 40, &ctx).len());
                assert!(message_rows(&m, 40, &ctx) > 2, "{layout:?}");
            }
        }
    }

    /// Failed and Unconfirmed rows: the state's marker where the time would be, and author, marker
    /// and body in messages_failed, in both layouts.
    #[test]
    fn failed_and_unconfirmed_rows() {
        let theme = Theme::default();
        assert_ne!(theme.messages_failed, theme.messages_pending);
        let format = TimeFormat::default();
        let long = "word ".repeat(30);
        for (state, marker) in [
            (crate::data::SendState::Failed, "!"),
            (crate::data::SendState::Unconfirmed, "?"),
        ] {
            for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
                let ctx = RowCtx {
                    layout,
                    author_col: 5,
                    time_col: 5,
                    time_format: &format,
                    zone: Zone::Utc,
                    theme: &theme,
                    search: None,
                    aliases: &crate::ui::emoji::NO_ALIASES,
                    emoji: crate::app::emoji::EmojiView::none(),
                    attach: crate::ui::attachment::AttachView::none(),
                    own_user: None,
                    unread_before: None,
                    unread_threads: None,
                    in_thread: false,
                    grouping: None,
                    link_preview: crate::config::settings::LinkPreviewMode::default(),
                    presence: &crate::app::presence::Presence::default(),
                    author_presence: false,
                    own_id: None,
                };
                let m = with_state(state, "alice", "hello there");
                let rows = render_rows(&m, 60, &ctx);
                let (marker_span, author_span, body_span) = match layout {
                    MessageLayout::Compact => (0, 2, 4),
                    MessageLayout::TwoLine => (2, 0, 1),
                };
                let body_line = match layout {
                    MessageLayout::Compact => &rows[0],
                    MessageLayout::TwoLine => &rows[1],
                };
                let head = &rows[0];
                assert_eq!(head.spans[marker_span].content.trim(), marker, "{layout:?}");
                assert_eq!(head.spans[marker_span].style, theme.messages_failed);
                assert_eq!(head.spans[author_span].content, "alice");
                assert_eq!(head.spans[author_span].style, theme.messages_failed);
                let body = &body_line.spans[body_span];
                assert_eq!(body.content, "hello there");
                assert_eq!(body.style, theme.messages_failed, "{layout:?}");
                assert!(!text(&rows[0]).contains("00:00"), "{layout:?}");
                let m = with_state(state, "alice", &long);
                assert_eq!(message_rows(&m, 40, &ctx), render_rows(&m, 40, &ctx).len());
            }
        }
    }

    /// A marker wider than the formatted time widens the room's time column, so every body
    /// still starts at the same x.
    #[test]
    fn wide_marker_keeps_body_column() {
        use crate::data::SendState;
        let sources = crate::config::Sources {
            config: Some("timestamp_format = \"%H\"\n".to_string()),
            theme: Some("[markers]\nfailed = \"FAIL\"\n".to_string()),
            ..Default::default()
        };
        let Ok(config) = crate::config::load_from_sources(&sources) else {
            panic!("test config is invalid");
        };
        let app = crate::app::App::with_config(ratatui::layout::Size::new(80, 24), config);
        let msgs = [
            msg("alice", "sent body"),
            with_state(SendState::Failed, "alice", "failed body"),
        ];
        let ctx = app.row_ctx(&msgs);
        assert_eq!(ctx.time_col, 4);
        let at = |m: &Message, needle: &str| {
            let rows = render_rows(m, 60, &ctx);
            let t = text(&rows[0]);
            t[..t.find(needle).expect("body")].width()
        };
        assert_eq!(at(&msgs[0], "sent"), at(&msgs[1], "failed"));
    }

    fn edited(author: &str, body: &str) -> Message {
        Message {
            edited: true,
            plain_text: true,
            tmid: None,
            tshow: false,
            tcount: 0,
            tlm: None,
            followers: None,
            refs: None,
            quote: None,
            previews: Vec::new(),
            blocks: Vec::new(),
            attachments: Vec::new(),
            reactions: Vec::new(),
            ..msg(author, body)
        }
    }

    fn deleted(author: &str) -> Message {
        Message {
            kind: MessageKind::Deleted,
            body: String::new(),
            ..msg(author, "")
        }
    }

    #[test]
    fn edited_marker_ends_the_last_row_in_both_layouts() {
        let theme = Theme::default();
        let m = edited("alice", "hello there");
        let compact = rows_themed(&m, 60, MessageLayout::Compact, &theme);
        assert_eq!(texts(&compact), ["00:00 alice  hello there (edited)"]);
        let marker = compact[0].spans.last().expect("marker span");
        assert_eq!(marker.content, EDITED_MARKER);
        assert_eq!(marker.style, theme.messages_edited);
        assert_ne!(marker.style, theme.messages_body, "the marker must differ");
        let two = rows_themed(&m, 60, MessageLayout::TwoLine, &theme);
        assert_eq!(
            texts(&two),
            [
                format!("alice{}00:00", " ".repeat(60 - 10)),
                "  hello there (edited)".to_string()
            ]
        );
        // An unedited message is unchanged.
        let plain = rows_themed(
            &msg("alice", "hello there"),
            60,
            MessageLayout::Compact,
            &theme,
        );
        assert_eq!(texts(&plain), ["00:00 alice  hello there"]);
    }

    #[test]
    fn edited_marker_moves_to_its_own_row_when_it_does_not_fit() {
        let theme = Theme::default();
        // Body width at 40 columns in Compact is 40 - (5 + 1 + 5 + 2) = 27; the body fills it.
        let body = "x".repeat(27);
        let m = edited("alice", &body);
        let rows = rows_at(&m, 40, MessageLayout::Compact, 5);
        assert_eq!(rows.len(), 2);
        assert_eq!(text(&rows[1]).trim(), "(edited)");
        assert_eq!(rows[1].spans.last().unwrap().style, theme.messages_edited);
        // The row count the scroll model uses matches what is drawn.
        let format = TimeFormat::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        assert_eq!(message_rows(&m, 40, &ctx), 2);
    }

    #[test]
    fn deleted_line_is_one_dim_row_with_author_and_time() {
        let theme = Theme::default();
        let m = deleted("alice");
        let compact = rows_themed(&m, 60, MessageLayout::Compact, &theme);
        assert_eq!(texts(&compact), ["00:00 alice  message deleted"]);
        let two = rows_themed(&m, 60, MessageLayout::TwoLine, &theme);
        assert_eq!(
            texts(&two),
            [format!(
                "alice  message deleted{}00:00",
                " ".repeat(60 - "alice  message deleted".len() - "00:00".len())
            )]
        );
        for rows in [&compact, &two] {
            assert_eq!(rows.len(), 1);
            for span in rows[0]
                .spans
                .iter()
                .filter(|s| !s.content.trim().is_empty())
            {
                assert_eq!(span.style, theme.messages_deleted, "{:?}", span.content);
            }
        }
        // Whatever the model still holds, the text never shows and nor does an edited marker.
        let sneaky = Message {
            body: "SECRET-TEXT".to_string(),
            edited: true,
            plain_text: true,
            tmid: None,
            tshow: false,
            tcount: 0,
            tlm: None,
            followers: None,
            refs: None,
            quote: None,
            previews: Vec::new(),
            blocks: Vec::new(),
            attachments: Vec::new(),
            reactions: Vec::new(),
            ..deleted("alice")
        };
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let rows = rows_themed(&sneaky, 60, layout, &theme);
            let shown = texts(&rows).join("\n");
            assert!(!shown.contains("SECRET-TEXT"), "{shown}");
            assert!(!shown.contains("edited"), "{shown}");
        }
        // The line never says who deleted it.
        assert!(!texts(&compact).join(" ").contains("deleted by"));
    }

    #[test]
    fn edited_and_deleted_styles_follow_the_theme() {
        let config = crate::test_util::config_from_theme(
            "[messages.edited]\nfg = \"blue\"\n[messages.deleted]\nfg = \"magenta\"\n",
        );
        let theme = config.theme;
        assert_eq!(theme.messages_edited.fg, Some(Color::Blue));
        assert_eq!(theme.messages_edited.add_modifier, Modifier::DIM);
        assert_eq!(theme.messages_deleted.fg, Some(Color::Magenta));
        let rows = rows_themed(&edited("alice", "hi"), 60, MessageLayout::Compact, &theme);
        assert_eq!(rows[0].spans.last().unwrap().style.fg, Some(Color::Blue));
        let rows = rows_themed(&deleted("alice"), 60, MessageLayout::TwoLine, &theme);
        assert!(
            rows[0]
                .spans
                .iter()
                .any(|s| s.style.fg == Some(Color::Magenta))
        );
    }

    #[test]
    fn edited_and_deleted_survive_narrow_widths() {
        for width in [0u16, 1, 4, 9, 12, 19, 25] {
            for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
                for m in [edited("alice", "some words to wrap"), deleted("alice")] {
                    let rows = rows_at(&m, width, layout, 5);
                    assert!(!rows.is_empty(), "{width} {layout:?}");
                }
            }
        }
    }

    fn msg_at(ts: i64) -> Message {
        Message {
            edited: false,
            plain_text: true,
            tmid: None,
            tshow: false,
            tcount: 0,
            tlm: None,
            followers: None,
            refs: None,
            quote: None,
            previews: Vec::new(),
            blocks: Vec::new(),
            attachments: Vec::new(),
            reactions: Vec::new(),
            id: format!("m{ts}"),
            room_id: RoomId("r".to_string()),
            author: "a".to_string(),
            ts,
            body: "x".to_string(),
            kind: MessageKind::Normal,
            send: SendState::Sent,
        }
    }

    fn divider_text(msg: &Message, prev: Option<&Message>, width: u16) -> Option<String> {
        let theme = Theme::default();
        let format = TimeFormat::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: 1,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        divider_row(msg, prev, width, &ctx)
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
    }

    #[test]
    fn divider_on_the_first_message_and_on_each_new_day() {
        let (a, b, c) = (msg_at(100), msg_at(200), msg_at(86_400 + 5));
        let first = divider_text(&a, None, 30).expect("first");
        assert_eq!(first, "── 1970-01-01 ────────────────");
        assert_eq!(divider_text(&b, Some(&a), 30), None, "same day");
        let next = divider_text(&c, Some(&b), 30).expect("new day");
        assert!(next.starts_with("── 1970-01-02 "), "{next}");
        // Newest first lists change day going down, too.
        assert!(divider_text(&b, Some(&c), 30).is_some());
    }

    #[test]
    fn divider_clips_at_narrow_widths_and_skips_bad_times() {
        assert_eq!(divider_text(&msg_at(0), None, 6).as_deref(), Some("── 197"));
        assert_eq!(divider_text(&msg_at(i64::MAX), None, 30), None);
        let ok = msg_at(0);
        assert_eq!(divider_text(&msg_at(i64::MAX), Some(&ok), 30), None);
    }

    // ---- thread rows ----

    fn parent(replies: u32, tlm: Option<i64>) -> Message {
        Message {
            tcount: replies,
            tlm,
            ..msg("alice", "hello")
        }
    }

    fn thread_text(m: &Message, width: u16, layout: MessageLayout) -> Vec<String> {
        texts(&rows_with(m, width, layout, &HashMap::new(), None))
    }

    // 14:02 UTC on 1970-01-02.
    const AT_1402: i64 = 86_400 + 14 * 3600 + 2 * 60;

    #[test]
    fn a_parent_gets_one_marker_row_with_the_count_and_the_last_time() {
        let m = parent(3, Some(AT_1402));
        let compact = thread_text(&m, 60, MessageLayout::Compact);
        assert_eq!(compact.len(), 2);
        // Aligned with the body: the time column, the author column and their gaps.
        assert_eq!(
            compact[1],
            format!("{}-> 3 replies, last 14:02", " ".repeat(5 + 1 + 5 + 2))
        );
        let two = thread_text(&m, 60, MessageLayout::TwoLine);
        assert_eq!(two.len(), 3, "header, body, marker");
        assert_eq!(two[2], "  -> 3 replies, last 14:02");
    }

    #[test]
    fn one_reply_is_singular_and_no_time_is_just_the_count() {
        let one = thread_text(&parent(1, Some(AT_1402)), 60, MessageLayout::TwoLine);
        assert_eq!(one[2], "  -> 1 reply, last 14:02");
        let bare = thread_text(&parent(2, None), 60, MessageLayout::TwoLine);
        assert_eq!(bare[2], "  -> 2 replies");
    }

    #[test]
    fn a_message_without_replies_is_drawn_as_before() {
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let plain = rows_with(&msg("alice", "hello"), 60, layout, &HashMap::new(), None);
            let none = rows_with(&parent(0, None), 60, layout, &HashMap::new(), None);
            assert_eq!(texts(&plain), texts(&none));
            assert_eq!(
                none.len(),
                if layout == MessageLayout::Compact {
                    1
                } else {
                    2
                }
            );
        }
    }

    #[test]
    fn the_marker_comes_after_the_body_and_the_reaction_row() {
        let m = Message {
            reactions: vec![reaction("+1", &["a"])],
            ..parent(2, Some(AT_1402))
        };
        let rows = thread_text(&m, 60, MessageLayout::TwoLine);
        assert_eq!(rows.len(), 4);
        assert!(rows[2].contains('1'), "{rows:?}");
        assert!(rows[3].contains("replies"), "{rows:?}");
    }

    #[test]
    fn the_marker_wraps_in_a_narrow_pane_and_stays_plain_ascii() {
        let m = parent(12, Some(AT_1402));
        for width in [10u16, 14, 20, 30] {
            let rows = thread_text(&m, width, MessageLayout::TwoLine);
            let marker = &rows[2..];
            assert!(!marker.is_empty());
            for row in &rows {
                assert!(
                    row.width() <= usize::from(width).max(MIN_BODY + 2),
                    "{width}: {rows:?}"
                );
            }
            assert!(
                marker
                    .join(" ")
                    .chars()
                    .all(|c| c.is_ascii() && !c.is_control()),
                "{marker:?}"
            );
        }
        let narrow = thread_text(&m, 14, MessageLayout::TwoLine);
        assert!(narrow.len() > 3, "wrapped onto more rows: {narrow:?}");
    }

    #[test]
    fn a_channel_visible_reply_starts_its_body_with_the_thread_tag_in_italics() {
        use ratatui::style::Modifier;
        let theme = Theme::default();
        let reply = |tshow| Message {
            tmid: Some("p".to_string()),
            tshow,
            ..msg("alice", "hello")
        };
        let italic = |line: &Line<'_>, from: usize| {
            line.spans[from..]
                .iter()
                .all(|s| s.style.add_modifier.contains(Modifier::ITALIC))
        };
        // Two-line: no extra row; the tag follows the indent and the text italic after it.
        let plain = rows_with(
            &msg("alice", "hello"),
            60,
            MessageLayout::TwoLine,
            &HashMap::new(),
            None,
        );
        let rows = rows_with(
            &reply(true),
            60,
            MessageLayout::TwoLine,
            &HashMap::new(),
            None,
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(text(&rows[1]), "  [thread] hello");
        assert_eq!(text(&rows[0]), text(&plain[0]), "the header is as before");
        assert_eq!(
            rows[1].spans[1].style,
            theme
                .messages_thread_reply_hint
                .add_modifier(Modifier::ITALIC)
                .patch(ratatui::style::Style::default())
        );
        assert!(italic(&rows[1], 1), "tag and body are italic");
        assert!(
            !rows[0]
                .spans
                .iter()
                .any(|s| s.style.add_modifier.contains(Modifier::ITALIC)),
            "author and time are not"
        );
        // Compact: the tag starts the body and the text moves right by its width.
        let marked = rows_with(
            &reply(true),
            60,
            MessageLayout::Compact,
            &HashMap::new(),
            None,
        );
        assert_eq!(marked.len(), 1);
        assert_eq!(text(&marked[0]), "00:00 alice  [thread] hello");
        assert!(italic(&marked[0], 4), "tag and body are italic");
        assert!(
            !marked[0].spans[..3]
                .iter()
                .any(|s| s.style.add_modifier.contains(Modifier::ITALIC))
        );
        // A reply that is not shown in the channel is not drawn here at all, and a plain message
        // has no tag and no italics.
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            for m in [reply(false), msg("alice", "hello")] {
                let rows = rows_with(&m, 60, layout, &HashMap::new(), None);
                assert!(!texts(&rows).join("\n").contains("[thread]"));
                assert!(rows.iter().all(|r| {
                    !r.spans
                        .iter()
                        .any(|s| s.style.add_modifier.contains(Modifier::ITALIC))
                }));
            }
        }
    }

    #[test]
    fn a_tagged_replys_wrapped_rows_stay_under_its_text() {
        let long = Message {
            tmid: Some("p".to_string()),
            tshow: true,
            ..msg("alice", "one two three four five six seven eight nine ten")
        };
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let rows = texts(&rows_with(&long, 36, layout, &HashMap::new(), None));
            let body: Vec<&String> = rows.iter().filter(|r| !r.starts_with("alice")).collect();
            assert!(body.len() >= 2, "{rows:?}");
            assert!(body[0].contains("[thread] one"));
            let first = body[0].split("one").next().unwrap_or("").chars().count();
            for row in &body[1..] {
                assert!(row.width() <= 36, "{row:?}");
                assert_eq!(
                    row.chars().take_while(|c| *c == ' ').count(),
                    first,
                    "continuation rows line up with the text: {rows:?}"
                );
            }
        }
    }

    // --- message-quote: the quote rows above the body ---

    fn quoting(text: &str) -> Message {
        Message {
            quote: Some(Box::new(crate::data::Quote {
                link: "https://chat.example/channel/general?msg=abc".to_string(),
                author: "alice".to_string(),
                text: text.to_string(),
            })),
            ..msg("bob", "agreed")
        }
    }

    static NO_PRESENCE: std::sync::LazyLock<crate::app::presence::Presence> =
        std::sync::LazyLock::new(Default::default);

    fn row_ctx_for_tests<'a>(
        format: &'a TimeFormat,
        theme: &'a Theme,
        aliases: &'a HashMap<String, String>,
    ) -> RowCtx<'a> {
        RowCtx {
            layout: MessageLayout::TwoLine,
            author_col: 5,
            time_col: 5,
            time_format: format,
            zone: Zone::Utc,
            theme,
            search: None,
            aliases,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &NO_PRESENCE,
            author_presence: false,
            own_id: None,
        }
    }

    fn quote_text(m: &Message, width: u16, layout: MessageLayout) -> Vec<String> {
        texts(&rows_with(m, width, layout, &HashMap::new(), None))
    }

    #[test]
    fn the_quote_rows_come_above_the_body_in_both_layouts() {
        let m = quoting("deploy at 5");
        let two = quote_text(&m, 60, MessageLayout::TwoLine);
        assert_eq!(two.len(), 3, "header, quote, body");
        assert_eq!(two[1], "  \u{2502} @alice: deploy at 5");
        assert_eq!(two[2], "  agreed");
        let compact = quote_text(&m, 60, MessageLayout::Compact);
        assert_eq!(
            compact.len(),
            2,
            "quote row carries the header, then the body"
        );
        let indent = " ".repeat(5 + 1 + 5 + 2);
        assert!(
            compact[0].ends_with("\u{2502} @alice: deploy at 5"),
            "{compact:?}"
        );
        assert_eq!(compact[1], format!("{indent}agreed"));
    }

    #[test]
    fn a_long_quote_is_cut_after_three_rows_with_dots() {
        let long = "word ".repeat(40);
        let two = quote_text(&quoting(&long), 30, MessageLayout::TwoLine);
        let quote_rows: Vec<&String> = two.iter().filter(|r| r.contains('\u{2502}')).collect();
        assert_eq!(quote_rows.len(), 3, "{two:?}");
        assert!(quote_rows[2].ends_with("..."), "{quote_rows:?}");
        assert!(!quote_rows[0].ends_with("..."));
        for row in &two {
            assert!(row.width() <= 30, "{row:?}");
        }
    }

    #[test]
    fn a_message_without_a_quote_is_drawn_as_before() {
        let plain = msg("bob", "agreed");
        let two = quote_text(&plain, 60, MessageLayout::TwoLine);
        assert_eq!(two.len(), 2);
        assert!(!two.iter().any(|r| r.contains('\u{2502}')));
    }

    #[test]
    fn the_quote_is_plain_text_and_takes_its_theme_style() {
        let theme = Theme::default();
        let m = quoting("evil \u{1b}[31mred\nsecond line");
        let rows = rows_with(&m, 60, MessageLayout::TwoLine, &HashMap::new(), None);
        let quote = &rows[1];
        assert_eq!(quote.spans[1].style, theme.messages_quote);
        let shown = text(quote);
        assert!(
            !shown.contains('\u{1b}') && !shown.contains('\n'),
            "{shown:?}"
        );
        assert!(shown.contains("second line"));
    }

    #[test]
    fn a_quoting_message_does_not_join_a_group_and_other_heights_are_unchanged() {
        let ctx_msgs = [msg("bob", "one"), quoting("x")];
        let format = TimeFormat::default();
        let theme = Theme::default();
        let aliases = HashMap::new();
        let ctx = RowCtx {
            grouping: Some(300),
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            ..row_ctx_for_tests(&format, &theme, &aliases)
        };
        assert!(!continues(
            &ctx_msgs[1],
            Some(&ctx_msgs[0]),
            Some(&ctx_msgs[0]),
            &ctx
        ));
        let plain_height = message_rows(&msg("bob", "one"), 60, &ctx);
        assert_eq!(plain_height, message_rows(&ctx_msgs[0], 60, &ctx));
    }

    #[test]
    fn a_quote_in_a_thread_pane_is_drawn_the_same_way() {
        let m = quoting("deploy at 5");
        let format = TimeFormat::default();
        let theme = Theme::default();
        let aliases = HashMap::new();
        let ctx = RowCtx {
            in_thread: true,
            ..row_ctx_for_tests(&format, &theme, &aliases)
        };
        let rows = texts(&render_rows(&m, 60, &ctx));
        assert_eq!(rows.len(), 3);
        assert!(rows[1].contains("@alice: deploy at 5"));
    }

    #[test]
    fn the_marker_takes_its_theme_style() {
        let theme = Theme::default();
        let rows = rows_with(
            &parent(3, Some(AT_1402)),
            60,
            MessageLayout::TwoLine,
            &HashMap::new(),
            None,
        );
        assert_eq!(rows[2].spans[1].style, theme.messages_thread);
    }

    #[test]
    fn a_deleted_parent_shows_no_marker() {
        let m = Message {
            kind: MessageKind::Deleted,
            ..parent(3, Some(AT_1402))
        };
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let rows = thread_text(&m, 60, layout);
            assert!(!rows.join("\n").contains("replies"), "{rows:?}");
        }
    }

    #[test]
    fn block_rows_counts_the_marker_row() {
        let theme = Theme::default();
        let format = TimeFormat::default();
        let ctx = RowCtx {
            layout: MessageLayout::TwoLine,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        let with = parent(3, Some(AT_1402));
        let without = msg("alice", "hello");
        assert_eq!(
            block_rows(&with, None, false, 60, &ctx),
            block_rows(&without, None, false, 60, &ctx) + 1
        );
    }

    // ---- reaction rows ----

    use crate::data::Reaction;
    use std::collections::HashMap;

    fn reaction(name: &str, users: &[&str]) -> Reaction {
        Reaction {
            name: name.to_string(),
            users: users.iter().map(|u| u.to_string()).collect(),
        }
    }

    fn reacted(body: &str, reactions: Vec<Reaction>) -> Message {
        Message {
            reactions,
            ..msg("alice", body)
        }
    }

    /// `render_rows` with aliases and an own username, in the Phase 1 context.
    fn rows_with(
        m: &Message,
        width: u16,
        layout: MessageLayout,
        aliases: &HashMap<String, String>,
        own: Option<&str>,
    ) -> Vec<Line<'static>> {
        let format = TimeFormat::default();
        let theme = Theme::default();
        let ctx = RowCtx {
            layout,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: own,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        render_rows(m, width, &ctx)
    }

    /// `rows_with` with the server's custom emojis loaded.
    fn rows_custom(
        m: &Message,
        width: u16,
        layout: MessageLayout,
        custom: &crate::app::emoji::CustomEmojis,
    ) -> Vec<Line<'static>> {
        let format = TimeFormat::default();
        let theme = Theme::default();
        let ctx = RowCtx {
            layout,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView {
                custom,
                ..crate::app::emoji::EmojiView::none()
            },
            attach: crate::ui::attachment::AttachView::none(),
            own_user: Some("me"),
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        render_rows(m, width, &ctx)
    }

    fn customs(list: &[(&str, &[&str])]) -> crate::app::emoji::CustomEmojis {
        crate::app::emoji::CustomEmojis::Loaded(
            list.iter()
                .map(|(n, a)| crate::data::CustomEmoji {
                    name: n.to_string(),
                    aliases: a.iter().map(|x| x.to_string()).collect(),
                    ..Default::default()
                })
                .collect(),
        )
    }

    /// The span styles that cover `needle` in a row, to check what is drawn in the custom style.
    fn style_of(row: &Line<'_>, needle: &str) -> Option<ratatui::style::Style> {
        row.spans
            .iter()
            .find(|sp| sp.content.contains(needle))
            .map(|sp| sp.style)
    }

    fn with_refs(body: &str, mentions: &[&str], channels: &[&str]) -> Message {
        let mut m = msg("alice", body);
        m.refs = Some(crate::data::Refs {
            mentions: mentions.iter().map(|s| s.to_string()).collect(),
            channels: channels.iter().map(|s| s.to_string()).collect(),
        });
        m
    }

    #[test]
    fn a_listed_mention_is_drawn_in_the_mention_style_and_the_words_are_unchanged() {
        let theme = Theme::default();
        let m = with_refs("thanks @bob, see #dev-chat", &["bob"], &["dev-chat"]);
        let rows = rows_with(
            &m,
            60,
            MessageLayout::Compact,
            &crate::ui::emoji::NO_ALIASES,
            Some("me"),
        );
        assert_eq!(rows.len(), 1);
        assert!(text(&rows[0]).ends_with("thanks @bob, see #dev-chat"));
        let body = theme.messages_body;
        assert_eq!(
            style_of(&rows[0], "@bob"),
            Some(body.patch(theme.messages_mention))
        );
        assert_eq!(
            style_of(&rows[0], "#dev-chat"),
            Some(body.patch(theme.messages_channel))
        );
        assert_eq!(style_of(&rows[0], "thanks "), Some(body));
        assert_clean(&texts(&rows));
    }

    #[test]
    fn the_own_name_and_the_group_words_have_their_own_styles() {
        let theme = Theme::default();
        let m = with_refs("ping @Me and @bob, @here @all", &["me", "bob"], &[]);
        let rows = rows_with(
            &m,
            60,
            MessageLayout::Compact,
            &crate::ui::emoji::NO_ALIASES,
            Some("me"),
        );
        let body = theme.messages_body;
        assert_eq!(
            style_of(&rows[0], "@Me"),
            Some(body.patch(theme.messages_mention_self))
        );
        assert_eq!(
            style_of(&rows[0], "@bob"),
            Some(body.patch(theme.messages_mention))
        );
        assert_eq!(
            style_of(&rows[0], "@here"),
            Some(body.patch(theme.messages_mention_group))
        );
        assert_eq!(
            style_of(&rows[0], "@all"),
            Some(body.patch(theme.messages_mention_group))
        );
    }

    #[test]
    fn an_email_address_and_a_code_span_stay_plain() {
        let theme = Theme::default();
        let m = with_refs("mail bob@example.com or `ping @bob`", &[], &[]);
        let rows = rows_with(
            &m,
            60,
            MessageLayout::Compact,
            &crate::ui::emoji::NO_ALIASES,
            None,
        );
        for row in &rows {
            for sp in &row.spans {
                if sp.content.contains("example") {
                    assert_eq!(sp.style, theme.messages_body, "{:?}", sp.content);
                }
                // The code span is drawn as code, with no mention style over it.
                if sp.content.contains("ping") {
                    assert_eq!(
                        sp.style,
                        theme.messages_body.patch(theme.messages_code),
                        "{:?}",
                        sp.content
                    );
                }
            }
        }
        // Even by shape (no lists), the glued address is plain.
        let mut m = m;
        m.refs = None;
        let rows = rows_with(
            &m,
            60,
            MessageLayout::Compact,
            &crate::ui::emoji::NO_ALIASES,
            None,
        );
        for sp in &rows[0].spans {
            assert_eq!(sp.style.bg, None, "{:?}", sp.content);
            assert_ne!(sp.style, theme.messages_mention, "{:?}", sp.content);
        }
    }

    #[test]
    fn a_message_without_lists_is_matched_by_shape() {
        let theme = Theme::default();
        let mut m = msg("alice", "cc @carol");
        m.refs = None;
        let rows = rows_with(
            &m,
            60,
            MessageLayout::Compact,
            &crate::ui::emoji::NO_ALIASES,
            None,
        );
        assert_eq!(
            style_of(&rows[0], "@carol"),
            Some(theme.messages_body.patch(theme.messages_mention))
        );
    }

    #[test]
    fn a_mention_split_by_wrapping_is_styled_on_both_rows_and_adds_no_rows() {
        let theme = Theme::default();
        let name = "averyveryverylongusernamethatcannotfit";
        let body = format!("hi @{name}");
        let m = with_refs(&body, &[name], &[]);
        let plain = msg("alice", &body);
        // A pane so narrow that the token must be cut.
        let width = 22;
        let rows = rows_with(
            &m,
            width,
            MessageLayout::TwoLine,
            &crate::ui::emoji::NO_ALIASES,
            None,
        );
        let base = rows_with(
            &plain_without_lists(plain),
            width,
            MessageLayout::TwoLine,
            &crate::ui::emoji::NO_ALIASES,
            None,
        );
        let styled: Vec<&Line> = rows
            .iter()
            .filter(|r| {
                r.spans
                    .iter()
                    .any(|sp| sp.style == theme.messages_body.patch(theme.messages_mention))
            })
            .collect();
        assert!(styled.len() >= 2, "{:?}", texts(&rows));
        // Both are the same text, row for row, as when nothing is highlighted.
        assert_eq!(rows.len(), base.len());
        assert_eq!(texts(&rows), texts(&base));
        assert_clean(&texts(&rows));
    }

    /// `m` with empty lists: the same text, nothing highlighted.
    fn plain_without_lists(mut m: Message) -> Message {
        m.refs = Some(crate::data::Refs::default());
        m
    }

    #[test]
    fn a_system_message_and_a_deleted_line_are_not_highlighted() {
        let theme = Theme::default();
        let mut m = with_refs("@bob joined", &["bob"], &[]);
        m.kind = MessageKind::System;
        let rows = rows_with(
            &m,
            60,
            MessageLayout::Compact,
            &crate::ui::emoji::NO_ALIASES,
            None,
        );
        for sp in &rows[0].spans {
            assert_ne!(
                sp.style,
                theme.messages_notice.patch(theme.messages_mention)
            );
        }
        assert!(text(&rows[0]).contains("@bob joined"));
        let mut d = with_refs("@bob", &["bob"], &[]);
        d.kind = MessageKind::Deleted;
        let rows = rows_with(
            &d,
            60,
            MessageLayout::Compact,
            &crate::ui::emoji::NO_ALIASES,
            None,
        );
        assert!(!text(&rows[0]).contains('@'));
    }

    #[test]
    fn server_text_cannot_forge_a_mention_marker() {
        let theme = Theme::default();
        let forged = "hi \u{2067}x\u{202c}".to_string();
        let m = with_refs(&forged, &[], &[]);
        let rows = rows_with(
            &m,
            60,
            MessageLayout::Compact,
            &crate::ui::emoji::NO_ALIASES,
            None,
        );
        assert!(text(&rows[0]).ends_with("hi x"));
        for sp in &rows[0].spans {
            assert_ne!(
                sp.style,
                theme.messages_body.patch(theme.messages_mention_self)
            );
        }
    }

    #[test]
    fn a_search_match_wins_over_a_mention_where_they_meet() {
        let theme = Theme::default();
        let m = with_refs("hello @bobby there", &["bobby"], &[]);
        let format = TimeFormat::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: Some("bob"),
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        let rows = render_rows(&m, 60, &ctx);
        assert_eq!(style_of(&rows[0], "bob"), Some(theme.search_match));
        assert_eq!(
            style_of(&rows[0], "by"),
            Some(theme.messages_body.patch(theme.messages_mention))
        );
        assert_eq!(text(&rows[0]).trim_end().rsplit(' ').nth(1), Some("@bobby"));
    }

    /// The compact rows of `m` at `width`, with `query` as the active search.
    fn rows_searching(m: &Message, width: u16, query: Option<&str>) -> Vec<Line<'static>> {
        let format = TimeFormat::default();
        let theme = Theme::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: query,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        render_rows(m, width, &ctx)
    }

    #[test]
    fn bold_italic_strike_code_and_links_are_drawn_without_their_delimiters() {
        let theme = Theme::default();
        let body = theme.messages_body;
        let m = msg(
            "alice",
            "this is *important*, _maybe_, ~old~, `cargo test` and [docs](https://example.com/d)",
        );
        let rows = rows_searching(&m, 100, None);
        assert_eq!(rows.len(), 1);
        assert!(
            text(&rows[0]).ends_with("this is important, maybe, old, cargo test and docs"),
            "{}",
            text(&rows[0])
        );
        assert_eq!(
            style_of(&rows[0], "important"),
            Some(body.patch(theme.messages_bold))
        );
        assert_eq!(
            style_of(&rows[0], "maybe"),
            Some(body.patch(theme.messages_italic))
        );
        assert_eq!(
            style_of(&rows[0], "old"),
            Some(body.patch(theme.messages_strike))
        );
        assert_eq!(
            style_of(&rows[0], "cargo test"),
            Some(body.patch(theme.messages_code))
        );
        assert_eq!(
            style_of(&rows[0], "docs"),
            Some(body.patch(theme.messages_link))
        );
        assert_eq!(style_of(&rows[0], "this is "), Some(body));
    }

    #[test]
    fn a_styled_span_cut_by_wrapping_is_styled_on_every_row() {
        let theme = Theme::default();
        let m = msg("alice", "*aaa bbb ccc ddd eee fff*");
        let rows = rows_searching(&m, 22, None);
        assert!(rows.len() >= 2, "{:?}", texts(&rows));
        for row in &rows {
            for sp in &row.spans {
                // The body words only: the author is cut to its column and is not one of them.
                if ["aaa", "bbb", "ccc", "ddd", "eee", "fff"]
                    .iter()
                    .any(|w| sp.content.contains(w))
                {
                    assert_eq!(
                        sp.style,
                        theme.messages_body.patch(theme.messages_bold),
                        "{:?}",
                        sp.content
                    );
                }
            }
        }
        assert!(!texts(&rows).join("").contains('*'));
    }

    #[test]
    fn a_mention_inside_bold_has_both_styles() {
        let theme = Theme::default();
        let body = theme.messages_body;
        let m = with_refs("*ping @bob*", &["bob"], &[]);
        let rows = rows_searching(&m, 60, None);
        assert!(text(&rows[0]).ends_with("ping @bob"));
        assert_eq!(
            style_of(&rows[0], "ping"),
            Some(body.patch(theme.messages_bold))
        );
        assert_eq!(
            style_of(&rows[0], "@bob"),
            Some(
                body.patch(theme.messages_bold)
                    .patch(theme.messages_mention)
            )
        );
    }

    #[test]
    fn a_search_match_inside_a_bold_word_leaves_the_rest_of_the_word_bold() {
        let theme = Theme::default();
        let m = msg("alice", "an *important* word");
        let rows = rows_searching(&m, 60, Some("port"));
        assert_eq!(style_of(&rows[0], "port"), Some(theme.search_match));
        assert_eq!(
            style_of(&rows[0], "im"),
            Some(theme.messages_body.patch(theme.messages_bold))
        );
        assert_eq!(
            style_of(&rows[0], "ant"),
            Some(theme.messages_body.patch(theme.messages_bold))
        );
    }

    #[test]
    fn a_system_message_and_a_deleted_line_are_not_given_markdown() {
        let mut m = msg("alice", "*x* joined `now`");
        m.kind = MessageKind::System;
        let rows = rows_searching(&m, 60, None);
        assert!(text(&rows[0]).contains("*x* joined `now`"));
        let mut d = msg("alice", "*gone*");
        d.kind = MessageKind::Deleted;
        let rows = rows_searching(&d, 60, None);
        assert!(!text(&rows[0]).contains("gone"));
    }

    #[test]
    fn text_that_is_not_markdown_is_drawn_unchanged_with_one_body_span() {
        let theme = Theme::default();
        let m = msg("alice", "use snake_case_name and 2 * 3 = 6 at file.txt");
        let rows = rows_searching(&m, 100, None);
        assert!(text(&rows[0]).ends_with("use snake_case_name and 2 * 3 = 6 at file.txt"));
        assert!(
            rows[0]
                .spans
                .iter()
                .all(|s| s.style == theme.messages_body || !s.content.contains("snake"))
        );
    }

    #[test]
    fn server_text_cannot_forge_a_style_marker() {
        let theme = Theme::default();
        let forged = "hi \u{e0021}x\u{e0031} there".to_string();
        let m = msg("alice", &forged);
        let rows = rows_searching(&m, 60, None);
        assert!(text(&rows[0]).ends_with("hi x there"));
        for sp in &rows[0].spans {
            assert_ne!(sp.style, theme.messages_body.patch(theme.messages_bold));
        }
    }

    #[test]
    fn hidden_delimiters_are_not_measured_so_the_row_count_is_what_is_drawn() {
        // 60 raw characters, 14 drawn: it takes one row, not three.
        let m = msg(
            "alice",
            "**aaaa** `bbbb` [cccc](https://example.com/some/long/path/here)",
        );
        let rows = rows_searching(&m, 40, None);
        assert_eq!(rows.len(), 1, "{:?}", texts(&rows));
        assert!(text(&rows[0]).ends_with("aaaa bbbb cccc"));
        let format = TimeFormat::default();
        let theme = Theme::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        assert_eq!(message_rows(&m, 40, &ctx), rows.len());
        assert_eq!(block_rows(&m, None, false, 40, &ctx), rows.len() + 1);
    }

    /// The compact rows of `m` at `width` under `theme`, with `query` as the active search, an
    /// own username and an alias map: every input the text rows are kept for.
    fn rows_under(
        m: &Message,
        width: u16,
        theme: &Theme,
        query: Option<&str>,
        own: Option<&str>,
        aliases: &HashMap<String, String>,
    ) -> Vec<Line<'static>> {
        let format = TimeFormat::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme,
            search: query,
            aliases,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: own,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        render_rows(m, width, &ctx)
    }

    #[test]
    fn kept_text_rows_are_the_rows_made_fresh() {
        let theme = Theme::default();
        let none = HashMap::new();
        let m = with_refs(
            "*hi* @bob and `x` see #dev https://example.com",
            &["bob"],
            &["dev"],
        );
        let first = rows_under(&m, 30, &theme, None, Some("me"), &none);
        // The second call is served from the cache and must be the same rows, spans and styles.
        assert_eq!(rows_under(&m, 30, &theme, None, Some("me"), &none), first);
        // And the same as a message that was never seen: another id, the same text.
        let mut other = m.clone();
        other.id = "other".to_string();
        assert_eq!(
            rows_under(&other, 30, &theme, None, Some("me"), &none),
            first
        );
    }

    #[test]
    fn a_kept_row_is_not_reused_when_the_theme_changes() {
        let none = HashMap::new();
        let m = msg("alice", "say *loud* now");
        let plain = Theme::default();
        let red = Theme {
            messages_bold: Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
            ..Theme::default()
        };
        let a = rows_under(&m, 60, &plain, None, None, &none);
        assert_eq!(style_of(&a[0], "loud").and_then(|s| s.fg), None);
        let b = rows_under(&m, 60, &red, None, None, &none);
        assert_eq!(style_of(&b[0], "loud").and_then(|s| s.fg), Some(Color::Red));
        let c = rows_under(&m, 60, &plain, None, None, &none);
        assert_eq!(c, a);
    }

    #[test]
    fn a_kept_row_is_not_reused_when_the_search_changes() {
        let theme = Theme::default();
        let none = HashMap::new();
        let m = msg("alice", "find the needle here");
        let off = rows_under(&m, 60, &theme, None, None, &none);
        let on = rows_under(&m, 60, &theme, Some("needle"), None, &none);
        assert_ne!(on, off);
        assert_eq!(style_of(&on[0], "needle"), Some(theme.search_match));
        assert_eq!(rows_under(&m, 60, &theme, None, None, &none), off);
        let other = rows_under(&m, 60, &theme, Some("here"), None, &none);
        assert_eq!(style_of(&other[0], "here"), Some(theme.search_match));
        assert_ne!(style_of(&other[0], "needle"), Some(theme.search_match));
    }

    #[test]
    fn a_kept_row_is_not_reused_when_the_width_the_edit_mark_or_the_mentions_change() {
        let theme = Theme::default();
        let none = HashMap::new();
        let m = with_refs(
            "one two three four five six seven eight @bob",
            &["bob"],
            &[],
        );
        let wide = rows_under(&m, 80, &theme, None, None, &none);
        let narrow = rows_under(&m, 24, &theme, None, None, &none);
        assert!(narrow.len() > wide.len());
        assert_eq!(rows_under(&m, 80, &theme, None, None, &none), wide);
        // The edit mark.
        let mut edited = m.clone();
        edited.edited = true;
        let marked = rows_under(&edited, 80, &theme, None, None, &none);
        assert!(text(&marked[0]).contains("(edited)") || marked.len() > wide.len());
        assert_ne!(marked, wide);
        // The server's list of mentions: `bob` listed or not.
        let mut unlisted = m.clone();
        unlisted.refs = Some(crate::data::Refs::default());
        let plain = rows_under(&unlisted, 80, &theme, None, None, &none);
        assert_eq!(
            style_of(&plain[0], "@bob"),
            Some(theme.messages_body),
            "not listed: plain"
        );
        assert_eq!(
            style_of(&wide[0], "@bob"),
            Some(theme.messages_body.patch(theme.messages_mention))
        );
        // The own name.
        let me = with_refs("hi @me", &["me"], &[]);
        let other = rows_under(&me, 80, &theme, None, Some("someone"), &none);
        let own = rows_under(&me, 80, &theme, None, Some("me"), &none);
        assert_ne!(own, other);
    }

    #[test]
    fn a_kept_row_follows_an_alias_that_changes() {
        let theme = Theme::default();
        let m = msg("alice", "go :partyparrot: go");
        let none = HashMap::new();
        let before = rows_under(&m, 60, &theme, None, None, &none);
        assert!(text(&before[0]).ends_with("go :partyparrot: go"));
        let aliases = alias_map(&[("partyparrot", "🦜")]);
        let after = rows_under(&m, 60, &theme, None, None, &aliases);
        assert!(text(&after[0]).ends_with("go 🦜 go"), "{}", text(&after[0]));
        assert_eq!(rows_under(&m, 60, &theme, None, None, &none), before);
    }

    #[test]
    fn a_kind_and_a_send_state_do_not_share_kept_rows() {
        let theme = Theme::default();
        let none = HashMap::new();
        let ordinary = msg("alice", "*same* text");
        let mut system = ordinary.clone();
        system.kind = MessageKind::System;
        let a = rows_under(&ordinary, 60, &theme, None, None, &none);
        let b = rows_under(&system, 60, &theme, None, None, &none);
        assert!(text(&a[0]).ends_with("same text"));
        assert!(text(&b[0]).ends_with("*same* text"), "{}", text(&b[0]));
        let mut failed = ordinary.clone();
        failed.send = SendState::Failed;
        let c = rows_under(&failed, 60, &theme, None, None, &none);
        assert_ne!(style_of(&c[0], "text"), style_of(&a[0], "text"));
    }

    // Blocks.

    /// The body lines of `m` at `width` columns in the two-line layout: its rows after the header,
    /// without the two-column indent, as text.
    fn body_lines(m: &Message, width: u16) -> Vec<String> {
        let rows = rows_with(
            m,
            width,
            MessageLayout::TwoLine,
            &HashMap::new(),
            Some("me"),
        );
        rows[1..].iter().map(|l| text(l)[2..].to_string()).collect()
    }

    fn body_rows_of(m: &Message, width: u16) -> Vec<Line<'static>> {
        let rows = rows_with(
            m,
            width,
            MessageLayout::TwoLine,
            &HashMap::new(),
            Some("me"),
        );
        rows[1..].to_vec()
    }

    /// The old text pipeline, over the whole text at once, as it was before blocks: what a message
    /// of only paragraphs must still give.
    fn whole_text_rows(
        msg: &Message,
        drawn: &str,
        width: usize,
        body_style: Style,
        query: Option<&str>,
        ctx: &RowCtx,
    ) -> Vec<Vec<Span<'static>>> {
        let parsed = crate::ui::markdown::scan(drawn);
        let tokens = crate::ui::mention::tokens(drawn, msg.refs.as_ref(), ctx.own_user);
        let marked = crate::ui::markdown::mark(drawn, &parsed, &tokens);
        let (mut inside, mut open) = (false, crate::ui::markdown::Open::default());
        wrap_clean(&marked, width)
            .into_iter()
            .map(|row| {
                let (row, marks) = crate::ui::markdown::strip(&row, &mut open);
                let spans = highlight_row(row, body_style, query, ctx.theme, &marks);
                crate::ui::emoji::expand(spans, ctx.theme.messages_custom_emoji, &mut inside)
            })
            .collect()
    }

    #[test]
    fn a_message_of_paragraphs_lays_out_as_the_whole_text_wrap_did() {
        let theme = Theme::default();
        let format = TimeFormat::default();
        let none = HashMap::new();
        let texts = [
            "hello world",
            "one\n\ntwo",
            "trailing newline\n",
            "\nleading blank line",
            "  leading spaces keep\nnext line",
            "a very long line of words that has to wrap at the narrow widths of the test, twice",
            "*bold* and _it_ and `code` @bob #dev https://example.com/x [d](https://e.com)",
            "multi\nline *styled\nacross* lines",
            "mail a@b.com and bob@example.com, then @me",
            "a - b > c # d --- e 1.5 f",
            "x\n\n\ny",
        ];
        for text in texts {
            let mut m = with_refs(text, &["bob", "me"], &["dev"]);
            m.edited = false;
            for width in [10usize, 24, 80] {
                for query in [None, Some("line")] {
                    let ctx = RowCtx {
                        layout: MessageLayout::TwoLine,
                        author_col: 5,
                        time_col: 5,
                        time_format: &format,
                        zone: Zone::Utc,
                        theme: &theme,
                        search: query,
                        aliases: &none,
                        emoji: crate::app::emoji::EmojiView::none(),
                        attach: crate::ui::attachment::AttachView::none(),
                        own_user: Some("me"),
                        unread_before: None,
                        unread_threads: None,
                        in_thread: false,
                        grouping: None,
                        link_preview: crate::config::settings::LinkPreviewMode::default(),
                        presence: &crate::app::presence::Presence::default(),
                        author_presence: false,
                        own_id: None,
                    };
                    let style = theme.messages_body;
                    assert_eq!(
                        compute_text_rows(&m, text, width, style, query, &ctx),
                        whole_text_rows(&m, text, width, style, query, &ctx),
                        "{text:?} at {width}, search {query:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn quotes_have_a_gutter_on_every_row_and_a_bare_marker_draws_nothing() {
        let theme = Theme::default();
        let m = msg("alice", "> first\n>second\n>\n> > deep");
        assert_eq!(
            body_lines(&m, 40),
            vec!["\u{2502} first", "\u{2502} second", "\u{2502} > deep"]
        );
        let rows = body_rows_of(&m, 40);
        assert_eq!(
            style_of(&rows[0], "\u{2502}"),
            Some(theme.messages_body.patch(theme.messages_quote))
        );
        // A long line wraps and every row keeps the gutter, under the first letter.
        let long = msg(
            "alice",
            "> one two three four five six seven eight nine ten",
        );
        let lines = body_lines(&long, 20);
        assert!(lines.len() >= 3, "{lines:?}");
        assert!(
            lines.iter().all(|l| l.starts_with("\u{2502} ")),
            "{lines:?}"
        );
    }

    #[test]
    fn bullets_ordered_numbers_and_tasks_hang_under_their_text() {
        let theme = Theme::default();
        let m = msg(
            "alice",
            "- one\n* two\n3. third\n1. first\n- [ ] write\n- [x] test",
        );
        assert_eq!(
            body_lines(&m, 40),
            vec![
                "\u{2022} one",
                "\u{2022} two",
                "3. third",
                "1. first",
                "[ ] write",
                "[x] test"
            ]
        );
        let rows = body_rows_of(&m, 40);
        for (row, marker) in [(0, "\u{2022}"), (2, "3."), (4, "[ ]")] {
            assert_eq!(
                style_of(&rows[row], marker),
                Some(theme.messages_body.patch(theme.messages_list_marker)),
                "{marker}"
            );
        }
        // A wrapped item continues under its text, whatever the marker's width.
        let long = |marker: &str| {
            body_lines(
                &msg(
                    "alice",
                    &format!("{marker} one two three four five six seven eight"),
                ),
                22,
            )
        };
        for (marker, indent) in [("-", 2), ("10.", 4), ("- [x]", 4)] {
            let lines = if marker == "- [x]" {
                body_lines(
                    &msg("alice", "- [x] one two three four five six seven eight"),
                    22,
                )
            } else {
                long(marker)
            };
            assert!(lines.len() >= 2, "{marker}: {lines:?}");
            let blank = " ".repeat(if marker == "- [x]" { 4 } else { indent });
            assert!(lines[1].starts_with(&blank), "{marker}: {lines:?}");
            assert!(!lines[1].trim_start().is_empty());
            assert_eq!(
                lines[1].len() - lines[1].trim_start().len(),
                blank.len(),
                "{lines:?}"
            );
        }
    }

    #[test]
    fn nested_items_are_two_columns_deeper_and_mixed_kinds_nest() {
        let m = msg("alice", "- a\n  - b\n    - c\n  1. d\n- e");
        assert_eq!(
            body_lines(&m, 40),
            vec![
                "\u{2022} a",
                "  \u{2022} b",
                "    \u{2022} c",
                "  1. d",
                "\u{2022} e"
            ]
        );
        // An indented line that is not below an item is text as written.
        assert_eq!(body_lines(&msg("alice", "  - x"), 40), vec!["  - x"]);
    }

    #[test]
    fn deep_nesting_on_a_narrow_pane_keeps_the_text_in_view() {
        let deep = "- a\n  - b\n    - c\n      - d\n        - e\n          - f\n            - g";
        let m = msg("alice", deep);
        let lines = body_lines(&m, 16);
        assert_eq!(lines.len(), 7, "{lines:?}");
        for (line, letter) in lines.iter().zip("abcdefg".chars()) {
            assert!(line.contains(letter), "{line:?}");
            assert!(line.chars().count() <= 14, "{line:?}");
        }
    }

    #[test]
    fn headings_and_rules() {
        let theme = Theme::default();
        let m = msg("alice", "## Plan\n---\n##### deep\n#tag\n--");
        let lines = body_lines(&m, 20);
        assert_eq!(lines[0], "Plan");
        assert_eq!(lines[1], "\u{2500}".repeat(18));
        assert_eq!(&lines[2..], ["##### deep", "#tag", "--"]);
        let rows = body_rows_of(&m, 20);
        assert_eq!(
            style_of(&rows[0], "Plan"),
            Some(theme.messages_body.patch(theme.messages_heading))
        );
        assert_eq!(
            rows[1].spans.last().map(|s| s.style),
            Some(theme.messages_body.patch(theme.messages_rule))
        );
    }

    #[test]
    fn a_star_item_with_a_bare_star_is_a_paragraph_with_bold_as_in_the_web_client() {
        let theme = Theme::default();
        let m = msg("alice", "* a * b\n* c *d* e");
        let rows = body_rows_of(&m, 40);
        // No bullet on the first line: ` a ` is bold and the stars are gone.
        assert!(!text(&rows[0]).contains('\u{2022}'), "{}", text(&rows[0]));
        assert_eq!(
            style_of(&rows[0], " a "),
            Some(theme.messages_body.patch(theme.messages_bold))
        );
        // The second is an item whose text holds a bold pair.
        assert!(
            text(&rows[1])[2..].starts_with("\u{2022} c d e"),
            "{}",
            text(&rows[1])
        );
    }

    #[test]
    fn block_syntax_not_at_the_line_start_is_text() {
        let m = msg("alice", "see - this\na > b\n-x\n- \n1.5 is");
        assert_eq!(
            body_lines(&m, 40),
            vec!["see - this", "a > b", "-x", "-", "1.5 is"]
        );
    }

    #[test]
    fn inline_markdown_and_mentions_work_inside_blocks() {
        let theme = Theme::default();
        let m = with_refs("- *done* with @bob\n> _quoted_\n# *big*", &["bob"], &[]);
        let rows = body_rows_of(&m, 60);
        assert_eq!(text(&rows[0])[2..].to_string(), "\u{2022} done with @bob");
        assert_eq!(
            style_of(&rows[0], "done"),
            Some(theme.messages_body.patch(theme.messages_bold))
        );
        assert_eq!(
            style_of(&rows[0], "@bob"),
            Some(theme.messages_body.patch(theme.messages_mention))
        );
        assert_eq!(
            style_of(&rows[1], "quoted"),
            Some(theme.messages_body.patch(theme.messages_italic))
        );
        assert_eq!(
            style_of(&rows[2], "big").map(|s| s.add_modifier),
            Some(
                theme
                    .messages_body
                    .patch(theme.messages_heading)
                    .patch(theme.messages_bold)
                    .add_modifier
            )
        );
        // A style cut by a wrap keeps its style on both rows of an item.
        let long = msg("alice", "- *aaa bbb ccc ddd eee fff*");
        for row in &body_rows_of(&long, 14) {
            for sp in &row.spans {
                if ["aaa", "bbb", "ccc", "ddd", "eee", "fff"]
                    .iter()
                    .any(|w| sp.content.contains(w))
                {
                    assert_eq!(sp.style, theme.messages_body.patch(theme.messages_bold));
                }
            }
        }
    }

    #[test]
    fn a_search_match_in_a_block_is_highlighted() {
        let theme = Theme::default();
        let m = msg("alice", "> find the needle\n- and a needle");
        let rows = rows_searching(&m, 60, Some("needle"));
        for row in &rows {
            assert_eq!(
                style_of(row, "needle"),
                Some(theme.search_match),
                "{}",
                text(row)
            );
        }
    }

    #[test]
    fn a_fenced_block_is_drawn_as_written_on_its_own_style_without_its_fences() {
        let theme = Theme::default();
        let m = msg(
            "alice",
            "before\n```rust\nlet *p = x_y_;\n  - not a list\n```\nafter",
        );
        let lines = body_lines(&m, 30);
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert_eq!(lines[0], "before");
        // Padded to the body width, so a background makes a block.
        assert_eq!(lines[1], format!("{:<28}", "let *p = x_y_;"));
        assert_eq!(lines[2], format!("{:<28}", "  - not a list"));
        assert_eq!(lines[3], "after");
        let rows = body_rows_of(&m, 30);
        let code = theme.messages_body.patch(theme.messages_code_block);
        assert!(
            // After the two-column indent every span of the row is the block's.
            rows[1].spans[1..].iter().all(|s| s.style == code),
            "{:?}",
            rows[1].spans
        );
        assert_eq!(
            rows[0].spans.last().map(|s| s.style),
            Some(theme.messages_body)
        );
        assert!(!lines.join("").contains("rust") && !lines.join("").contains("```"));
    }

    #[test]
    fn a_long_code_line_wraps_and_every_row_is_a_code_row() {
        let theme = Theme::default();
        let m = msg(
            "alice",
            "```\nfn a_very_long_function_name_that_wraps(x: u32) -> u32 { x }\n```",
        );
        let rows = body_rows_of(&m, 24);
        assert!(rows.len() >= 3, "{:?}", texts(&rows));
        let code = theme.messages_body.patch(theme.messages_code_block);
        for row in &rows {
            assert!(row.spans[1..].iter().all(|s| s.style == code));
            assert_eq!(text(row)[2..].chars().count(), 22);
        }
    }

    #[test]
    fn a_fence_never_closed_is_ordinary_text() {
        let theme = Theme::default();
        let m = msg("alice", "```\n*a*\n- b");
        let rows = body_rows_of(&m, 30);
        assert_eq!(
            texts(&rows)
                .iter()
                .map(|t| t[2..].to_string())
                .collect::<Vec<_>>(),
            vec!["```", "a", "\u{2022} b"]
        );
        assert_eq!(
            style_of(&rows[1], "a"),
            Some(theme.messages_body.patch(theme.messages_bold))
        );
    }

    #[test]
    fn a_longer_fence_holds_a_line_of_three() {
        let m = msg("alice", "````\n```\nx\n````");
        let lines = body_lines(&m, 12);
        assert_eq!(
            lines,
            vec![format!("{:<10}", "```"), format!("{:<10}", "x")]
        );
    }

    #[test]
    fn a_search_match_inside_a_code_block_is_highlighted() {
        let theme = Theme::default();
        let m = msg("alice", "```\nlet needle = 1;\n```");
        let rows = rows_searching(&m, 60, Some("needle"));
        assert_eq!(style_of(&rows[0], "needle"), Some(theme.search_match));
    }

    #[test]
    fn mentions_and_links_in_a_code_block_are_literal() {
        let theme = Theme::default();
        let m = with_refs("```\n@bob [a](https://x.com) :tada:\n```", &["bob"], &[]);
        let rows = body_rows_of(&m, 50);
        assert!(text(&rows[0])[2..].starts_with("@bob [a](https://x.com) :tada:"));
        let code = theme.messages_body.patch(theme.messages_code_block);
        assert!(rows[0].spans[1..].iter().all(|s| s.style == code));
    }

    #[test]
    fn a_system_message_is_not_given_blocks_and_an_edited_block_message_keeps_its_mark() {
        let mut sys = msg("alice", "> x\n- y\n# z");
        sys.kind = MessageKind::System;
        assert_eq!(body_lines(&sys, 40), vec!["> x", "- y", "# z"]);
        let mut edited = msg("alice", "> quoted");
        edited.edited = true;
        let lines = body_lines(&edited, 40);
        assert!(lines[0].starts_with("\u{2502} quoted"), "{lines:?}");
        assert!(lines[0].contains("(edited)"), "{lines:?}");
    }

    #[test]
    fn every_block_theme_value_is_part_of_the_cached_rows_look() {
        let none = HashMap::new();
        let m = msg("alice", "# h\n> q\n- i\n---\n```\nc\n```");
        let base = Theme::default();
        let rows = |theme: &Theme| rows_under(&m, 40, theme, None, None, &none);
        let before = rows(&base);
        assert_eq!(rows(&base), before);
        let red = Style::new().fg(Color::Red);
        let variants = [
            (
                "heading",
                Theme {
                    messages_heading: red,
                    ..Theme::default()
                },
            ),
            (
                "quote",
                Theme {
                    messages_quote: red,
                    ..Theme::default()
                },
            ),
            (
                "code_block",
                Theme {
                    messages_code_block: red,
                    ..Theme::default()
                },
            ),
            (
                "rule",
                Theme {
                    messages_rule: red,
                    ..Theme::default()
                },
            ),
            (
                "list_marker",
                Theme {
                    messages_list_marker: red,
                    ..Theme::default()
                },
            ),
        ];
        for (name, theme) in &variants {
            assert_ne!(rows(theme), before, "{name} changes the rows");
            assert_eq!(rows(&base), before, "and back");
        }
        let mut other = Theme::default();
        other.markers.bullet = "*".to_string();
        assert_ne!(rows(&other), before, "the bullet");
        let mut other = Theme::default();
        other.markers.quote = ">".to_string();
        assert_ne!(rows(&other), before, "the quote gutter");
        assert_eq!(rows(&base), before);
    }

    #[test]
    fn the_table_header_and_border_styles_are_part_of_the_cached_rows_look() {
        let none = HashMap::new();
        let m = msg("alice", "| a | b |\n|---|---|\n| 1 | 2 |");
        let base = Theme::default();
        let before = rows_under(&m, 40, &base, None, None, &none);
        assert_eq!(rows_under(&m, 40, &base, None, None, &none), before);
        let red = Style::new().fg(Color::Red);
        let header = Theme {
            messages_table_header: red,
            ..Theme::default()
        };
        let themed = rows_under(&m, 40, &header, None, None, &none);
        assert_ne!(themed, before, "the header style changes the rows");
        // (The first row is the top border; the header is the second, and `b` only appears there:
        // `a` is in the author's name.)
        assert_eq!(
            style_of(&themed[1], "b").and_then(|s| s.fg),
            Some(Color::Red)
        );
        let border = Theme {
            messages_table_border: red,
            ..Theme::default()
        };
        let themed = rows_under(&m, 40, &border, None, None, &none);
        assert_ne!(themed, before, "the border style changes the rows");
        assert_eq!(
            style_of(&themed[0], "\u{250c}").and_then(|s| s.fg),
            Some(Color::Red)
        );
        // And back: the cache does not keep the other theme's rows.
        assert_eq!(rows_under(&m, 40, &base, None, None, &none), before);
    }

    // Tables.

    /// The table of the web client comparison: alignments, styles, an escaped pipe, a short row and a
    /// row with an extra cell.
    const TABLE: &str = "| Name | Qty | Price |\n|:-----|:---:|------:|\n| apple | 3 | 1.50 |\n| *banana* | 12 | 0.25 |\n| `cherry` @bob | 100 | 10 |\n| pipe \\| inside | x | y |\n| short |\n| 1 | 2 | 3 | 4 |";

    /// The lines of `body_lines`, without the blanks at their ends.
    fn trimmed_lines(m: &Message, width: u16) -> Vec<String> {
        body_lines(m, width)
            .into_iter()
            .map(|l| l.trim_end().to_string())
            .collect()
    }

    /// A box line over columns of `widths`.
    fn box_line(widths: &[usize], line: crate::ui::table::Line) -> String {
        crate::ui::table::border(widths, line)
    }

    /// A row of the three-column table of `TABLE`: columns of 13, 3 and 5.
    fn trow(a: &str, b: &str, c: &str) -> String {
        format!("\u{2502} {a:<13} \u{2502} {b:^3} \u{2502} {c:>5} \u{2502}")
    }

    #[test]
    fn a_table_is_drawn_in_a_box_with_aligned_columns() {
        use crate::ui::table::Line::{Bottom, Middle, Top};
        let m = msg("alice", TABLE);
        let w = [13, 3, 5];
        assert_eq!(
            trimmed_lines(&m, 80),
            vec![
                box_line(&w, Top),
                trow("Name", "Qty", "Price"),
                box_line(&w, Middle),
                trow("apple", "3", "1.50"),
                trow("banana", "12", "0.25"),
                trow("cherry @bob", "100", "10"),
                trow("pipe | inside", "x", "y"),
                trow("short", "", ""),
                trow("1", "2", "3"),
                box_line(&w, Bottom),
            ]
        );
    }

    #[test]
    fn every_row_of_a_table_is_as_wide_as_its_box() {
        let m = msg("alice", TABLE);
        let lines = body_lines(&m, 80);
        // 13 + 3 + 5 for the cells and 10 for the box.
        assert!(lines.iter().all(|l| l.chars().count() == 31), "{lines:#?}");
    }

    #[test]
    fn the_header_the_box_and_the_cells_have_their_own_styles() {
        let theme = Theme::default();
        let body = theme.messages_body;
        let m = with_refs(TABLE, &["bob"], &[]);
        let rows = body_rows_of(&m, 80);
        // The first span of a row is the layout's two-column indent.
        assert_eq!(
            rows[0].spans[1].style,
            body.patch(theme.messages_table_border)
        );
        assert_eq!(
            rows[2].spans[1].style,
            body.patch(theme.messages_table_border)
        );
        assert_eq!(
            rows.last().unwrap().spans[1].style,
            body.patch(theme.messages_table_border)
        );
        assert_eq!(
            style_of(&rows[1], "\u{2502}"),
            Some(body.patch(theme.messages_table_border))
        );
        assert_eq!(
            style_of(&rows[1], "Name"),
            Some(body.patch(theme.messages_table_header))
        );
        assert_eq!(
            style_of(&rows[1], "Price"),
            Some(body.patch(theme.messages_table_header))
        );
        assert_eq!(style_of(&rows[3], "apple"), Some(body));
        assert_eq!(
            style_of(&rows[4], "banana"),
            Some(body.patch(theme.messages_bold))
        );
        assert_eq!(
            style_of(&rows[5], "cherry"),
            Some(body.patch(theme.messages_code))
        );
        assert_eq!(
            style_of(&rows[5], "@bob"),
            Some(body.patch(theme.messages_mention))
        );
    }

    #[test]
    fn extra_cells_are_dropped_and_missing_ones_are_empty() {
        let m = msg("alice", TABLE);
        let all = body_lines(&m, 80).join("\n");
        assert!(!all.contains('4'), "the fourth cell is dropped: {all}");
        assert!(trimmed_lines(&m, 80).contains(&trow("short", "", "")));
    }

    #[test]
    fn a_table_without_rows_is_a_header_in_a_box() {
        use crate::ui::table::Line::{Bottom, Middle, Top};
        let m = msg("alice", "| a | b |\n|---|---|");
        let w = [1, 1];
        assert_eq!(
            trimmed_lines(&m, 40),
            vec![
                box_line(&w, Top),
                "\u{2502} a \u{2502} b \u{2502}".to_string(),
                box_line(&w, Middle),
                box_line(&w, Bottom)
            ]
        );
    }

    #[test]
    fn what_is_not_a_table_is_drawn_as_written() {
        let m = msg(
            "alice",
            "| no | delimiter |\n| a | b |\n\nno leading pipe | a | b |\n--|--|--\nx | y | z",
        );
        assert_eq!(
            body_lines(&m, 60),
            vec![
                "| no | delimiter |",
                "| a | b |",
                "",
                "no leading pipe | a | b |",
                "--|--|--",
                "x | y | z"
            ]
        );
    }

    #[test]
    fn text_around_a_table_is_laid_out_as_before() {
        use crate::ui::table::Line::{Bottom, Middle, Top};
        let m = msg("alice", "before\n| a |\n|---|\n| 1 |\n\nafter");
        let w = [1];
        assert_eq!(
            trimmed_lines(&m, 40),
            vec![
                "before".to_string(),
                box_line(&w, Top),
                "\u{2502} a \u{2502}".to_string(),
                box_line(&w, Middle),
                "\u{2502} 1 \u{2502}".to_string(),
                box_line(&w, Bottom),
                String::new(),
                "after".to_string()
            ]
        );
    }

    #[test]
    fn a_table_that_fits_does_not_wrap_a_cell() {
        let m = msg("alice", "| one | two |\n|---|---|\n| aaaa bbbb | cc |");
        // A top border, the header, a line, one row and a bottom border.
        assert_eq!(trimmed_lines(&m, 40).len(), 5);
    }

    const WIDE: &str = "| Column one | Column two | Column three | Column four |\n|---|---|---|---|\n| a fairly long sentence in the first column that goes on and on | another long sentence in the second column of this row | third | fourth with several more words to make the whole row very wide indeed |";

    #[test]
    fn a_table_too_wide_shrinks_its_columns_and_wraps_its_cells() {
        let m = msg("alice", WIDE);
        let lines = body_lines(&m, 100);
        // No row is wider than the body (98 columns) and the table is taller than it was typed.
        assert!(lines.iter().all(|l| l.chars().count() <= 98), "{lines:#?}");
        assert!(lines.len() > 6, "{lines:#?}");
        // The box is whole: borders at the top and bottom and a line under the header.
        assert!(lines[0].starts_with('\u{250c}') && lines.last().unwrap().starts_with('\u{2514}'));
        let middle = lines
            .iter()
            .position(|l| l.starts_with('\u{251c}'))
            .expect("line under header");
        assert!(middle >= 2, "the header wraps: {lines:#?}");
        assert!(lines.len() - middle - 2 >= 2, "the row wraps: {lines:#?}");
        // Every drawn row is as wide as the box.
        assert!(
            lines
                .iter()
                .all(|l| l.chars().count() == lines[0].chars().count()),
            "{lines:#?}"
        );
        // The short column keeps its width: `third` is on one row.
        assert!(lines.iter().any(|l| l.contains("third")), "{lines:#?}");
        let all = lines.join(" ");
        assert!(all.contains("indeed") && all.contains("column"), "{all}");
    }

    #[test]
    fn the_cells_of_a_row_start_on_the_same_row() {
        let m = msg(
            "alice",
            "| a | b |\n|---|---|\n| one two three four five six seven | x |",
        );
        let lines = trimmed_lines(&m, 24);
        // The first row of the body holds both the start of the long cell and `x`.
        let first = lines.iter().position(|l| l.contains("one")).expect("row");
        assert!(lines[first].contains(" x "), "{lines:#?}");
        assert!(lines.len() > 5, "{lines:#?}");
    }

    #[test]
    fn a_style_cut_by_a_wrap_in_a_cell_keeps_its_style_on_every_row() {
        let theme = Theme::default();
        let m = msg("alice", "| h |\n|---|\n| *aaa bbb ccc ddd eee* |");
        let rows = body_rows_of(&m, 12);
        // The cell wraps onto several rows, and every span with text in them is bold.
        assert!(rows.len() >= 7, "{:?}", texts(&rows));
        let mut seen = 0;
        for row in &rows[3..rows.len() - 1] {
            for sp in row.spans.iter().skip(1) {
                if sp.content.chars().any(char::is_alphabetic) {
                    assert_eq!(
                        sp.style,
                        theme.messages_body.patch(theme.messages_bold),
                        "{:?}",
                        sp.content
                    );
                    seen += 1;
                }
            }
        }
        assert!(seen >= 3);
    }

    #[test]
    fn a_search_match_in_a_cell_is_highlighted() {
        let theme = Theme::default();
        let m = msg("alice", "| a | b |\n|---|---|\n| find the needle | x |");
        let rows = rows_searching(&m, 60, Some("needle"));
        let row = rows
            .iter()
            .find(|r| text(r).contains("needle"))
            .expect("row");
        assert_eq!(style_of(row, "needle"), Some(theme.search_match));
    }

    #[test]
    fn a_table_at_the_smallest_width_neither_panics_nor_loses_text() {
        // Many columns far too narrow: every column at its floor, nothing panics.
        let m = msg("alice", WIDE);
        for width in [4u16, 8, 12, 20, 30] {
            assert!(!body_lines(&m, width).is_empty(), "{width}");
        }
        // One column keeps all its text, broken across rows where it must be.
        let one = msg("alice", "| h |\n|---|\n| abcdefghij |");
        for width in [4u16, 6, 8] {
            let lines = body_lines(&one, width);
            let letters: String = lines
                .iter()
                .skip(3)
                .flat_map(|l| l.chars())
                .filter(|c| c.is_alphabetic())
                .collect();
            assert_eq!(letters, "abcdefghij", "{width}: {lines:?}");
        }
        // A table that can fit with its box is never wider than the body.
        let small = msg("alice", "| a | b |\n|---|---|\n| 1 | 2 |");
        for width in [11u16, 12, 14] {
            let lines = body_lines(&small, width);
            assert!(
                lines
                    .iter()
                    .all(|l| l.chars().count() <= usize::from(width) - 2),
                "{width}: {lines:?}"
            );
        }
    }

    #[test]
    fn a_table_in_a_system_message_is_not_a_table() {
        let mut m = msg("alice", "| a |\n|---|\n| 1 |");
        m.kind = MessageKind::System;
        assert_eq!(body_lines(&m, 40), vec!["| a |", "|---|", "| 1 |"]);
    }

    fn alias_map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn a_message_with_reactions_gets_one_row_under_its_body() {
        let plain = msg("alice", "deploy done");
        let m = reacted(
            "deploy done",
            vec![reaction("+1", &["a", "b", "c"]), reaction("tada", &["d"])],
        );
        let none = HashMap::new();
        let before = rows_with(&plain, 60, MessageLayout::Compact, &none, None);
        let rows = rows_with(&m, 60, MessageLayout::Compact, &none, None);
        assert_eq!(rows.len(), before.len() + 1);
        assert_eq!(
            text(&rows[0]),
            text(&before[0]),
            "the body row is unchanged"
        );
        // Hangs under the body: time (5) + space + author column (5) + two spaces.
        assert_eq!(text(&rows[1]), format!("{}👍 3  🎉 1", " ".repeat(13)));
    }

    #[test]
    fn a_message_without_reactions_is_drawn_as_before() {
        let m = msg("alice", "deploy done");
        let none = HashMap::new();
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            assert_eq!(
                texts(&rows_with(&m, 40, layout, &none, None)),
                texts(&rows_at(&m, 40, layout, 5))
            );
        }
        // A message with only empty reactions list is the same thing.
        assert!(m.reactions.is_empty());
    }

    #[test]
    fn two_line_puts_the_reaction_row_under_the_indented_body() {
        let m = reacted("hello", vec![reaction("+1", &["a"])]);
        let rows = rows_with(&m, 40, MessageLayout::TwoLine, &HashMap::new(), None);
        assert_eq!(texts(&rows)[1..], ["  hello", "  👍 1"]);
    }

    #[test]
    fn reactions_wrap_by_whole_items_and_never_exceed_the_width() {
        let aliases = alias_map(&[("a", "AAAA"), ("b", "BBBB"), ("c", "CCCC")]);
        let m = reacted(
            "x",
            vec![
                reaction("a", &["u"]),
                reaction("b", &["u"]),
                reaction("c", &["u"]),
            ],
        );
        // Two-line, width 16: the body column is 14, so two 6-wide items and the gap just fit.
        let rows = rows_with(&m, 16, MessageLayout::TwoLine, &aliases, None);
        assert_eq!(texts(&rows)[2..], ["  AAAA 1  BBBB 1", "  CCCC 1"]);
        // At every width the reaction rows fit, and every row holds only whole items.
        for width in [12, 14, 16, 20, 30, 52, 80] {
            let rows = rows_with(&m, width, MessageLayout::TwoLine, &aliases, None);
            for line in &rows[2..] {
                let shown = text(line);
                assert!(
                    shown.width() <= usize::from(width).max(12),
                    "{width}: {shown:?}"
                );
                for item in shown.trim().split(REACTION_GAP) {
                    assert!(
                        ["AAAA 1", "BBBB 1", "CCCC 1"].contains(&item),
                        "{width}: {item:?} in {shown:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn an_item_wider_than_the_row_is_cut_with_an_ellipsis() {
        let aliases = alias_map(&[("x", "WWWWWWWW")]);
        let users = vec!["u"; 100];
        let m = reacted("x", vec![reaction("x", &users)]);
        // Body column 12: "WWWWWWWW 100" is exactly 12 wide, so it fits.
        let rows = rows_with(&m, 14, MessageLayout::TwoLine, &aliases, None);
        assert_eq!(text(&rows[2]), "  WWWWWWWW 100");
        // A narrower row cannot go below MIN_BODY (10), so the item is cut to it.
        let rows = rows_with(&m, 8, MessageLayout::TwoLine, &aliases, None);
        let shown = text(&rows[2]);
        assert!(shown.trim().width() <= MIN_BODY, "{shown:?}");
        assert!(shown.trim().ends_with('\u{2026}'), "{shown:?}");
    }

    #[test]
    fn the_users_own_reactions_take_the_own_style() {
        let theme = Theme::default();
        let m = reacted(
            "x",
            vec![
                reaction("+1", &["alice", "me"]),
                reaction("tada", &["alice"]),
            ],
        );
        let rows = rows_with(&m, 40, MessageLayout::TwoLine, &HashMap::new(), Some("me"));
        let spans = &rows[2].spans;
        // indent, +1 item, gap, tada item
        assert_eq!(spans[1].style, theme.messages_reactions_own);
        assert_eq!(spans[3].style, theme.messages_reactions);
        assert_ne!(spans[1].style, spans[3].style);
        // Without an own username nothing is own.
        let rows = rows_with(&m, 40, MessageLayout::TwoLine, &HashMap::new(), None);
        assert_eq!(rows[2].spans[1].style, theme.messages_reactions);
    }

    #[test]
    fn aliases_and_raw_names_show_in_the_row_and_hostile_names_are_sanitized() {
        let aliases = alias_map(&[("partyparrot", "🦜")]);
        let m = reacted(
            "x",
            vec![
                reaction("partyparrot", &["a", "b"]),
                reaction("unknown_thing", &["a"]),
                reaction("bad\u{1b}[31mname\u{7}", &["a"]),
            ],
        );
        let rows = rows_with(&m, 80, MessageLayout::TwoLine, &aliases, None);
        let shown = text(&rows[2]);
        assert!(shown.contains("🦜 2"), "{shown:?}");
        assert!(shown.contains(":unknown_thing: 1"), "{shown:?}");
        assert!(!shown.chars().any(|c| c.is_control()), "{shown:?}");
    }

    #[test]
    fn usernames_never_appear_in_the_row() {
        let m = reacted("x", vec![reaction("+1", &["SENTINEL-USER-1", "other"])]);
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let rows = rows_with(&m, 80, layout, &HashMap::new(), Some("SENTINEL-USER-1"));
            assert!(!texts(&rows).join("\n").contains("SENTINEL"));
        }
    }

    // ---- custom emojis (text fallback)

    #[test]
    fn a_custom_emoji_in_a_body_is_its_name_in_the_custom_style() {
        let list = customs(&[("rtshipit", &["rtship"])]);
        let custom_style = Theme::default().messages_custom_emoji;
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let rows = rows_custom(
                &msg("alice", "go :rtshipit: now :rtship:"),
                60,
                layout,
                &list,
            );
            let all = texts(&rows).join("\n");
            // The alias is drawn exactly as the emoji's own name is.
            assert!(
                all.contains("go :rtshipit: now :rtshipit:"),
                "{layout:?}: {all}"
            );
            let body = rows.iter().find(|r| text(r).contains("go ")).unwrap();
            assert_ne!(custom_style, Theme::default().messages_body);
            assert_eq!(
                style_of(body, ":rtshipit:").map(|s| s.add_modifier),
                Some(custom_style.add_modifier)
            );
            assert_eq!(
                style_of(body, "go ").map(|s| s.add_modifier),
                Some(Theme::default().messages_body.add_modifier),
                "the text around it keeps the body style"
            );
        }
    }

    #[test]
    fn an_unknown_name_and_a_name_in_code_stay_as_written_and_unstyled() {
        let list = customs(&[("rtshipit", &[])]);
        let rows = rows_custom(
            &msg("alice", "use `:rtshipit:` or :rt_unknown:"),
            60,
            MessageLayout::TwoLine,
            &list,
        );
        let all = texts(&rows).join("\n");
        assert!(all.contains("use :rtshipit: or :rt_unknown:"), "{all}");
        let body = &rows[1];
        // The indent, the text before, the code span and the text after: the name in code is not
        // a custom emoji (no italic stand-in) and the unknown name is plain.
        assert_eq!(body.spans.len(), 4, "{:?}", body.spans);
        assert_eq!(
            body.spans[2].style,
            Theme::default()
                .messages_body
                .patch(Theme::default().messages_code)
        );
        assert!(
            body.spans
                .iter()
                .all(|s| !s.style.add_modifier.contains(Modifier::ITALIC)),
            "{:?}",
            body.spans
        );
    }

    #[test]
    fn unicode_wins_over_a_custom_emoji_of_the_same_name() {
        let list = customs(&[("tada", &[])]);
        let rows = rows_custom(
            &msg("alice", "yay :tada:"),
            60,
            MessageLayout::TwoLine,
            &list,
        );
        assert!(texts(&rows).join("\n").contains("yay 🎉"));
    }

    #[test]
    fn a_custom_name_wider_than_the_pane_is_cut_across_rows_and_stays_styled() {
        let list = customs(&[("rt_a_very_long_custom_emoji_name", &[])]);
        let rows = rows_custom(
            &msg("alice", ":rt_a_very_long_custom_emoji_name:"),
            12,
            MessageLayout::TwoLine,
            &list,
        );
        let custom_style = Theme::default().messages_custom_emoji;
        let body: Vec<&Line> = rows.iter().skip(1).collect();
        assert!(body.len() >= 3);
        for row in body {
            assert!(
                row.spans
                    .iter()
                    .filter(|sp| !sp.content.trim().is_empty())
                    .all(|sp| sp.style.add_modifier == custom_style.add_modifier),
                "{:?}",
                row.spans
            );
            assert!(!text(row).chars().any(|c| c as u32 >= 0x10_8000));
        }
    }

    #[test]
    fn a_custom_reaction_is_its_name_in_the_custom_style_followed_by_the_count() {
        let list = customs(&[("rtshipit", &[])]);
        let m = reacted(
            "x",
            vec![reaction("rtshipit", &["a", "b"]), reaction("+1", &["a"])],
        );
        let rows = rows_custom(&m, 80, MessageLayout::TwoLine, &list);
        let shown = text(&rows[2]);
        assert!(shown.contains(":rtshipit: 2"), "{shown}");
        assert!(shown.contains("👍 1"), "{shown}");
        let custom = Theme::default().messages_custom_emoji;
        assert_eq!(
            style_of(&rows[2], ":rtshipit:").map(|s| s.add_modifier.contains(custom.add_modifier)),
            Some(true)
        );
        // Not loaded: the same name is just a raw name, unstyled.
        let rows = rows_custom(
            &m,
            80,
            MessageLayout::TwoLine,
            &crate::app::emoji::NO_CUSTOM,
        );
        assert!(text(&rows[2]).contains(":rtshipit: 2"));
        assert_ne!(
            style_of(&rows[2], ":rtshipit:").map(|s| s.add_modifier.contains(custom.add_modifier)),
            Some(true)
        );
    }

    #[test]
    fn server_text_cannot_carry_the_clients_emoji_cells() {
        let m = msg(
            "alice",
            "a\u{10FFF0}rtshipit\u{10FFF1}b \u{10EEEE}\u{305}\u{305}",
        );
        let list = customs(&[("rtshipit", &[])]);
        let rows = rows_custom(&m, 60, MessageLayout::TwoLine, &list);
        let all = texts(&rows[1..]).join("\n");
        assert!(all.contains("artshipitb"), "{all:?}");
        assert!(
            !all.contains(':'),
            "no colon was made from a smuggled cell: {all:?}"
        );
        assert!(!all.contains('\u{10EEEE}'));
    }

    // ---- custom emojis (images)

    use crate::app::emoji::{EmojiView, Graphics, ImageState, Images, Look, image_cell};
    use crate::emoji_image::Rgba;

    fn rows_in(
        m: &Message,
        width: u16,
        layout: MessageLayout,
        view: EmojiView<'_>,
    ) -> Vec<Line<'static>> {
        let format = TimeFormat::default();
        let theme = Theme::default();
        let ctx = RowCtx {
            layout,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: view,
            attach: crate::ui::attachment::AttachView::none(),
            own_user: Some("me"),
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        render_rows(m, width, &ctx)
    }

    fn pixel() -> Rgba {
        Rgba {
            width: 1,
            height: 1,
            pixels: vec![1, 2, 3, 255].into(),
            ..Default::default()
        }
    }

    /// The image states an emoji goes through, as `Images` of a session.
    fn images_in(state: Option<ImageState>) -> Images {
        let mut images = Images::default();
        if let Some(state) = state {
            images.set_state("rtshipit", state);
        }
        images
    }

    fn ready(uploaded: bool) -> ImageState {
        ImageState::Ready {
            etag: String::new(),
            image: pixel(),
            id: 7,
            uploaded,
        }
    }

    fn failed() -> ImageState {
        ImageState::Failed {
            etag: String::new(),
        }
    }

    const IMAGE_BODY: &str = "ship it :rtshipit: and then :rtshipit: again, the quick brown fox \
                              jumps :rtshipit::rtshipit: over the lazy dog :rtshipit: ok";

    #[test]
    fn rows_do_not_change_when_the_image_arrives() {
        let list = customs(&[("rtshipit", &[])]);
        let m = reacted(
            IMAGE_BODY,
            vec![reaction("rtshipit", &["a", "b"]), reaction("tada", &["c"])],
        );
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            for width in 12..=70u16 {
                let mut shapes = Vec::new();
                for state in [None, Some(ready(false)), Some(ready(true))] {
                    let images = images_in(state);
                    let view = EmojiView {
                        custom: &list,
                        aliases: &crate::ui::emoji::NO_ALIASES,
                        images: &images,
                        graphics: Graphics::Supported,
                        now_ms: 0,
                    };
                    let rows = rows_in(&m, width, layout, view);
                    let widths: Vec<usize> = rows.iter().map(|r| r.width()).collect();
                    // Below this the Compact prefix and `MIN_BODY` alone are wider than the pane.
                    if width >= 30 {
                        assert!(
                            widths.iter().all(|w| *w <= usize::from(width)),
                            "{widths:?}"
                        );
                    }
                    shapes.push(widths);
                }
                assert_eq!(
                    shapes[0], shapes[1],
                    "{layout:?} at {width}: stand-in vs not uploaded"
                );
                assert_eq!(
                    shapes[0], shapes[2],
                    "{layout:?} at {width}: stand-in vs image"
                );
            }
        }
    }

    /// How many texts the row cache of this thread holds.
    fn kept_texts() -> usize {
        TEXT_CACHE.with(|c| c.borrow().entries.len())
    }

    #[test]
    fn a_text_is_kept_once_and_found_again() {
        TEXT_CACHE.with(|c| c.borrow_mut().entries.clear());
        let theme = Theme::default();
        let none = HashMap::new();
        let a = msg("alice", "first text");
        rows_under(&a, 60, &theme, None, None, &none);
        assert_eq!(kept_texts(), 1);
        // The same text again, and the same text from another message, add nothing.
        rows_under(&a, 60, &theme, None, None, &none);
        let mut same = a.clone();
        same.id = "other".to_string();
        rows_under(&same, 60, &theme, None, None, &none);
        assert_eq!(kept_texts(), 1);
        // Another text, or the same one at another width, is another entry.
        rows_under(&msg("alice", "second text"), 60, &theme, None, None, &none);
        assert_eq!(kept_texts(), 2);
    }

    #[test]
    fn text_with_an_emoji_image_is_never_kept_so_its_frame_follows_the_clock() {
        TEXT_CACHE.with(|c| c.borrow_mut().entries.clear());
        let list = customs(&[("rtshipit", &[])]);
        let images = images_in(Some(ready(true)));
        let view = EmojiView {
            custom: &list,
            aliases: &crate::ui::emoji::NO_ALIASES,
            images: &images,
            graphics: Graphics::Supported,
            now_ms: 0,
        };
        rows_in(
            &msg("alice", "go :rtshipit: now"),
            60,
            MessageLayout::TwoLine,
            view,
        );
        assert_eq!(kept_texts(), 0);
        // The same text with no image to draw is plain text and is kept.
        let plain = EmojiView::none();
        rows_in(
            &msg("alice", "go :rtshipit: now"),
            60,
            MessageLayout::TwoLine,
            plain,
        );
        assert_eq!(kept_texts(), 1);
    }

    #[test]
    fn a_ready_image_is_drawn_as_placeholder_cells_with_its_id_as_foreground() {
        let list = customs(&[("rtshipit", &[])]);
        let images = images_in(Some(ready(true)));
        let view = EmojiView {
            custom: &list,
            aliases: &crate::ui::emoji::NO_ALIASES,
            images: &images,
            graphics: Graphics::Supported,
            now_ms: 0,
        };
        let rows = rows_in(
            &msg("alice", "go :rtshipit: now"),
            60,
            MessageLayout::TwoLine,
            view,
        );
        let row = &rows[1];
        let run = row
            .spans
            .iter()
            .find(|sp| sp.content.starts_with(crate::kitty::PLACEHOLDER))
            .expect("a placeholder span");
        assert_eq!(
            run.content,
            format!("{}{}", crate::kitty::cell(0), crate::kitty::cell(1))
        );
        assert_eq!(run.style.fg, Some(Color::Rgb(0, 0, 7)));
        // The words around it are plain body text.
        let before = row
            .spans
            .iter()
            .find(|sp| sp.content.contains("go "))
            .unwrap();
        assert_ne!(before.style.fg, Some(Color::Rgb(0, 0, 7)));
        assert!(!text(row).contains(":rtshipit:"));
        // Two columns wide, like the stand-in it replaces.
        assert_eq!(run.content.width(), 2);
    }

    #[test]
    fn the_stand_in_is_two_blank_columns_in_the_custom_style() {
        let list = customs(&[("rtshipit", &[])]);
        let images = images_in(None);
        let view = EmojiView {
            custom: &list,
            aliases: &crate::ui::emoji::NO_ALIASES,
            images: &images,
            graphics: Graphics::Supported,
            now_ms: 0,
        };
        let rows = rows_in(
            &msg("alice", "go :rtshipit: now"),
            60,
            MessageLayout::TwoLine,
            view,
        );
        let shown = text(&rows[1]);
        assert!(shown.contains("go \u{a0}\u{a0} now"), "{shown:?}");
        assert!(!shown.contains(":rtshipit:"));
        assert!(!shown.chars().any(|c| (c as u32) >= 0x10_8000));
    }

    #[test]
    fn a_failed_image_shows_its_name_and_the_message_is_measured_again_once() {
        let list = customs(&[("rtshipit", &[])]);
        let m = msg("alice", "aaaa bbbb :rtshipit: cccc dddd eeee ffff");
        let count = |state: Option<ImageState>| {
            let images = images_in(state);
            let view = EmojiView {
                custom: &list,
                aliases: &crate::ui::emoji::NO_ALIASES,
                images: &images,
                graphics: Graphics::Supported,
                now_ms: 0,
            };
            rows_in(&m, 20, MessageLayout::TwoLine, view)
        };
        let waiting = count(None);
        let ok = count(Some(ready(true)));
        let bad = count(Some(failed()));
        assert_eq!(waiting.len(), ok.len());
        assert!(texts(&bad).join("\n").contains(":rtshipit:"));
        assert!(
            bad.len() >= ok.len(),
            "the full name is wider than two columns"
        );
        // And it stays what it was: asking again gives the same rows.
        assert_eq!(texts(&count(Some(failed()))), texts(&bad));
    }

    #[test]
    fn a_terminal_without_images_draws_the_name_whatever_the_images_do() {
        let list = customs(&[("rtshipit", &[])]);
        let m = reacted(IMAGE_BODY, vec![reaction("rtshipit", &["a"])]);
        let mut all = Vec::new();
        for state in [None, Some(ready(true)), Some(failed())] {
            let images = images_in(state);
            let view = EmojiView {
                custom: &list,
                aliases: &crate::ui::emoji::NO_ALIASES,
                images: &images,
                graphics: Graphics::Unsupported,
                now_ms: 0,
            };
            let rows = rows_in(&m, 40, MessageLayout::TwoLine, view);
            assert!(texts(&rows).join("\n").contains(":rtshipit:"));
            assert!(
                !texts(&rows)
                    .join("\n")
                    .chars()
                    .any(|c| (c as u32) >= 0x10_8000 || c == crate::kitty::PLACEHOLDER)
            );
            all.push(texts(&rows));
        }
        assert_eq!(all[0], all[1]);
        assert_eq!(all[0], all[2]);
    }

    #[test]
    fn a_reaction_with_an_image_keeps_its_width_and_count() {
        let list = customs(&[("rtshipit", &[])]);
        let m = reacted("x", vec![reaction("rtshipit", &["a", "b"])]);
        let widths = |state: Option<ImageState>| {
            let images = images_in(state);
            let view = EmojiView {
                custom: &list,
                aliases: &crate::ui::emoji::NO_ALIASES,
                images: &images,
                graphics: Graphics::Supported,
                now_ms: 0,
            };
            rows_in(&m, 40, MessageLayout::TwoLine, view)
        };
        let waiting = widths(None);
        let ok = widths(Some(ready(true)));
        assert_eq!(waiting[2].width(), ok[2].width());
        assert!(text(&ok[2]).ends_with(" 2"), "{:?}", text(&ok[2]));
        let run = ok[2]
            .spans
            .iter()
            .find(|sp| sp.content.starts_with(crate::kitty::PLACEHOLDER))
            .expect("the image");
        assert_eq!(run.style.fg, Some(Color::Rgb(0, 0, 7)));
    }

    #[test]
    fn two_runs_of_the_same_image_side_by_side_are_two_runs() {
        let list = customs(&[("rtshipit", &[])]);
        let images = images_in(Some(ready(true)));
        let view = EmojiView {
            custom: &list,
            aliases: &crate::ui::emoji::NO_ALIASES,
            images: &images,
            graphics: Graphics::Supported,
            now_ms: 0,
        };
        let rows = rows_in(
            &msg("alice", ":rtshipit::rtshipit:"),
            60,
            MessageLayout::TwoLine,
            view,
        );
        let cells: String = rows[1]
            .spans
            .iter()
            .filter(|sp| sp.content.starts_with(crate::kitty::PLACEHOLDER))
            .map(|sp| sp.content.to_string())
            .collect();
        let one = format!("{}{}", crate::kitty::cell(0), crate::kitty::cell(1));
        assert_eq!(cells, format!("{one}{one}"), "columns 0,1 then 0,1 again");
        let _ = (Look::Text, image_cell(1));
    }

    // ---- emoji shortcodes in the body

    #[test]
    fn shortcodes_in_a_body_are_drawn_as_emoji_in_both_layouts() {
        let m = msg("alice", "ship it :tada: now :+1:");
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let rows = rows_with(&m, 60, layout, &HashMap::new(), None);
            let all = texts(&rows).join("\n");
            assert!(all.contains("ship it 🎉 now 👍"), "{layout:?}: {all}");
            assert!(
                !all.contains(":tada:") && !all.contains(":+1:"),
                "{layout:?}: {all}"
            );
        }
    }

    #[test]
    fn an_alias_applies_in_the_body() {
        let aliases = alias_map(&[("partyparrot", "🦜")]);
        let m = msg("alice", "go :partyparrot: go");
        let rows = rows_with(&m, 60, MessageLayout::TwoLine, &aliases, None);
        assert_eq!(text(&rows[1]), "  go 🦜 go");
    }

    #[test]
    fn what_is_not_a_shortcode_stays_as_written() {
        let m = msg("alice", "at 10:100:20 use `:tada:` and :nope_x: ok");
        let rows = rows_with(&m, 80, MessageLayout::TwoLine, &HashMap::new(), None);
        assert_eq!(text(&rows[1]), "  at 10:100:20 use :tada: and :nope_x: ok");
    }

    #[test]
    fn system_messages_and_deleted_lines_are_not_drawn_with_emoji() {
        let mut system = msg("alice", "* added :tada:");
        system.kind = MessageKind::System;
        let rows = rows_with(&system, 60, MessageLayout::TwoLine, &HashMap::new(), None);
        assert!(texts(&rows).join("\n").contains(":tada:"));
        let mut deleted = msg("alice", ":tada:");
        deleted.kind = MessageKind::Deleted;
        let rows = rows_with(&deleted, 60, MessageLayout::TwoLine, &HashMap::new(), None);
        assert!(!texts(&rows).join("\n").contains('🎉'));
    }

    #[test]
    fn a_message_still_being_sent_draws_like_the_confirmed_one() {
        let mut pending = msg("me", "thanks :+1:");
        pending.send = crate::data::SendState::Sending;
        let rows = rows_with(&pending, 60, MessageLayout::TwoLine, &HashMap::new(), None);
        assert!(texts(&rows).join("\n").contains("thanks 👍"));
    }

    #[test]
    fn lines_wrap_by_the_drawn_width_and_never_exceed_the_pane() {
        // `:tada:` is six columns written and two drawn: the wrap must use the drawn width.
        let body = vec![":tada:"; 40].join(" ");
        let m = msg("alice", &body);
        for width in [12u16, 20, 31, 52, 80] {
            let rows = rows_with(&m, width, MessageLayout::TwoLine, &HashMap::new(), None);
            for row in &rows[1..] {
                let shown = text(row);
                assert!(
                    shown.width() <= usize::from(width).max(MIN_BODY + 2),
                    "{width}: {} wide: {shown:?}",
                    shown.width()
                );
            }
            assert!(!texts(&rows).join(" ").contains(":tada:"));
        }
        // Drawn, 40 emoji with their spaces take fewer rows than the written text would.
        let drawn = rows_with(&m, 40, MessageLayout::TwoLine, &HashMap::new(), None).len();
        let mut plain = m.clone();
        plain.kind = MessageKind::System;
        let written = rows_with(&plain, 40, MessageLayout::TwoLine, &HashMap::new(), None).len();
        assert!(drawn < written, "{drawn} rows drawn, {written} written");
    }

    #[test]
    fn the_row_model_counts_the_drawn_rows() {
        let format = TimeFormat::default();
        let theme = Theme::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        let m = msg("alice", &vec![":tada:"; 40].join(" "));
        assert_eq!(message_rows(&m, 40, &ctx), render_rows(&m, 40, &ctx).len());
        assert_eq!(
            block_rows(&m, None, false, 40, &ctx),
            message_rows(&m, 40, &ctx) + 1
        );
    }

    #[test]
    fn hostile_text_is_still_sanitized_after_the_substitution() {
        let m = msg("alice", "bad \u{1b}[31m :tada: \u{7}x");
        let rows = rows_with(&m, 60, MessageLayout::TwoLine, &HashMap::new(), None);
        let all = texts(&rows).join("\n");
        assert!(all.contains('🎉'));
        assert!(!all.chars().any(|c| c.is_control() && c != '\n'), "{all:?}");
    }

    #[test]
    fn placement_characters_in_a_username_or_a_reaction_name_are_removed() {
        let cell = "\u{10EEEE}\u{305}\u{30d}\u{10FFF0}\u{108000}";
        let mut m = reacted("x", vec![reaction(&format!("na{cell}me"), &["a"])]);
        m.author = format!("al{cell}ice");
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let rows = rows_with(&m, 60, layout, &HashMap::new(), None);
            let all = texts(&rows).join("\n");
            assert!(
                !all.chars().any(|c| (c as u32) >= 0x10_8000),
                "{layout:?}: {all:?}"
            );
            assert!(all.contains("alice"), "{layout:?}: {all:?}");
            assert!(all.contains(":name:"), "{layout:?}: {all:?}");
        }
    }

    #[test]
    fn a_reaction_named_with_a_name_the_server_uses_draws_as_its_emoji() {
        let m = reacted("x", vec![reaction("flag_af", &["a", "b"])]);
        let rows = rows_with(&m, 40, MessageLayout::TwoLine, &HashMap::new(), None);
        assert_eq!(text(&rows[2]), "  🇦🇫 2");
        assert!(!texts(&rows).join("\n").contains("flag_af"));
    }

    #[test]
    fn a_deleted_message_shows_no_reaction_row() {
        let mut m = reacted("x", vec![reaction("+1", &["a"])]);
        m.kind = MessageKind::Deleted;
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let rows = rows_with(&m, 40, layout, &HashMap::new(), None);
            assert_eq!(rows.len(), 1, "{:?}", texts(&rows));
        }
    }

    #[test]
    fn block_rows_counts_the_reaction_rows() {
        let format = TimeFormat::default();
        let theme = Theme::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        let plain = msg("alice", "hello");
        let m = reacted(
            "hello",
            vec![reaction("+1", &["a"]), reaction("tada", &["b"])],
        );
        assert_eq!(
            block_rows(&m, None, false, 60, &ctx),
            block_rows(&plain, None, false, 60, &ctx) + 1
        );
        assert_eq!(
            block_rows(&m, None, false, 60, &ctx),
            message_rows(&m, 60, &ctx) + 1
        );
    }

    // --- message-author-presence: the dot before the author ---

    fn ctx_with<'a>(
        format: &'a TimeFormat,
        theme: &'a Theme,
        presence: &'a crate::app::presence::Presence,
        layout: MessageLayout,
    ) -> RowCtx<'a> {
        RowCtx {
            layout,
            author_col: 5,
            time_col: 5,
            time_format: format,
            zone: Zone::Utc,
            theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence,
            author_presence: true,
            own_id: None,
        }
    }

    fn with_presence(
        m: &Message,
        width: u16,
        layout: MessageLayout,
        theme: &Theme,
        presence: &crate::app::presence::Presence,
    ) -> Vec<Line<'static>> {
        let format = TimeFormat::default();
        let ctx = RowCtx {
            layout,
            author_col: solo(m),
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence,
            author_presence: true,
            own_id: None,
        };
        render_rows(m, width, &ctx)
    }

    fn dot_rows(m: &Message, layout: MessageLayout, status: Option<Status>) -> Vec<Line<'static>> {
        let presence = match status {
            Some(status) => crate::app::presence::Presence::with(&[("alice", status)], false),
            None => crate::app::presence::Presence::default(),
        };
        with_presence(m, 60, layout, &Theme::default(), &presence)
    }

    use crate::data::Status;

    #[test]
    fn a_known_status_draws_its_dot_after_the_author_in_the_compact_layout() {
        let theme = Theme::default();
        for (status, dot) in [
            (Status::Online, "\u{25cf}"),
            (Status::Away, "\u{25cf}"),
            (Status::Busy, "\u{25cf}"),
            (Status::Offline, "\u{25cb}"),
        ] {
            let rows = dot_rows(&msg("alice", "hi"), MessageLayout::Compact, Some(status));
            assert_eq!(text(&rows[0]), format!("00:00 alice {dot} hi"));
            // time, space, author, pad, dot, padding of the cell.
            assert_eq!(rows[0].spans[4].content, dot);
            assert_eq!(rows[0].spans[4].style, theme.presence_style(status));
        }
    }

    #[test]
    fn dots_line_up_whatever_the_length_of_the_author() {
        let presence = crate::app::presence::Presence::with(
            &[("alice", Status::Online), ("bo", Status::Busy)],
            false,
        );
        let theme = Theme::default();
        let format = TimeFormat::default();
        let msgs = [msg("alice", "hi"), msg("bo", "hi")];
        let col = author_column(&msgs);
        let at = |m: &Message| {
            let ctx = RowCtx {
                author_col: col,
                ..ctx_with(&format, &theme, &presence, MessageLayout::Compact)
            };
            let row = text(&render_rows(m, 60, &ctx)[0]);
            (
                row.find('\u{25cf}').expect("dot"),
                row.find("hi").expect("body"),
            )
        };
        assert_eq!(at(&msgs[0]), at(&msgs[1]));
    }

    #[test]
    fn a_known_status_draws_its_dot_after_the_author_in_the_two_line_header() {
        let rows = dot_rows(
            &msg("alice", "hi"),
            MessageLayout::TwoLine,
            Some(Status::Busy),
        );
        let header = text(&rows[0]);
        assert!(header.starts_with("alice \u{25cf} "), "{header:?}");
        assert!(header.ends_with("00:00"), "{header:?}");
        assert_eq!(
            rows[0].spans[2].style,
            Theme::default().presence_style(Status::Busy)
        );
        assert_eq!(text(&rows[1]), "  hi");
    }

    #[test]
    fn an_unknown_status_keeps_every_text_in_place_in_both_layouts() {
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let known = texts(&dot_rows(&msg("alice", "hi"), layout, Some(Status::Online)));
            let unknown = texts(&dot_rows(&msg("alice", "hi"), layout, None));
            assert_eq!(known.len(), unknown.len());
            for (a, b) in known.iter().zip(&unknown) {
                assert_eq!(a.replace(['\u{25cf}', '\u{25cb}'], " "), *b, "{layout:?}");
                assert_eq!(a.width(), b.width(), "{layout:?}");
            }
        }
    }

    #[test]
    fn a_dot_never_changes_a_width_or_a_row_count() {
        let body = "the quick brown fox jumps over the lazy dog and keeps on running far away";
        let m = msg("alice", body);
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let a = dot_rows(&m, layout, None);
            let b = dot_rows(&m, layout, Some(Status::Away));
            assert_eq!(a.len(), b.len());
            for (x, y) in a.iter().zip(&b) {
                assert_eq!(text(x).width(), text(y).width());
            }
        }
    }

    #[test]
    fn turning_author_presence_off_gives_exactly_the_old_rows() {
        let presence = crate::app::presence::Presence::with(&[("alice", Status::Online)], true);
        let theme = Theme::default();
        let format = TimeFormat::default();
        let body = "the quick brown fox jumps over the lazy dog and keeps on running far away";
        for layout in [MessageLayout::Compact, MessageLayout::TwoLine] {
            let m = msg("alice", body);
            let off = RowCtx {
                author_presence: false,
                author_col: solo(&m),
                ..ctx_with(&format, &theme, &presence, layout)
            };
            let none = RowCtx {
                presence: &crate::app::presence::Presence::default(),
                ..off
            };
            assert_eq!(
                texts(&render_rows(&m, 40, &off)),
                texts(&render_rows(&m, 40, &none)),
                "{layout:?}"
            );
            assert!(
                !texts(&render_rows(&m, 40, &off))
                    .join("")
                    .contains('\u{25cf}')
            );
            assert_eq!(body_width(&m, 40, &off), body_width(&m, 40, &none));
        }
        // The compact prefix is the old one: time, space, author column, two spaces.
        let m = msg("alice", "hi");
        let off = RowCtx {
            author_presence: false,
            author_col: solo(&m),
            ..ctx_with(&format, &theme, &presence, MessageLayout::Compact)
        };
        assert_eq!(text(&render_rows(&m, 60, &off)[0]), "00:00 alice  hi");
    }

    #[test]
    fn only_a_normal_confirmed_message_with_a_real_author_shows_a_dot() {
        let theme = Theme::default();
        let presence = crate::app::presence::Presence::with(
            &[
                ("alice", Status::Online),
                (crate::api::map::UNKNOWN_AUTHOR, Status::Online),
            ],
            true,
        );
        let first_row =
            |m: &Message| text(&with_presence(m, 60, MessageLayout::Compact, &theme, &presence)[0]);
        assert!(first_row(&msg("alice", "hi")).contains('\u{25cf}'));
        let system = Message {
            kind: MessageKind::System,
            ..msg("alice", "joined")
        };
        assert!(!first_row(&system).contains('\u{25cf}'));
        assert!(!first_row(&deleted("alice")).contains('\u{25cf}'));
        for state in [
            crate::data::SendState::Sending,
            crate::data::SendState::Failed,
            crate::data::SendState::Unconfirmed,
        ] {
            let m = Message {
                send: state,
                ..msg("alice", "hi")
            };
            assert!(!first_row(&m).contains('\u{25cf}'), "{state:?}");
        }
        assert!(!first_row(&msg(crate::api::map::UNKNOWN_AUTHOR, "hi")).contains('\u{25cf}'));
    }

    #[test]
    fn a_user_missing_from_a_complete_list_is_offline_and_from_an_incomplete_one_unknown() {
        let theme = Theme::default();
        let m = msg("alice", "hi");
        let complete = crate::app::presence::Presence::with(&[], true);
        let rows = with_presence(&m, 60, MessageLayout::Compact, &theme, &complete);
        assert!(text(&rows[0]).contains('\u{25cb}'));
        let partial = crate::app::presence::Presence::with(&[], false);
        let rows = with_presence(&m, 60, MessageLayout::Compact, &theme, &partial);
        assert!(!text(&rows[0]).contains('\u{25cb}'));
    }

    #[test]
    fn the_dot_column_goes_with_the_author_in_a_narrow_compact_pane() {
        let m = msg("alice", "the quick brown fox");
        let rows = dot_rows(&m, MessageLayout::Compact, Some(Status::Online));
        assert!(text(&rows[0]).contains('\u{25cf}'));
        // Width 18: 5 + 1 + 3 + MIN_BODY(10) leaves no author column, so no dot column.
        let narrow = with_presence(
            &m,
            18,
            MessageLayout::Compact,
            &Theme::default(),
            &crate::app::presence::Presence::with(&[("alice", Status::Online)], false),
        );
        assert!(!text(&narrow[0]).contains('\u{25cf}'));
        assert!(narrow[0].width() <= 18);
    }

    #[test]
    fn body_width_is_what_the_rows_are_wrapped_to_with_a_wide_marker() {
        let mut theme = Theme::default();
        theme.markers.presence = "[on]".to_string();
        let body = "the quick brown fox jumps over the lazy dog and keeps on running";
        let m = msg("alice", body);
        let presence = crate::app::presence::Presence::with(&[("alice", Status::Online)], false);
        let format = TimeFormat::default();
        let ctx = RowCtx {
            layout: MessageLayout::Compact,
            author_col: solo(&m),
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &presence,
            author_presence: true,
            own_id: None,
        };
        let rows = render_rows(&m, 40, &ctx);
        // 5 (time) + 1 + 5 (author) + 1 + 5 (the dot cell) = 17 before the body.
        assert_eq!(body_width(&m, 40, &ctx), 40 - 17);
        for row in &rows {
            assert!(text(row).width() <= 40, "{:?}", text(row));
        }
        assert!(
            text(&rows[0]).starts_with("00:00 alice [on] the quick"),
            "{:?}",
            text(&rows[0])
        );
    }
}

#[cfg(test)]
mod grouping_tests {
    use super::*;
    use crate::config::Theme;
    use crate::data::RoomId;

    /// 2026-01-01 12:00:00 UTC, so a few minutes either side stay on one day.
    const NOON: i64 = 1_767_268_800;

    fn msg(id: &str, author: &str, ts: i64) -> Message {
        Message {
            id: id.to_string(),
            room_id: RoomId("general".to_string()),
            author: author.to_string(),
            ts,
            body: format!("body {id}"),
            kind: MessageKind::Normal,
            send: SendState::Sent,
            edited: false,
            plain_text: true,
            reactions: Vec::new(),
            tmid: None,
            tshow: false,
            tcount: 0,
            tlm: None,
            followers: None,
            refs: None,
            quote: None,
            previews: Vec::new(),
            blocks: Vec::new(),
            attachments: Vec::new(),
        }
    }

    fn with<R>(grouping: Option<u32>, unread: Option<&str>, f: impl FnOnce(&RowCtx) -> R) -> R {
        let theme = Theme::default();
        let format = TimeFormat::default();
        let ctx = RowCtx {
            layout: MessageLayout::TwoLine,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &crate::ui::emoji::NO_ALIASES,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            unread_before: unread,
            unread_threads: None,
            in_thread: false,
            grouping,
            link_preview: crate::config::settings::LinkPreviewMode::default(),
            presence: &crate::app::presence::Presence::default(),
            author_presence: false,
            own_id: None,
        };
        f(&ctx)
    }

    fn continues_with(m: &Message, prev: &Message) -> bool {
        with(Some(300), None, |ctx| {
            continues(m, Some(prev), Some(prev), ctx)
        })
    }

    #[test]
    fn same_author_within_the_gap_continues() {
        let a = msg("a", "bob", NOON);
        assert!(continues_with(&msg("b", "bob", NOON + 300), &a));
        assert!(!continues_with(&msg("b", "bob", NOON + 301), &a));
        // A message earlier than the one before it never continues it.
        assert!(!continues_with(&msg("b", "bob", NOON - 1), &a));
    }

    #[test]
    fn the_first_message_never_continues() {
        with(Some(300), None, |ctx| {
            assert!(!continues(&msg("a", "bob", NOON), None, None, ctx));
        });
    }

    #[test]
    fn a_group_is_measured_from_its_first_message() {
        // One message every 100 s, gap 300: 0, 100, 200 and 300 share a header; 400 is more
        // than 300 s after the first, so it starts a new group, which 500, 600 and 700 join.
        let msgs: Vec<Message> = (0..8)
            .map(|i| msg(&i.to_string(), "bob", NOON + i * 100))
            .collect();
        let flags = with(Some(300), None, |ctx| continuation_flags(&msgs, ctx));
        assert_eq!(flags, [false, true, true, true, false, true, true, true]);
    }

    #[test]
    fn another_author_breaks_it_and_the_next_one_has_a_header() {
        let a = msg("a", "bob", NOON);
        let b = msg("b", "alice", NOON + 10);
        let c = msg("c", "bob", NOON + 20);
        assert!(!continues_with(&b, &a));
        assert!(!continues_with(&c, &b));
    }

    #[test]
    fn a_day_change_breaks_it() {
        let a = msg("a", "bob", 86_400 * 100 - 10);
        let b = msg("b", "bob", 86_400 * 100 + 10);
        assert!(!continues_with(&b, &a));
    }

    #[test]
    fn the_unread_divider_breaks_it() {
        let a = msg("a", "bob", NOON);
        let b = msg("b", "bob", NOON + 10);
        assert!(with(Some(300), None, |ctx| continues(
            &b,
            Some(&a),
            Some(&a),
            ctx
        )));
        assert!(!with(Some(300), Some("b"), |ctx| continues(
            &b,
            Some(&a),
            Some(&a),
            ctx
        )));
    }

    #[test]
    fn system_deleted_and_unsent_messages_never_group() {
        let a = msg("a", "bob", NOON);
        for kind in [MessageKind::System, MessageKind::Deleted] {
            let odd = Message {
                kind,
                ..msg("b", "bob", NOON + 10)
            };
            assert!(!continues_with(&odd, &a), "{kind:?} after");
            assert!(
                !continues_with(&msg("c", "bob", NOON + 20), &odd),
                "{kind:?} before"
            );
        }
        let unsent = Message {
            send: SendState::Sending,
            ..msg("b", "bob", NOON + 10)
        };
        assert!(!continues_with(&unsent, &a));
        assert!(!continues_with(&msg("c", "bob", NOON + 20), &unsent));
    }

    #[test]
    fn another_thread_breaks_it() {
        let a = msg("a", "bob", NOON);
        let reply = Message {
            tmid: Some("p".to_string()),
            ..msg("b", "bob", NOON + 10)
        };
        assert!(!continues_with(&reply, &a));
        let reply2 = Message {
            tmid: Some("p".to_string()),
            ..msg("c", "bob", NOON + 20)
        };
        assert!(continues_with(&reply2, &reply));
        let other = Message {
            tmid: Some("q".to_string()),
            ..msg("d", "bob", NOON + 30)
        };
        assert!(!continues_with(&other, &reply2));
    }

    #[test]
    fn a_thread_marker_row_on_the_previous_message_breaks_it() {
        let parent = Message {
            tcount: 2,
            ..msg("a", "bob", NOON)
        };
        assert!(!continues_with(&msg("b", "bob", NOON + 10), &parent));
    }

    #[test]
    fn zero_and_none_turn_it_off() {
        let a = msg("a", "bob", NOON);
        let b = msg("b", "bob", NOON + 1);
        assert!(!with(None, None, |ctx| continues(
            &b,
            Some(&a),
            Some(&a),
            ctx
        )));
    }

    #[test]
    fn a_grouped_message_drops_only_its_header_row() {
        let a = msg("a", "bob", NOON);
        let b = msg("b", "bob", NOON + 10);
        with(Some(300), None, |ctx| {
            let (_, lines) = block_lines(&b, Some(&a), true, 40, ctx);
            let full = render_rows(&b, 40, ctx);
            assert_eq!(lines.len(), full.len() - 1);
            assert_eq!(lines[0], full[1]);
            assert_eq!(block_rows(&b, Some(&a), true, 40, ctx), lines.len());
        });
    }

    #[test]
    fn dividers_are_counted_and_stay_out_of_the_cursor_rows() {
        let a = msg("a", "bob", NOON);
        with(Some(300), Some("a"), |ctx| {
            let (dividers, lines) = block_lines(&a, None, false, 40, ctx);
            assert_eq!(dividers, 2);
            assert_eq!(lines.len(), 2 + render_rows(&a, 40, ctx).len());
        });
    }

    #[test]
    fn the_compact_layout_never_groups_through_a_context_with_none() {
        // pane_row_ctx leaves `grouping` None for compact; with it None nothing is dropped.
        let a = msg("a", "bob", NOON);
        let b = msg("b", "bob", NOON + 1);
        with(None, None, |ctx| {
            assert_eq!(
                block_rows(&b, Some(&a), false, 40, ctx),
                render_rows(&b, 40, ctx).len()
            );
        });
    }
}
