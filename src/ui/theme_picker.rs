//! The theme picker overlay (`:theme`): a bordered list of the gallery's themes drawn as a compact
//! panel in the corner of the messages pane, so the sidebar, the status line and most of the
//! messages stay visible and show the theme being previewed.
//!
//! The content comes from `app::theme_picker` and the gallery; this only lays it out, with the
//! `theme_picker.*` styles. The names are validated kebab-case, but everything drawn goes through
//! the sanitizer all the same.

use crate::app::App;
use crate::config::gallery::Origin;
use crate::ui::sanitize::sanitize_line;
use crate::ui::switcher::window_start;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use unicode_width::UnicodeWidthStr;

/// Rows under the list: the keys, then the first skipped file, if any.
const FOOTER_ROWS: u16 = 2;
const TITLE: &str = " Themes ";
const MAX_WIDTH: u16 = 46;
const KEYS: &str = "j/k preview  Enter keep  Esc cancel";

/// Draw the picker over a corner of `area` when `app.theme_picker` is set.
pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let Some(picker) = app.theme_picker.as_ref() else {
        return;
    };
    let theme = &app.theme;
    let total = app.gallery.len();
    let wanted = u16::try_from(total).unwrap_or(u16::MAX);
    let panel = Rect {
        width: area.width.min(MAX_WIDTH),
        height: area
            .height
            .min(wanted.saturating_add(FOOTER_ROWS).saturating_add(2)),
        ..area
    };
    frame.render_widget(Clear, panel);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.theme_picker_border)
        .title(Span::styled(TITLE, theme.theme_picker_title));
    let inner = block.inner(panel);
    frame.render_widget(block, panel);
    if inner.height <= FOOTER_ROWS || inner.width < 8 {
        return;
    }

    let list_height = usize::from(inner.height - FOOTER_ROWS);
    let start = window_start(picker.cursor, list_height, total);
    let name_width = app
        .gallery
        .entries()
        .iter()
        .map(|e| e.name.width())
        .max()
        .unwrap_or(0);
    let rows: Vec<Line> = app
        .gallery
        .entries()
        .iter()
        .enumerate()
        .skip(start)
        .take(list_height)
        .map(|(i, entry)| {
            let selected = i == picker.cursor;
            let current = entry.name == app.theme_active;
            let name = sanitize_line(&entry.name).into_owned();
            let pad = " ".repeat(name_width - name.width());
            let origin = match entry.origin {
                Origin::Rockettui => "theme.toml",
                Origin::Builtin => "",
                Origin::User => "themes/",
            };
            let mark = if current { "*" } else { " " };
            let text = format!(
                "{} {mark} {name}{pad}  {origin}",
                if selected { ">" } else { " " }
            );
            let style = match (selected, current) {
                (true, _) => theme.theme_picker_selected,
                (false, true) => theme.theme_picker_current,
                (false, false) => theme.theme_picker_item,
            };
            Line::from(Span::styled(text, style))
        })
        .collect();
    frame.render_widget(
        Paragraph::new(rows),
        Rect {
            height: inner.height - FOOTER_ROWS,
            ..inner
        },
    );

    let footer = Rect {
        y: inner.y + inner.height - FOOTER_ROWS,
        height: FOOTER_ROWS,
        ..inner
    };
    let mut lines = vec![Line::from(Span::styled(KEYS, theme.picker_hint))];
    if let Some(notice) = app.gallery.notices.first() {
        let more = app.gallery.notices.len() - 1;
        let tail = if more > 0 {
            format!(" (+{more} more)")
        } else {
            String::new()
        };
        lines.push(Line::from(Span::styled(
            format!("{}{tail}", sanitize_line(notice)),
            theme.status_error,
        )));
    }
    frame.render_widget(Paragraph::new(lines), footer);
}

#[cfg(test)]
mod tests {
    use crate::test_util::{app_80x24, press, render_to_string};

    #[test]
    fn closed_draws_nothing() {
        let app = app_80x24();
        assert!(!render_to_string(&app, 80, 24).contains("Themes"));
    }

    #[test]
    fn the_list_names_every_theme_and_marks_the_current_and_the_selected() {
        let mut app = app_80x24();
        press(&mut app, ":theme<CR>");
        let out = render_to_string(&app, 80, 24);
        for name in app.gallery.names() {
            assert!(out.contains(name), "{name} in\n{out}");
        }
        assert!(out.contains(">") && out.contains("* rockettui"), "{out}");
        assert!(out.contains("Esc cancel"), "{out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn a_long_list_scrolls_and_keeps_the_cursor_visible() {
        let mut app = app_80x24();
        app.size = ratatui::layout::Size::new(60, 10);
        press(&mut app, ":theme<CR>G");
        let out = render_to_string(&app, 60, 10);
        let last = app.gallery.names().last().copied().unwrap().to_string();
        assert!(out.contains(&last), "{out}");
        assert!(
            !out.contains("catppuccin-latte"),
            "scrolled past the top\n{out}"
        );
        insta::assert_snapshot!(out);
        for (w, h) in [(10, 3), (20, 5), (1, 1), (40, 4)] {
            app.size = ratatui::layout::Size::new(w, h);
            let _ = render_to_string(&app, w, h);
        }
    }

    #[test]
    fn the_selected_row_differs_without_colour_and_the_theme_can_restyle_it() {
        let mut app = app_80x24();
        press(&mut app, ":theme<CR>");
        assert_ne!(app.theme.theme_picker_selected, app.theme.theme_picker_item);
        app.theme.theme_picker_selected = app
            .theme
            .theme_picker_selected
            .bg(ratatui::style::Color::Rgb(1, 2, 3));
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("rockettui"), "{out}");
    }

    #[test]
    fn a_skipped_theme_file_is_reported_inside_the_picker() {
        let mut app = app_80x24();
        app.gallery.notices = vec!["themes/broken.toml skipped: status.error: bad".to_string()];
        press(&mut app, ":theme<CR>");
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("themes/broken.toml skipped"), "{out}");
    }
}
