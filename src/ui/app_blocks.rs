//! The blocks an app attached to a message (`message-app-blocks`): a poll from the Polls app is a
//! question, a rule and, per option, a line with a vote button and lines with the vote bar and the
//! voters. They are drawn under the message, read-only.
//!
//! The text is untrusted, so it is sanitized and wrapped like a message body. A button or menu is
//! only a dim label: nothing here takes a key or sends anything.
//!
//! Pure: no I/O and no `Frame`. `rows` is called by `wrap::body_rows`, so the rows count for
//! scrolling and the cursor like every other row of a message.

use crate::data::{AppBlock, Message, MessageKind};
use crate::ui::markdown;
use crate::ui::sanitize::{sanitize, sanitize_line};
use crate::ui::wrap::{MIN_BODY, RowCtx, highlight_row, wrap_clean};
use ratatui::style::Style;
use ratatui::text::Span;
use unicode_width::UnicodeWidthStr;

/// Most block rows drawn for one message; the rest are counted in a `+N more` row.
pub const MAX_ROWS: usize = 40;
const RULE: char = '\u{2500}';

/// The block rows of `msg` at `width` columns, as spans without any prefix: none for a message with
/// no blocks, a system message or a deleted line. A first section that repeats the message text
/// (a poll's question) is left out.
pub fn rows(msg: &Message, width: usize, ctx: &RowCtx) -> Vec<Vec<Span<'static>>> {
    if msg.kind != MessageKind::Normal || msg.blocks.is_empty() {
        return Vec::new();
    }
    let width = width.max(MIN_BODY);
    let dim = ctx.theme.messages_notice;
    let body = sanitize(&msg.body);
    let mut first_text = true;
    let mut rows: Vec<Vec<Span<'static>>> = Vec::new();
    for block in &msg.blocks {
        match block {
            AppBlock::Rule => rows.push(vec![Span::styled(
                RULE.to_string().repeat(width),
                ctx.theme.messages_quote,
            )]),
            AppBlock::Text {
                text,
                dim: is_dim,
                action,
            } => {
                let clean = sanitize(text);
                let repeats = first_text && !*is_dim && clean.trim() == body.trim();
                first_text = false;
                if repeats {
                    continue;
                }
                if *is_dim && let Some(row) = bar_row(&clean, width, ctx.theme) {
                    rows.push(row);
                    continue;
                }
                let style = if *is_dim { dim } else { Style::default() };
                text_rows(
                    &clean,
                    action.as_ref().map(|a| a.label.as_str()),
                    width,
                    style,
                    dim,
                    ctx.theme,
                    &mut rows,
                );
            }
        }
    }
    if rows.len() > MAX_ROWS {
        let more = rows.len() - MAX_ROWS;
        rows.truncate(MAX_ROWS);
        rows.push(vec![Span::styled(format!("+{more} more"), dim)]);
    }
    rows
}

/// A poll's vote bar as the Polls app writes it: a code span of `\u{2588}` and spaces, then the
/// numbers (`` `\u{2588}\u{2588}   ` 8.11% (3) ``).
struct Bar {
    filled: usize,
    total: usize,
    rest: String,
}

/// `text` as a vote bar, or `None` when it is not one: it must start with a code span holding only
/// `\u{2588}` and spaces (at least one cell), followed by some text.
fn parse_bar(text: &str) -> Option<Bar> {
    let inner = text.trim().strip_prefix('`')?;
    let (bar, rest) = inner.split_once('`')?;
    if bar.is_empty() || !bar.chars().all(|c| c == '\u{2588}' || c == ' ') {
        return None;
    }
    let rest = sanitize_line(rest).trim().to_string();
    (!rest.is_empty()).then(|| Bar {
        filled: bar.chars().filter(|c| *c == '\u{2588}').count(),
        total: bar.chars().count(),
        rest,
    })
}

/// Fewest cells a redrawn bar may have; narrower than this the text is drawn as the app wrote it.
const MIN_BAR: usize = 4;

