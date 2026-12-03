//! The room info banner: the topic, announcement and description of the open room, drawn at the top
//! of the message pane's inner area (`app::room_info` owns the toggle).
//!
//! `banner` is the one function both the renderer and the scroll math (`app::messages::viewport`)
//! call, so the rows the banner takes are the rows the history loses and the two never disagree. The
//! texts are untrusted: they are sanitized here and drawn as plain text, never as Markdown.

use crate::app::App;
use crate::config::Theme;
use crate::data::RoomInfo;
use crate::ui::sanitize::sanitize_line;
use crate::ui::wrap::{fit_author, wrap_body};
use ratatui::text::{Line, Span};

/// The most rows the banner takes, its separator included.
pub const MAX_ROWS: u16 = 5;

/// Rows of history the banner leaves alone: on a pane shorter than this plus a banner of one text
/// row and its separator, the banner shrinks and, in the end, is not drawn.
pub const MIN_HISTORY_ROWS: u16 = 4;

/// The labelled texts of `info`, in banner order, without the ones that are empty.
fn entries(info: &RoomInfo) -> Vec<(&'static str, String)> {
    [
        ("Topic", &info.topic),
        ("Announcement", &info.announcement),
        ("Description", &info.description),
    ]
    .into_iter()
    .filter_map(|(label, text)| {
        let text = sanitize_line(text);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        (!text.is_empty()).then_some((label, text))
    })
    .collect()
}

/// The rows of the banner for `info` at `width` columns, at most `max_rows` of them: wrapped labelled
/// texts, cut with `…` when they do not fit, then one separator row. Empty when `info` holds nothing
/// or `max_rows` leaves no room for a text row and the separator.
pub fn banner_lines(
    info: &RoomInfo,
    width: u16,
    max_rows: u16,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let max_text = usize::from(max_rows.min(MAX_ROWS).saturating_sub(1));
    let entries = entries(info);
    if entries.is_empty() || max_text == 0 || width == 0 {
        return Vec::new();
    }
    let width = usize::from(width);
    // (row, label prefix when the row starts an entry)
    let mut rows: Vec<(String, Option<String>)> = Vec::new();
    for (label, text) in &entries {
        let prefix = format!("{label}: ");
        let wrapped = wrap_body(&format!("{prefix}{text}"), width);
        for (i, row) in wrapped.into_iter().enumerate() {
            let starts = (i == 0 && row.starts_with(&prefix)).then(|| prefix.clone());
            rows.push((row, starts));
        }
    }
    if rows.len() > max_text {
        rows.truncate(max_text);
        if let Some((last, _)) = rows.last_mut() {
            *last = fit_author(&format!("{last}\u{2026}"), width).into_owned();
        }
    }
    let mut lines: Vec<Line<'static>> = rows
        .into_iter()
        .map(|(row, prefix)| match prefix {
            Some(prefix) if row.starts_with(&prefix) => {
                let rest = row[prefix.len()..].to_string();
                Line::from(vec![
                    Span::styled(prefix, theme.messages_notice),
                    Span::raw(rest),
                ])
            }
            _ => Line::from(Span::raw(row)),
        })
        .collect();
    lines.push(Line::from(Span::styled(
        "\u{2500}".repeat(width),
        theme.messages_time,
    )));
    lines
}

