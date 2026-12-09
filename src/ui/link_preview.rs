//! Link previews (`link-preview`): the title and description the server fetched for the links of a
//! message, drawn under its text.
//!
//! Nothing here fetches anything: a preview is built from what the server put in the message, and
//! the page text is untrusted, so every part is sanitized and cut before it is drawn. The host shown
//! is read from the link itself, never from the page, so a page cannot pass as another site.
//!
//! Pure: no I/O and no `Frame`. `rows` is called by `wrap::body_rows`, so the rows count for
//! scrolling and the cursor like every other row of a message.

use crate::config::settings::LinkPreviewMode;
use crate::data::{LinkPreview, Message, MessageKind};
use crate::ui::links;
use crate::ui::sanitize::sanitize_line;
use crate::ui::wrap::{MIN_BODY, RowCtx, wrap_body};
use ratatui::style::Modifier;
use ratatui::text::Span;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Most previews drawn for one message; the rest are counted in a `+N more` row.
pub const MAX_SHOWN: usize = 3;
/// Most rows of description in a normal card.
const DESCRIPTION_ROWS: usize = 3;
const ELLIPSIS: char = '\u{2026}';

/// The host of an `http` or `https` link, read from the link itself: what follows `scheme://` up to
/// the path, without any `user@` part (`https://good.example@evil.example/` goes to `evil.example`),
/// with the port when there is one. `None` for any other scheme or an empty host.
pub fn host_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    (!host.is_empty()).then(|| sanitize_line(host).into_owned())
}

/// The previews to draw for `msg`, in the order of its links as `gx` lists them, and how many more
/// there are than `MAX_SHOWN`. A link that cannot be opened, one with no preview, a system message
/// and a deleted one have none.
pub fn selected(msg: &Message) -> (Vec<(&LinkPreview, String)>, usize) {
    if msg.kind != MessageKind::Normal || msg.previews.is_empty() {
        return (Vec::new(), 0);
    }
    let mut all: Vec<(&LinkPreview, String)> = links::of_message(&msg.body)
        .into_iter()
        .filter_map(|link| {
            let preview = msg.previews.iter().find(|p| p.url == link.url)?;
            let host = host_of(&link.url)?;
            Some((preview, host))
        })
        .collect();
    let more = all.len().saturating_sub(MAX_SHOWN);
    all.truncate(MAX_SHOWN);
    (all, more)
}

/// `s` cut to at most `width` columns, with an ellipsis where it was cut.
fn cut(s: &str, width: usize) -> String {
    if s.width() <= width {
        return s.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = c.width().unwrap_or(0);
        if used + w + 1 > width {
            break;
        }
        out.push(c);
        used += w;
    }
    out.push(ELLIPSIS);
    out
}