/// The row of a vote bar redrawn in the poll-bar styles: filled cells, empty cells (`\u{2591}`), a
/// space and the numbers, in `width` columns. The bar is scaled down when the app's is wider than
/// fits, and a bar with any vote keeps at least one filled cell. `None` when `text` is not a bar or
/// there is no room, so the caller draws it as ordinary text.
fn bar_row(text: &str, width: usize, theme: &crate::config::Theme) -> Option<Vec<Span<'static>>> {
    let bar = parse_bar(text)?;
    let cells = bar.total.min(width.checked_sub(bar.rest.width() + 1)?);
    if cells < MIN_BAR.min(bar.total) {
        return None;
    }
    let filled = match bar.filled {
        0 => 0,
        f if cells == bar.total => f,
        f => (f * cells).div_ceil(bar.total).clamp(1, cells),
    };
    Some(vec![
        Span::styled("\u{2588}".repeat(filled), theme.messages_poll_bar),
        Span::styled(
            "\u{2591}".repeat(cells - filled),
            theme.messages_poll_bar_empty,
        ),
        Span::styled(format!(" {}", bar.rest), theme.messages_notice),
    ])
}

/// Wrap one text part into `rows`, with the inline markdown of the text drawn (`mrkdwn`: the vote
/// bar of a poll is a code span, a finished poll's note is italic) and the action label after the
/// last row when it fits and on a row of its own when it does not.
fn text_rows(
    clean: &str,
    action: Option<&str>,
    width: usize,
    style: Style,
    dim: Style,
    theme: &crate::config::Theme,
    rows: &mut Vec<Vec<Span<'static>>>,
) {
    let label = action
        .map(|a| sanitize_line(a).trim().to_string())
        .filter(|a| !a.is_empty())
        .map(|a| format!("[ {a} ]"));
    if clean.trim().is_empty() {
        if let Some(label) = label {
            rows.push(vec![Span::styled(label, dim)]);
        }
        return;
    }
    // Sanitised text first: the markers the scan inserts are private-use characters, which
    // server text must never be able to hold.
    let line = sanitize_line(clean);
    let parsed = markdown::scan_line(&line);
    let marked = markdown::mark(&line, &parsed, &[]);
    let mut open = markdown::Open::default();
    let drawn: Vec<Vec<Span<'static>>> = wrap_clean(&marked, width)
        .into_iter()
        .map(|row| {
            let (row, marks) = markdown::strip(&row, &mut open);
            highlight_row(row, style, None, theme, &marks)
        })
        .collect();
    let last = drawn.len().saturating_sub(1);
    for (i, mut row) in drawn.into_iter().enumerate() {
        if i == last
            && let Some(label) = &label
        {
            let used: usize = row.iter().map(|s| s.content.width()).sum();
            if used + 1 + label.width() <= width {
                row.push(Span::styled(format!(" {label}"), dim));
                rows.push(row);
            } else {
                rows.push(row);
                rows.push(vec![Span::styled(label.clone(), dim)]);
            }
            continue;
        }
        rows.push(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str, dim: bool, action: Option<&str>) -> AppBlock {
        AppBlock::Text {
            text: t.to_string(),
            dim,
            action: action.map(crate::data::BlockAction::label),
        }
    }

    fn poll() -> Vec<AppBlock> {
        vec![
            text("Lunch?", false, Some("...")),
            AppBlock::Rule,
            text("Pizza", false, Some("Vote")),
            text("2 votes (66%)", true, None),
            text("alice, bob", true, None),
            text("Sushi", false, Some("Vote")),
            text("1 vote (33%)", true, None),
        ]
    }

    fn message(body: &str, blocks: Vec<AppBlock>) -> Message {
        let mut m = crate::test_util::sample_message("m1");
        m.body = body.to_string();
        m.blocks = blocks;
        m
    }

    pub(super) fn drawn(msg: &Message, width: usize) -> Vec<String> {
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
            link_preview: crate::config::settings::LinkPreviewMode::Off,
            presence: &crate::app::presence::Presence::default(),
            author_presence: true,
        };
        rows(msg, width, &ctx)
            .iter()
            .map(|r| r.iter().map(|s| s.content.as_ref()).collect())
            .collect()
    }

    #[test]
    fn a_poll_reads_as_option_lines_with_dim_bars_and_labels() {
        let rows = drawn(&message("Lunch?", poll()), 30);
        assert_eq!(
            rows,
            [
                "\u{2500}".repeat(30),
                "Pizza [ Vote ]".to_string(),
                "2 votes (66%)".to_string(),
                "alice, bob".to_string(),
                "Sushi [ Vote ]".to_string(),
                "1 vote (33%)".to_string(),
            ],
            "the question is the message text, so it is not drawn twice"
        );
    }

    #[test]
    fn a_vote_bar_is_redrawn_with_the_numbers_right_after_it() {
        let bar = text("`\u{2588}\u{2588}      ` 25.00% (2)", true, None);
        let rows = drawn(&message("x", vec![bar]), 40);
        assert_eq!(
            rows,
            ["\u{2588}\u{2588}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591} 25.00% (2)"]
        );
    }

    #[test]
    fn a_bar_with_no_votes_is_all_empty_and_one_with_votes_never_vanishes() {
        let none = text("`        ` 0.00% (0)", true, None);
        let rows = drawn(&message("x", vec![none]), 40);
        assert_eq!(rows, ["\u{2591}".repeat(8) + " 0.00% (0)"]);
        let one = text("`\u{2588}                   ` 3.00% (1)", true, None);
        let rows = drawn(&message("x", vec![one]), 20);
        assert!(rows[0].starts_with('\u{2588}'), "{rows:?}");
        assert!(rows[0].chars().count() <= 20, "{rows:?}");
    }

    #[test]
    fn a_bar_is_scaled_to_the_room_it_has() {
        let bar = text(
            &format!("`{}{}` 50.00% (5)", "\u{2588}".repeat(20), " ".repeat(20)),
            true,
            None,
        );
        let rows = drawn(&message("x", vec![bar]), 24);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].chars().count(), 24, "{rows:?}");
        let filled = rows[0].chars().filter(|c| *c == '\u{2588}').count();
        let empty = rows[0].chars().filter(|c| *c == '\u{2591}').count();
        assert!(
            filled.abs_diff(empty) <= 1,
            "half full stays half full: {rows:?}"
        );
    }

    #[test]
    fn text_that_is_not_a_bar_is_drawn_as_markdown() {
        let note = text("_The poll has finished_", true, None);
        assert_eq!(
            drawn(&message("x", vec![note]), 30),
            ["The poll has finished"]
        );
        let code = text("`ls -la` runs it", true, None);
        assert_eq!(drawn(&message("x", vec![code]), 30), ["ls -la runs it"]);
    }

    #[test]
    fn a_question_that_differs_from_the_message_text_is_drawn() {
        let rows = drawn(&message("poll", poll()), 30);
        assert_eq!(rows[0], "Lunch? [ ... ]");
    }

    #[test]
    fn a_label_that_does_not_fit_goes_to_its_own_row() {
        let rows = drawn(
            &message("x", vec![text("Pizza place", false, Some("Vote"))]),
            14,
        );
        assert_eq!(rows, ["Pizza place", "[ Vote ]"]);
    }

    #[test]
    fn long_text_wraps_to_the_width() {
        let rows = drawn(
            &message("x", vec![text("aaaa bbbb cccc dddd", true, None)]),
            10,
        );
        assert!(rows.len() >= 2, "{rows:?}");
        assert!(rows.iter().all(|r| r.chars().count() <= 10), "{rows:?}");
    }

    #[test]
    fn no_blocks_no_rows_and_a_system_message_draws_none() {
        assert!(drawn(&message("hi", Vec::new()), 30).is_empty());
        let mut m = message("hi", poll());
        m.kind = MessageKind::System;
        assert!(drawn(&m, 30).is_empty());
        m.kind = MessageKind::Deleted;
        assert!(drawn(&m, 30).is_empty());
    }

    #[test]
    fn more_than_the_cap_says_how_many_were_left_out() {
        let blocks = (0..100)
            .map(|i| text(&format!("opt {i}"), false, None))
            .collect();
        let rows = drawn(&message("x", blocks), 30);
        assert_eq!(rows.len(), MAX_ROWS + 1);
        assert_eq!(rows[MAX_ROWS], "+60 more");
    }

    #[test]
    fn control_and_private_use_characters_are_not_drawn() {
        let hostile = "ok\u{1b}[31m\u{f0001}\u{202e}x";
        let rows = drawn(&message("x", vec![text(hostile, false, None)]), 30);
        let joined = rows.join("");
        assert!(
            !joined.contains('\u{1b}') && !joined.contains('\u{f0001}'),
            "{joined:?}"
        );
    }
}
