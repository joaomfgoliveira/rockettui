//! The link picker (`open_link`): a small bordered panel centred at the top of the screen, one row per
//! link of the message, with the text it is drawn with and, beside it, where it really goes.
//!
//! The content comes from `app::links::view`; this only lays it out. The panel sits where the room
//! switcher does and takes its colours from the `picker_*` elements of theme.toml, so a theme styles
//! every overlay alike. It is as tall as its list (up to the switcher's height) and the window of rows
//! scrolls so the selection stays visible.
//!
//! A row is ` text -> url`. The target is what matters, since a link's text can say another place, so
//! it gets the room first: the text is cut to a third of the row, and a target too long for what is
//! left is cut in the middle, which keeps the host at its start and the end of the address. A link
//! whose text is its target shows it once. Both go through the sanitizer before they are measured.

use crate::app::App;
use crate::app::links;
use crate::ui::layout::Areas;
use crate::ui::sanitize::sanitize_line;
use crate::ui::switcher::{panel, window_start};
use crate::ui::wrap::fit_author;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// What is drawn between the text of a link and its target.
const ARROW: &str = " -> ";

/// The least columns the text of a link keeps when it shares a row with its target.
const MIN_TEXT: usize = 8;

/// `text` fitted to `width` columns by cutting out its middle and putting an ellipsis there, so its
/// start and its end both stay. A text that fits is returned as it is, and `width` 0 gives nothing.
pub(crate) fn fit_middle(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_string();
    }
    if width == 0 {
        return String::new();
    }
    if width == 1 {
        return "\u{2026}".to_string();
    }
    // One column is the ellipsis; the head gets the larger half, since the host is there.
    let room = width - 1;
    let head_room = room.div_ceil(2);
    let tail_room = room - head_room;
    let mut head = String::new();
    let mut used = 0;
    for c in text.chars() {
        let w = c.width().unwrap_or(0);
        if used + w > head_room {
            break;
        }
        head.push(c);
        used += w;
    }
    let mut tail: Vec<char> = Vec::new();
    let mut used = 0;
    for c in text.chars().rev() {
        let w = c.width().unwrap_or(0);
        if used + w > tail_room {
            break;
        }
        tail.push(c);
        used += w;
    }
    tail.reverse();
    format!("{head}\u{2026}{}", tail.into_iter().collect::<String>())
}

/// The row of a link at `width` columns: a margin, the text, an arrow and the target, or the target
/// alone when the text is the target.
fn row_text(text: &str, url: &str, width: usize) -> String {
    let text = sanitize_line(text);
    let url = sanitize_line(url);
    // One space of margin on each side.
    let room = width.saturating_sub(2);
    if text == url || room <= ARROW.width() + MIN_TEXT {
        return format!(" {}", fit_middle(&url, room));
    }
    let text_room = (room / 3).max(MIN_TEXT).min(text.width());
    let shown_text = fit_author(&text, text_room).into_owned();
    let url_room = room.saturating_sub(shown_text.width() + ARROW.width());
    format!(" {shown_text}{ARROW}{}", fit_middle(&url, url_room))
}

