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
                let drawn = crate::ui::wrap::markdown_rows(
                    source,
                    help::EXAMPLE_WIDTH,
                    theme.help_desc,
                    theme,
                );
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
    fn an_example_gets_a_row_for_each_typed_and_each_drawn_line() {
        let lines = crate::app::help::build(&crate::input::keymap::default_keymap());
        let theme = crate::config::Theme::default();
        let count = |source: &str| {
            lines
                .iter()
                .filter(|l| matches!(l, crate::app::help::HelpLine::Markdown { source: s, .. } if *s == source))
                .count()
        };
        for source in crate::app::help::MARKDOWN_EXAMPLES {
            let typed = source.lines().count();
            let drawn = crate::ui::wrap::markdown_rows(
                source,
                crate::app::help::EXAMPLE_WIDTH,
                theme.help_desc,
                &theme,
            )
            .len();
            assert_eq!(count(source), typed.max(drawn), "{source:?}");
        }
        // The table is typed on three lines and drawn on five.
        let table = crate::app::help::MARKDOWN_EXAMPLES
            .iter()
            .find(|s| s.starts_with("| Item"))
            .expect("the table example");
        assert_eq!(table.lines().count(), 3);
        assert_eq!(count(table), 5);
    }

    #[test]
    fn the_table_example_is_drawn_as_a_box_in_the_theme() {
        use ratatui::style::Modifier;
        let mut app = app_with_config(
            config_from_theme("[messages.table_header]\nfg = 5\n[messages.table_border]\nfg = 6\n"),
            80,
            24,
        );
        scrolled_to(&mut app, "| Item | Qty |\n|:-----|----:|\n| apple | 3 |");
        let out = render_to_string(&app, 80, 24);
        let rows: Vec<&str> = out.lines().collect();
        let y = rows
            .iter()
            .position(|l| l.contains("\u{2502}| Item | Qty |"))
            .expect("the typed header");
        // The three typed lines sit beside the five rows of the box.
        assert!(rows[y].contains('\u{250c}'), "{}", rows[y]);
        assert!(
            rows[y + 1].contains("|:-----|----:|") && rows[y + 1].contains("Item"),
            "{}",
            rows[y + 1]
        );
        assert!(
            rows[y + 2].contains("| apple | 3 |") && rows[y + 2].contains('\u{251c}'),
            "{}",
            rows[y + 2]
        );
        assert!(
            rows[y + 3].contains("apple") && rows[y + 3].contains('3'),
            "{}",
            rows[y + 3]
        );
        assert!(rows[y + 4].contains('\u{2514}'), "{}", rows[y + 4]);
        // The drawn header uses the themed colour and stays bold; the box lines use theirs.
        let buffer = render_buffer(&app, 80, 24);
        let header: Vec<char> = rows[y + 1].chars().collect();
        let item = header.iter().rposition(|&c| c == 'I').unwrap();
        let cell = &buffer[(item as u16, (y + 1) as u16)];
        assert_eq!(cell.fg, Color::Indexed(5));
        assert!(cell.modifier.contains(Modifier::BOLD));
        let top: Vec<char> = rows[y].chars().collect();
        let corner = top.iter().rposition(|&c| c == '\u{250c}').unwrap();
        assert_eq!(buffer[(corner as u16, y as u16)].fg, Color::Indexed(6));
    }
}