/// The banner of the open room for a messages pane whose inner area is `width` by `height`: empty
/// while the banner is off, with no room open, or when the room has nothing to show.
pub fn banner(app: &App, width: u16, height: u16) -> Vec<Line<'static>> {
    if !app.room_info_shown {
        return Vec::new();
    }
    let Some(room) = app.current_room.as_ref() else {
        return Vec::new();
    };
    let Some(room) = app.rooms.iter().find(|r| &r.id == room) else {
        return Vec::new();
    };
    let max_rows = height.saturating_sub(MIN_HISTORY_ROWS);
    banner_lines(&room.info, width, max_rows, &app.theme)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> Theme {
        Theme::default()
    }

    fn info(topic: &str, description: &str, announcement: &str) -> RoomInfo {
        RoomInfo {
            topic: topic.to_string(),
            description: description.to_string(),
            announcement: announcement.to_string(),
        }
    }

    fn texts(lines: &[Line<'_>]) -> Vec<String> {
        lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
            .collect()
    }

    fn rule(width: usize) -> String {
        "\u{2500}".repeat(width)
    }

    #[test]
    fn topic_alone() {
        let lines = banner_lines(&info("hello", "", ""), 40, 5, &theme());
        assert_eq!(texts(&lines), ["Topic: hello".to_string(), rule(40)]);
    }

    #[test]
    fn announcement_alone() {
        let lines = banner_lines(&info("", "", "the news"), 40, 5, &theme());
        assert_eq!(
            texts(&lines),
            ["Announcement: the news".to_string(), rule(40)]
        );
    }

    #[test]
    fn description_alone() {
        let lines = banner_lines(&info("", "what it is", ""), 40, 5, &theme());
        assert_eq!(
            texts(&lines),
            ["Description: what it is".to_string(), rule(40)]
        );
    }

    #[test]
    fn all_three_in_the_order_topic_announcement_description() {
        let lines = banner_lines(&info("t", "d", "a"), 40, 5, &theme());
        assert_eq!(
            texts(&lines),
            [
                "Topic: t".to_string(),
                "Announcement: a".to_string(),
                "Description: d".to_string(),
                rule(40),
            ]
        );
    }

    #[test]
    fn nothing_to_show_draws_nothing() {
        assert!(banner_lines(&RoomInfo::default(), 40, 5, &theme()).is_empty());
        assert!(banner_lines(&info("  ", "\n", ""), 40, 5, &theme()).is_empty());
    }

    #[test]
    fn a_long_announcement_wraps_and_is_cut_with_an_ellipsis_at_five_rows() {
        let long = "word ".repeat(80);
        let lines = banner_lines(&info("", "", &long), 30, 5, &theme());
        let rows = texts(&lines);
        assert_eq!(rows.len(), 5, "four text rows and the separator: {rows:?}");
        assert_eq!(rows[4], rule(30));
        assert!(rows[3].ends_with('\u{2026}'), "{rows:?}");
        assert!(
            rows.iter()
                .all(|r| unicode_width::UnicodeWidthStr::width(r.as_str()) <= 30)
        );
    }

    #[test]
    fn a_text_that_fits_the_rows_has_no_ellipsis() {
        let lines = banner_lines(&info("short", "", ""), 30, 5, &theme());
        assert!(!texts(&lines).iter().any(|r| r.contains('\u{2026}')));
    }

    #[test]
    fn the_cap_is_never_passed() {
        let long = "word ".repeat(200);
        let lines = banner_lines(&info(&long, &long, &long), 20, 99, &theme());
        assert_eq!(lines.len(), usize::from(MAX_ROWS));
    }

    #[test]
    fn fewer_rows_shrink_the_banner_and_none_hide_it() {
        let long = "word ".repeat(80);
        let two = banner_lines(&info("", "", &long), 30, 2, &theme());
        assert_eq!(two.len(), 2);
        assert!(texts(&two)[0].ends_with('\u{2026}'));
        assert!(banner_lines(&info("t", "", ""), 30, 1, &theme()).is_empty());
        assert!(banner_lines(&info("t", "", ""), 30, 0, &theme()).is_empty());
    }

    #[test]
    fn wide_characters_stay_inside_the_width() {
        let lines = banner_lines(&info(&"\u{6f22}".repeat(40), "", ""), 20, 5, &theme());
        for row in texts(&lines) {
            assert!(
                unicode_width::UnicodeWidthStr::width(row.as_str()) <= 20,
                "{row}"
            );
        }
    }

    #[test]
    fn control_and_escape_characters_are_removed() {
        let lines = banner_lines(&info("a\u{1b}[2Jb\u{7}c", "", ""), 40, 5, &theme());
        let rows = texts(&lines);
        assert!(
            !rows[0].contains('\u{1b}') && !rows[0].contains('\u{7}'),
            "{rows:?}"
        );
    }

    #[test]
    fn markdown_stays_literal() {
        let lines = banner_lines(
            &info("", "", "**bold** and :smile: [x](http://y)"),
            60,
            5,
            &theme(),
        );
        assert_eq!(
            texts(&lines)[0],
            "Announcement: **bold** and :smile: [x](http://y)"
        );
    }

    #[test]
    fn line_breaks_become_spaces() {
        let lines = banner_lines(&info("one\ntwo", "", ""), 40, 5, &theme());
        assert_eq!(texts(&lines)[0], "Topic: one two");
    }

    #[test]
    fn the_label_has_its_own_style() {
        let lines = banner_lines(&info("t", "", ""), 40, 5, &theme());
        assert_eq!(lines[0].spans[0].content, "Topic: ");
        assert_eq!(lines[0].spans[0].style, theme().messages_notice);
    }
}