/// Draw the picker when it is open.
pub fn render(frame: &mut Frame, areas: &Areas, app: &App) {
    let Some(view) = links::view(app) else {
        return;
    };
    let theme = &app.theme;
    let (full, _) = panel(areas);
    let wanted = u16::try_from(view.links.len() + 2).unwrap_or(u16::MAX);
    let area = Rect {
        height: wanted.min(full.height),
        ..full
    };
    frame.render_widget(Clear, area);

    let title = " Open link ";
    let hint = " j/k move  Enter open  Esc close ";
    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.picker_border)
        .title(Span::styled(title, theme.picker_title));
    if usize::from(area.width) >= title.width() + hint.width() + 4 {
        block =
            block.title_bottom(Line::from(Span::styled(hint, theme.picker_hint)).right_aligned());
    }
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let width = usize::from(inner.width);
    let visible = usize::from(inner.height);
    let start = window_start(view.selected, visible, view.links.len());
    let lines: Vec<Line<'static>> = view
        .links
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .map(|(i, link)| {
            let mut text = row_text(&link.text, &link.url, width);
            let pad = width.saturating_sub(text.width());
            text.push_str(&" ".repeat(pad));
            let style = if i == view.selected {
                theme.picker_item.patch(theme.picker_selected)
            } else {
                theme.picker_item
            };
            Line::from(Span::styled(text, style))
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Focus;
    use crate::data::{Message, RoomId, SendState};
    use crate::test_util::{app_80x24, press, render_buffer, render_to_string, sample_message};

    fn picker_app(body: &str) -> App {
        let mut app = app_80x24();
        let general = RoomId("general".to_string());
        app.open_room(general.clone());
        let message = Message {
            room_id: general.clone(),
            send: SendState::Sent,
            ts: i64::MAX / 4,
            body: body.to_string(),
            ..sample_message("m-link")
        };
        app.messages.insert(general.clone(), vec![message]);
        app.msg_views.remove(&general);
        app.focus = Focus::Messages;
        app
    }

    #[test]
    fn a_text_that_fits_is_unchanged_and_a_long_one_keeps_its_start_and_its_end() {
        assert_eq!(fit_middle("short", 10), "short");
        assert_eq!(fit_middle("abcdefghij", 10), "abcdefghij");
        let cut = fit_middle("https://example.com/a/very/long/path/to/file.html", 24);
        assert_eq!(cut.width(), 24);
        assert!(cut.starts_with("https://exam"), "{cut}");
        assert!(cut.ends_with("file.html"), "{cut}");
        assert!(cut.contains('\u{2026}'));
        assert_eq!(fit_middle("abcdef", 1), "\u{2026}");
        assert_eq!(fit_middle("abcdef", 0), "");
        // Wide characters are columns like any other.
        let wide = fit_middle(
            "\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{30c6}\u{30ad}\u{30b9}\u{30c8}",
            7,
        );
        assert!(wide.width() <= 7, "{wide}");
    }

    #[test]
    fn nothing_is_drawn_while_closed() {
        let app = picker_app("[docs](https://example.com/d)");
        assert!(!render_to_string(&app, 80, 24).contains("Open link"));
    }

    #[test]
    fn a_row_shows_the_text_and_where_it_goes() {
        let mut app = picker_app("see [docs](https://example.com/d) and https://example.org/x");
        press(&mut app, "gx");
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("Open link"), "{out}");
        assert!(out.contains(" docs -> https://example.com/d"), "{out}");
        // A link whose text is its target shows it once.
        assert_eq!(out.matches("https://example.org/x").count(), 1, "{out}");
        assert!(!out.contains("https://example.org/x -> "), "{out}");
    }

    #[test]
    fn a_text_that_names_one_place_beside_a_target_that_goes_to_another_shows_both() {
        let mut app = picker_app("[github.com](https://evil.example/login)");
        press(&mut app, "gx");
        let out = render_to_string(&app, 80, 24);
        assert!(
            out.contains("github.com -> https://evil.example/login"),
            "{out}"
        );
    }

    #[test]
    fn a_long_target_keeps_its_host_and_its_end() {
        let url = "https://host.example.org/a/very/long/path/that/goes/on/and/on/and/on/to/the/final-page.html";
        let mut app = picker_app(&format!("[the page]({url})"));
        press(&mut app, "gx");
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("the page -> https://host.example"), "{out}");
        assert!(out.contains("final-page.html"), "{out}");
        assert!(out.contains('\u{2026}'), "{out}");
        assert!(!out.contains(url), "cut, never overflowed");
    }

    #[test]
    fn hostile_text_never_reaches_a_cell() {
        let mut app = picker_app("[a\u{1b}[2Jb\u{202e}c](https://x.example/ok)");
        press(&mut app, "gx");
        let buffer = render_buffer(&app, 80, 24);
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                let cell = buffer[(x, y)].symbol();
                assert!(
                    !cell.contains('\u{1b}') && !cell.contains('\u{202e}'),
                    "{x},{y}"
                );
            }
        }
        assert!(render_to_string(&app, 80, 24).contains("https://x.example/ok"));
    }

    #[test]
    fn the_selection_has_its_own_style_and_moves() {
        let mut app = picker_app("[one](https://a.example/1) [two](https://b.example/2)");
        press(&mut app, "gx");
        let selected_row = |app: &App| {
            let out = render_to_string(app, 80, 24);
            let buffer = render_buffer(app, 80, 24);
            let (y, line) = out
                .lines()
                .enumerate()
                .find(|(_, l)| l.contains("one ->"))
                .expect("row");
            let x = line.chars().position(|c| c == 'o').unwrap();
            (
                buffer[(x as u16, y as u16)].modifier,
                buffer[(x as u16, y as u16)].bg,
            )
        };
        let theme = app.theme.clone();
        let (_, bg) = selected_row(&app);
        assert_eq!(
            bg,
            theme
                .picker_item
                .patch(theme.picker_selected)
                .bg
                .unwrap_or(bg)
        );
        press(&mut app, "j");
        let (_, moved_bg) = selected_row(&app);
        assert_eq!(moved_bg, theme.picker_item.bg.unwrap_or(moved_bg));
    }

    #[test]
    fn the_picker_at_80x24() {
        let mut app = picker_app(
            "see [docs](https://example.com/d), https://example.org/x and [github.com](https://evil.example/login)",
        );
        press(&mut app, "gx");
        insta::assert_snapshot!(render_to_string(&app, 80, 24));
    }

    #[test]
    fn the_picker_at_the_smallest_size() {
        let mut app = picker_app("see [docs](https://example.com/d) and https://example.org/x");
        app.size = ratatui::layout::Size::new(40, 8);
        press(&mut app, "gx");
        insta::assert_snapshot!(render_to_string(&app, 40, 8));
    }
}