/// The preview rows of `msg` at `width` columns, as spans without any prefix: none when previews are
/// off or the message has none to show.
pub fn rows(msg: &Message, width: usize, ctx: &RowCtx) -> Vec<Vec<Span<'static>>> {
    if ctx.link_preview == LinkPreviewMode::Off {
        return Vec::new();
    }
    let (shown, more) = selected(msg);
    if shown.is_empty() {
        return Vec::new();
    }
    let style = ctx.theme.messages_link_preview;
    let mut rows: Vec<Vec<Span<'static>>> = Vec::new();
    for (preview, host) in &shown {
        let title = preview
            .title
            .as_deref()
            .map(|t| sanitize_line(t).trim().to_string())
            .filter(|t| !t.is_empty());
        match ctx.link_preview {
            LinkPreviewMode::Off => {}
            LinkPreviewMode::Compact => {
                let text = match &title {
                    Some(title) => format!("> {title} - {host}"),
                    None => format!("> {host}"),
                };
                rows.push(vec![Span::styled(cut(&text, width), style)]);
            }
            LinkPreviewMode::Normal => {
                let gutter = format!("{} ", sanitize_line(&ctx.theme.markers.quote));
                let inner = width.saturating_sub(gutter.width()).max(MIN_BODY);
                let row = |text: String, bold: bool| {
                    let text_style = if bold {
                        style.add_modifier(Modifier::BOLD)
                    } else {
                        style
                    };
                    vec![
                        Span::styled(gutter.clone(), ctx.theme.messages_quote),
                        Span::styled(text, text_style),
                    ]
                };
                if let Some(title) = &title {
                    rows.push(row(cut(title, inner), true));
                }
                rows.push(row(cut(host, inner), false));
                let description = preview
                    .description
                    .as_deref()
                    .map(|d| sanitize_line(d).trim().to_string())
                    .filter(|d| !d.is_empty());
                if let Some(description) = description {
                    let mut lines = wrap_body(&description, inner);
                    if lines.len() > DESCRIPTION_ROWS {
                        lines.truncate(DESCRIPTION_ROWS);
                        if let Some(last) = lines.last_mut() {
                            *last = cut(&format!("{last}{ELLIPSIS}"), inner);
                            // `cut` keeps a string that already fits; make sure the mark is there.
                            if !last.ends_with(ELLIPSIS) {
                                last.push(ELLIPSIS);
                            }
                        }
                    }
                    rows.extend(lines.into_iter().map(|l| row(l, false)));
                }
            }
        }
    }
    if more > 0 {
        rows.push(vec![Span::styled(format!("+{more} more"), style)]);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{LinkPreview, MessageKind};

    fn preview(url: &str, title: Option<&str>, description: Option<&str>) -> LinkPreview {
        LinkPreview {
            url: url.to_string(),
            title: title.map(str::to_string),
            description: description.map(str::to_string),
        }
    }

    fn message(body: &str, previews: Vec<LinkPreview>) -> Message {
        let mut m = crate::test_util::sample_message("m1");
        m.body = body.to_string();
        m.previews = previews;
        m
    }

    fn text_of(rows: &[Vec<Span<'static>>]) -> Vec<String> {
        rows.iter()
            .map(|r| r.iter().map(|s| s.content.as_ref()).collect())
            .collect()
    }

    fn drawn(msg: &Message, width: usize, mode: LinkPreviewMode) -> Vec<String> {
        let theme = crate::config::Theme::default();
        let format = crate::config::settings::TimeFormat::default();
        let aliases = std::collections::HashMap::new();
        let ctx = RowCtx {
            layout: crate::ui::wrap::MessageLayout::TwoLine,
            author_col: 5,
            time_col: 5,
            time_format: &format,
            zone: crate::ui::timefmt::Zone::Utc,
            theme: &theme,
            search: None,
            aliases: &aliases,
            emoji: crate::app::emoji::EmojiView::none(),
            attach: crate::ui::attachment::AttachView::none(),
            own_user: None,
            own_id: None,
            unread_before: None,
            unread_threads: None,
            in_thread: false,
            grouping: None,
            link_preview: mode,
            presence: &crate::app::presence::Presence::default(),
            author_presence: true,
        };
        text_of(&rows(msg, width, &ctx))
    }

    #[test]
    fn the_host_comes_from_the_link_alone() {
        assert_eq!(
            host_of("https://example.com/a?b#c").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            host_of("HTTP://Example.com:8080/x").as_deref(),
            Some("Example.com:8080")
        );
        assert_eq!(
            host_of("https://github.com@evil.example/login").as_deref(),
            Some("evil.example"),
            "a user part is not the host"
        );
        assert_eq!(host_of("mailto:a@example.com"), None);
        assert_eq!(host_of("https:///path"), None);
        assert_eq!(host_of("javascript:alert(1)"), None);
    }

    #[test]
    fn previews_follow_the_order_of_the_links() {
        let m = message(
            "see https://b.example/2 and https://a.example/1",
            vec![
                preview("https://a.example/1", Some("A"), None),
                preview("https://b.example/2", Some("B"), None),
            ],
        );
        let (shown, more) = selected(&m);
        let hosts: Vec<&str> = shown.iter().map(|(_, h)| h.as_str()).collect();
        assert_eq!(hosts, ["b.example", "a.example"]);
        assert_eq!(more, 0);
    }

    #[test]
    fn a_link_twice_has_one_preview() {
        let m = message(
            "https://a.example/1 and again https://a.example/1",
            vec![preview("https://a.example/1", Some("A"), None)],
        );
        assert_eq!(selected(&m).0.len(), 1);
    }

    #[test]
    fn a_link_that_cannot_be_opened_has_no_preview() {
        let m = message(
            "[x](javascript:alert(1)) [y](file:///etc/passwd)",
            vec![
                preview("javascript:alert(1)", Some("T"), None),
                preview("file:///etc/passwd", Some("T"), None),
            ],
        );
        assert!(selected(&m).0.is_empty());
    }

    #[test]
    fn a_link_without_metadata_has_no_preview() {
        let m = message(
            "https://a.example https://b.example",
            vec![preview("https://b.example", Some("B"), None)],
        );
        let (shown, _) = selected(&m);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].1, "b.example");
    }

    #[test]
    fn a_preview_of_a_link_the_text_no_longer_holds_is_not_drawn() {
        let m = message(
            "the link was removed",
            vec![preview("https://a.example", Some("A"), None)],
        );
        assert!(selected(&m).0.is_empty());
    }

    #[test]
    fn a_system_or_deleted_message_has_none() {
        for kind in [MessageKind::System, MessageKind::Deleted] {
            let mut m = message(
                "https://a.example",
                vec![preview("https://a.example", Some("A"), None)],
            );
            m.kind = kind;
            assert!(selected(&m).0.is_empty());
        }
    }

    #[test]
    fn only_three_are_shown_and_the_rest_counted() {
        let urls: Vec<String> = (0..5).map(|i| format!("https://h{i}.example/")).collect();
        let m = message(
            &urls.join(" "),
            urls.iter().map(|u| preview(u, Some("T"), None)).collect(),
        );
        let (shown, more) = selected(&m);
        assert_eq!(shown.len(), 3);
        assert_eq!(more, 2);
        let lines = drawn(&m, 80, LinkPreviewMode::Compact);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[3], "+2 more");
    }

    #[test]
    fn compact_is_one_line_with_title_and_host() {
        let m = message(
            "https://example.com/post/1",
            vec![preview(
                "https://example.com/post/1",
                Some("Example Post"),
                Some("d"),
            )],
        );
        assert_eq!(
            drawn(&m, 80, LinkPreviewMode::Compact),
            ["> Example Post - example.com"]
        );
    }

    #[test]
    fn compact_without_a_title_shows_the_host() {
        let m = message(
            "https://example.com/p",
            vec![preview(
                "https://example.com/p",
                None,
                Some("only a description"),
            )],
        );
        assert_eq!(drawn(&m, 80, LinkPreviewMode::Compact), ["> example.com"]);
    }

    #[test]
    fn compact_is_cut_to_the_width_and_never_wraps() {
        let m = message(
            "https://example.com/p",
            vec![preview(
                "https://example.com/p",
                Some("A very long title that does not fit"),
                None,
            )],
        );
        let lines = drawn(&m, 20, LinkPreviewMode::Compact);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].width() <= 20, "{:?}", lines[0]);
        assert!(lines[0].ends_with(ELLIPSIS), "{:?}", lines[0]);
    }

    #[test]
    fn wide_characters_are_cut_by_columns() {
        let m = message(
            "https://example.com/p",
            vec![preview(
                "https://example.com/p",
                Some(&"\u{6f22}".repeat(30)),
                None,
            )],
        );
        for width in [10, 11, 21] {
            let lines = drawn(&m, width, LinkPreviewMode::Compact);
            assert!(lines[0].width() <= width, "{width}: {:?}", lines[0]);
        }
    }

    #[test]
    fn a_hostile_title_reaches_the_screen_clean() {
        let m = message(
            "https://example.com/p",
            vec![preview(
                "https://example.com/p",
                Some("ev\u{1b}[31mil \u{202e}title\nsecond"),
                Some("d\u{1b}]0;x\u{7}esc\u{202e}"),
            )],
        );
        for mode in [LinkPreviewMode::Compact, LinkPreviewMode::Normal] {
            for line in drawn(&m, 80, mode) {
                assert!(
                    !line.chars().any(|c| c.is_control() || c == '\u{202e}'),
                    "{line:?}"
                );
            }
        }
    }

    #[test]
    fn the_host_is_not_what_the_page_claims() {
        let m = message(
            "https://evil.example/login",
            vec![preview(
                "https://evil.example/login",
                Some("github.com"),
                None,
            )],
        );
        assert_eq!(
            drawn(&m, 80, LinkPreviewMode::Compact),
            ["> github.com - evil.example"]
        );
    }

    #[test]
    fn normal_is_a_card_with_title_host_and_description() {
        let m = message(
            "https://example.com/p",
            vec![preview(
                "https://example.com/p",
                Some("Title"),
                Some("A description of the page."),
            )],
        );
        let lines = drawn(&m, 80, LinkPreviewMode::Normal);
        assert_eq!(
            lines,
            [
                "\u{2502} Title",
                "\u{2502} example.com",
                "\u{2502} A description of the page."
            ]
        );
    }

    #[test]
    fn normal_leaves_out_what_the_server_did_not_send() {
        let m = message(
            "https://example.com/p",
            vec![preview("https://example.com/p", Some("Title"), None)],
        );
        assert_eq!(
            drawn(&m, 80, LinkPreviewMode::Normal),
            ["\u{2502} Title", "\u{2502} example.com"]
        );
        let m = message(
            "https://example.com/p",
            vec![preview("https://example.com/p", None, Some("Just text"))],
        );
        assert_eq!(
            drawn(&m, 80, LinkPreviewMode::Normal),
            ["\u{2502} example.com", "\u{2502} Just text"]
        );
    }

    #[test]
    fn a_long_description_is_cut_at_three_rows() {
        let words = vec!["word"; 200].join(" ");
        let m = message(
            "https://example.com/p",
            vec![preview("https://example.com/p", Some("T"), Some(&words))],
        );
        let lines = drawn(&m, 30, LinkPreviewMode::Normal);
        // title, host, then 3 rows of description
        assert_eq!(lines.len(), 5, "{lines:?}");
        assert!(lines[4].ends_with(ELLIPSIS), "{:?}", lines[4]);
        assert!(lines.iter().all(|l| l.width() <= 30), "{lines:?}");
    }

    #[test]
    fn off_draws_nothing() {
        let m = message(
            "https://example.com/p",
            vec![preview("https://example.com/p", Some("T"), None)],
        );
        assert!(drawn(&m, 80, LinkPreviewMode::Off).is_empty());
    }
}
