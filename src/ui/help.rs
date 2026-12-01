//! The help overlay: a bordered, titled panel drawn over the messages pane.
//!
//! The lines come from `app::help::build`; this only lays them out and applies the scroll offset.
//! Text goes through the sanitizer even though it is built in, because `cmd:` bindings are user
//! configuration.

use crate::app::App;
use crate::app::help::{self, HelpLine};
use crate::ui::sanitize::sanitize_line;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use unicode_width::UnicodeWidthStr;

/// The columns an example is laid out in, whatever the overlay's width: it never wraps, so an
/// example is drawn in as many rows as it is typed in, and a narrow overlay clips it on the right.
const EXAMPLE_WIDTH: usize = 40;

/// Draw the overlay over `area` when `app.help` is set.
pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let Some(offset) = app.help else {
        return;
    };
    let theme = &app.theme;
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.help_border)
        .title(Span::styled(" Help (q to close) ", theme.help_title));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let lines = help::build(&app.keymap);
    let key_width = lines
        .iter()
        .filter_map(|l| match l {
            HelpLine::Row { keys, .. } => Some(sanitize_line(keys).width()),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    // The examples of the Markdown section are typed text on the left and the same text drawn as a
    // message draws it on the right, so they have a column of their own.
    let typed_width = lines
        .iter()
        .filter_map(|l| match l {
            HelpLine::Markdown { source, line } => source
                .lines()
                .nth(*line)
                .map(|typed| sanitize_line(typed).width()),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let height = usize::from(inner.height);
    let start = offset.min(help::max_scroll(lines.len(), height));
    let visible: Vec<Line> = lines
        .iter()
        .skip(start)
        .take(height)
        .map(|line| match line {
            HelpLine::Heading(text) => Line::from(Span::styled(
                sanitize_line(text).into_owned(),
                theme.help_heading,
            )),
            HelpLine::Row { keys, desc } => {
                let keys = sanitize_line(keys);
                let pad = key_width.saturating_sub(keys.width());
                Line::from(vec![
                    Span::styled(format!("{keys}{}", " ".repeat(pad)), theme.help_key),
                    Span::styled(format!("  {}", sanitize_line(desc)), theme.help_desc),
                ])
            }
            HelpLine::Markdown { source, line } => {
                let typed = source.lines().nth(*line).unwrap_or_default();
                let typed = sanitize_line(typed);
                let pad = typed_width.saturating_sub(typed.width());
                let mut spans = vec![Span::styled(
                    format!("{typed}{}  ", " ".repeat(pad)),
                    theme.help_key,
                )];
                // Row `line` of the drawn example; an example that draws in fewer rows than it
                // is typed in (a fenced block) has nothing beside its later lines.
                let drawn =
                    crate::ui::wrap::markdown_rows(source, EXAMPLE_WIDTH, theme.help_desc, theme);
                if let Some(row) = drawn.into_iter().nth(*line) {
                    spans.extend(row);
                }
                Line::from(spans)
            }
            HelpLine::Blank => Line::default(),
        })
        .collect();
    frame.render_widget(Paragraph::new(visible), inner);
}

#[cfg(test)]
mod tests {
    use crate::test_util::render_to_string;
    use crate::test_util::{app_80x24, app_with_config, config_from_theme, press, render_buffer};
    use ratatui::style::Color;

    #[test]
    fn help_80x24() {
        let mut app = app_80x24();
        press(&mut app, "??");
        insta::assert_snapshot!(render_to_string(&app, 80, 24));
    }

    #[test]
    fn help_smallest_size() {
        let mut app = app_80x24();
        app.size = ratatui::layout::Size::new(40, 8);
        press(&mut app, "??");
        insta::assert_snapshot!(render_to_string(&app, 40, 8));
    }

    #[test]
    fn help_scrolled_to_end() {
        let mut app = app_80x24();
        press(&mut app, "??G");
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains(":help"), "{out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn help_shows_the_thread_row_when_scrolled_to_it() {
        let mut app = app_80x24();
        let lines = crate::app::help::build(&app.keymap);
        let at = lines
            .iter()
            .position(|l| matches!(l, crate::app::help::HelpLine::Row { keys, .. } if keys == "gt"))
            .expect("the gt row");
        press(&mut app, "??");
        app.help = Some(at);
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("open the thread of the message"), "{out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn help_closed_draws_nothing() {
        let app = app_80x24();
        assert!(!render_to_string(&app, 80, 24).contains("Help"));
    }

    #[test]
    fn heading_is_themed() {
        let mut app = app_with_config(config_from_theme("[help.heading]\nfg = 5\n"), 80, 24);
        press(&mut app, "??");
        let buffer = render_buffer(&app, 80, 24);
        let out = render_to_string(&app, 80, 24);
        let row = out
            .lines()
            .position(|l| l.contains("Normal mode"))
            .expect("heading row");
        let col = out
            .lines()
            .nth(row)
            .and_then(|l| l.find("Normal"))
            .expect("col");
        let x = out
            .lines()
            .nth(row)
            .map(|l| l[..col].chars().count())
            .unwrap();
        assert_eq!(buffer[(x as u16, row as u16)].fg, Color::Indexed(5));
    }

    #[test]
    fn the_markdown_section_draws_each_example_in_its_style_without_delimiters() {
        use ratatui::style::Modifier;
        let mut app = app_80x24();
        crate::app::command::execute(&mut app, "markdown");
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("Markdown (type it as shown"), "{out}");
        let buffer = render_buffer(&app, 80, 24);
        let theme = app.theme.clone();
        // The cell where `word` is drawn in the right column of the row that starts with `typed`.
        let drawn = |typed: &str, word: &str| {
            let (y, line) = out
                .lines()
                .enumerate()
                .find(|(_, l)| l.contains(&format!("│{typed}")))
                .unwrap_or_else(|| panic!("{typed}: {out}"));
            let cells: Vec<char> = line.chars().collect();
            let typed_at = cells
                .windows(typed.chars().count())
                .position(|w| w.iter().collect::<String>() == typed)
                .expect("typed");
            let from = typed_at + typed.chars().count();
            let at = cells[from..]
                .windows(word.chars().count())
                .position(|w| w.iter().collect::<String>() == word)
                .map(|p| p + from)
                .unwrap_or_else(|| panic!("{word} drawn after {typed}: {line}"));
            buffer[(at as u16, y as u16)].clone()
        };
        assert!(
            drawn("*bold _and italic_*", "bold")
                .modifier
                .contains(Modifier::BOLD)
        );
        assert!(
            drawn("*bold _and italic_*", "italic")
                .modifier
                .contains(Modifier::ITALIC)
        );
        assert!(
            drawn("~strike~  or  ~~strike~~", "strike")
                .modifier
                .contains(Modifier::CROSSED_OUT)
        );
        assert_eq!(drawn("`code`", "code").fg, theme.messages_code.fg.unwrap());
        assert!(
            drawn("[text](https://example.com)", "text")
                .modifier
                .contains(Modifier::UNDERLINED)
        );
        // The delimiters are on the left only: the right column does not repeat them.
        let row = out.lines().find(|l| l.contains("│`code`")).expect("row");
        assert_eq!(row.matches('`').count(), 2, "{row}");
    }

    #[test]
    fn the_markdown_examples_follow_the_theme() {
        let mut app = app_with_config(config_from_theme("[messages.code]\nfg = 5\n"), 80, 24);
        crate::app::command::execute(&mut app, "md");
        let out = render_to_string(&app, 80, 24);
        let buffer = render_buffer(&app, 80, 24);
        let (y, line) = out
            .lines()
            .enumerate()
            .find(|(_, l)| l.contains("│`code`"))
            .expect("code row");
        let first = line.chars().position(|c| c == 'c').expect("typed code");
        // The drawn `code` comes after the typed `` `code` `` and the column gap.
        let drawn = line
            .chars()
            .enumerate()
            .skip(first + 6)
            .find(|&(_, c)| c == 'c')
            .map(|(x, _)| x)
            .expect("drawn code");
        assert_eq!(buffer[(drawn as u16, y as u16)].fg, Color::Indexed(5));
    }

    /// The row of the help overlay where the example typed as `source` starts.
    fn scrolled_to(app: &mut crate::app::App, source: &str) {
        let lines = crate::app::help::build(&app.keymap);
        let at = lines
            .iter()
            .position(|l| matches!(l, crate::app::help::HelpLine::Markdown { source: s, line: 0 } if *s == source))
            .expect("the example");
        app.help = Some(at);
    }

    #[test]
    fn the_block_examples_are_drawn_as_a_message_draws_them() {
        use ratatui::style::Modifier;
        let mut app = app_80x24();
        scrolled_to(&mut app, "- item");
        let out = render_to_string(&app, 80, 24);
        let row_of = |typed: &str| {
            out.lines()
                .find(|l| l.contains(&format!("\u{2502}{typed}")))
                .unwrap_or_else(|| panic!("{typed}: {out}"))
                .to_string()
        };
        let after =
            |row: &str, typed: &str| row[row.find(typed).unwrap() + typed.len()..].to_string();
        assert!(after(&row_of("- item"), "- item").contains("\u{2022} item"));
        assert!(after(&row_of("1. item"), "1. item").contains("1. item"));
        assert!(after(&row_of("- [x] done"), "- [x] done").contains("[x] done"));
        assert!(after(&row_of("> quote"), "> quote").contains("\u{2502} quote"));
        let heading = row_of("# Heading");
        assert!(after(&heading, "# Heading").contains("Heading"));
        assert!(!after(&heading, "# Heading").contains('#'));
        assert!(after(&row_of("---"), "---").contains("\u{2500}\u{2500}\u{2500}"));
        // The fenced block is typed on three rows and drawn on one, beside the first.
        let fence = row_of("```rust");
        assert!(after(&fence, "```rust").contains("let x = 1;"), "{fence}");
        let buffer = render_buffer(&app, 80, 24);
        // The heading is bold, as a message draws it.
        let y = out
            .lines()
            .position(|l| l.contains("\u{2502}# Heading"))
            .unwrap();
        let x = out
            .lines()
            .nth(y)
            .unwrap()
            .chars()
            .position(|c| c == 'H')
            .unwrap();
        assert!(
            buffer[(x as u16 + 2, y as u16)]
                .modifier
                .contains(Modifier::BOLD)
                || buffer[(x as u16, y as u16)].symbol() == "H"
        );
    }

    #[test]
    fn the_block_examples_follow_the_marker_strings_and_the_theme() {
        let mut app = app_with_config(
            config_from_theme(
                "[markers]\nbullet = \"*\"\nquote = \">\"\n[messages.list_marker]\nfg = 5\n",
            ),
            80,
            24,
        );
        scrolled_to(&mut app, "- item");
        let out = render_to_string(&app, 80, 24);
        let row = out
            .lines()
            .find(|l| l.contains("\u{2502}- item"))
            .expect("row");
        assert!(
            row.contains("- item") && row.matches('*').count() == 1,
            "{row}"
        );
        let quote = out
            .lines()
            .find(|l| l.contains("\u{2502}> quote"))
            .expect("row");
        assert!(
            quote.contains("> quote") && quote.matches('>').count() == 2,
            "{quote}"
        );
        // The bullet is in the list marker colour.
        let buffer = render_buffer(&app, 80, 24);
        let y = out
            .lines()
            .position(|l| l.contains("\u{2502}- item"))
            .unwrap();
        let line: Vec<char> = out.lines().nth(y).unwrap().chars().collect();
        let x = line.iter().rposition(|&c| c == '*').unwrap();
        assert_eq!(buffer[(x as u16, y as u16)].fg, Color::Indexed(5));
    }

    #[test]
    fn an_example_never_draws_in_more_rows_than_it_is_typed_in() {
        // The overlay lays every example out at one fixed width, so this holds at any size of it.
        let theme = crate::config::Theme::default();
        for source in crate::app::help::MARKDOWN_EXAMPLES {
            let rows = crate::ui::wrap::markdown_rows(
                source,
                super::EXAMPLE_WIDTH,
                theme.help_desc,
                &theme,
            );
            assert!(rows.len() <= source.lines().count(), "{source:?}");
        }
    }
}
