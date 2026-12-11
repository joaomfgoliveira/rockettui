//! The settings page overlay: a bordered panel over the messages pane with one row per setting,
//! and two lines under the list for the row under the cursor (what it does and its allowed values,
//! then the refusal or the restart notice).
//!
//! The content comes from `app::settings_page` and `config::catalog`; this only lays it out. It
//! uses the help overlay's frame and the picker's selection colours, so a theme styles it with
//! what it already has. Every drawn string is a built-in name or a number or a program name the
//! user typed, and goes through the sanitizer all the same.

use crate::app::App;
use crate::app::settings_page::{awaits_restart, shown_value};
use crate::config::catalog::{Apply, CATALOG, Descriptor};
use crate::ui::sanitize::sanitize_line;
use crate::ui::switcher::window_start;
use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use unicode_width::UnicodeWidthStr;

/// Rows under the list: what the setting does, its allowed values and default, then the refusal
/// or the restart notice.
const FOOTER_ROWS: u16 = 3;

const TITLE: &str = " Settings (Esc to close) ";

/// Draw the page over `area` when `app.settings_page` is set.
pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let Some(page) = app.settings_page.as_ref() else {
        return;
    };
    let theme = &app.theme;
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.help_border)
        .title(Span::styled(TITLE, theme.help_title));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height <= FOOTER_ROWS || inner.width < 8 {
        return;
    }

    let list_height = usize::from(inner.height - FOOTER_ROWS);
    let start = window_start(page.cursor, list_height, CATALOG.len());
    let key_width = CATALOG.iter().map(|d| d.key.width()).max().unwrap_or(0);
    let mut cursor_at = None;
    let rows: Vec<Line> = CATALOG
        .iter()
        .enumerate()
        .skip(start)
        .take(list_height)
        .map(|(i, d)| {
            let selected = i == page.cursor;
            let editing = selected.then_some(page.edit.as_deref()).flatten();
            let value = match editing {
                Some(text) => sanitize_line(text).into_owned(),
                None => sanitize_line(&shown_value(app, d)).into_owned(),
            };
            let pad = " ".repeat(key_width - d.key.width());
            let prefix = format!("{} {}{pad}  ", if selected { ">" } else { " " }, d.key);
            if editing.is_some() {
                let row = u16::try_from(i - start).unwrap_or(0);
                let col = u16::try_from(prefix.width() + value.width()).unwrap_or(0);
                cursor_at = Some(Position::new(inner.x + col, inner.y + row));
            }
            let (key_style, value_style) = if selected {
                (theme.picker_selected, theme.picker_selected)
            } else {
                (theme.help_key, theme.help_desc)
            };
            let mut spans = vec![
                Span::styled(prefix, key_style),
                Span::styled(value, value_style),
            ];
            if awaits_restart(app, d) {
                spans.push(Span::styled(" *", theme.picker_hint));
            }
            Line::from(spans)
        })
        .collect();
    frame.render_widget(
        Paragraph::new(rows),
        Rect {
            height: inner.height - FOOTER_ROWS,
            ..inner
        },
    );

    let d = page.descriptor();
    let footer = Rect {
        y: inner.y + inner.height - FOOTER_ROWS,
        height: FOOTER_ROWS,
        ..inner
    };
    let second = match &page.error {
        Some((key, message)) if *key == d.key => Line::from(Span::styled(
            sanitize_line(message).into_owned(),
            theme.status_error,
        )),
        _ if awaits_restart(app, d) => {
            Line::from(Span::styled("* saved, restart to apply", theme.picker_hint))
        }
        _ if d.apply == Apply::Restart => Line::from(Span::styled(
            "changes apply after a restart",
            theme.picker_hint,
        )),
        _ => Line::default(),
    };
    let note = Line::from(Span::styled(
        sanitize_line(d.note).into_owned(),
        theme.picker_hint,
    ));
    frame.render_widget(
        Paragraph::new(vec![note, allowed_line(app, d), second]),
        footer,
    );
    if let Some(position) = cursor_at {
        frame.set_cursor_position(position);
    }
}

/// `allowed: 10-60, default 28`.
fn allowed_line<'a>(app: &App, d: &Descriptor) -> Line<'a> {
    Line::from(Span::styled(
        format!("allowed: {}, default {}", d.range_text(), d.default),
        app.theme.picker_hint,
    ))
}

#[cfg(test)]
mod tests {
    use crate::action::Action;
    use crate::app::update::update;
    use crate::config::Settings;
    use crate::test_util::{app_80x24, press, render_to_string};

    #[test]
    fn closed_draws_nothing() {
        let app = app_80x24();
        assert!(!render_to_string(&app, 80, 24).contains("Settings"));
    }

    #[test]
    fn the_page_lists_values_and_the_range_of_the_row() {
        let mut app = app_80x24();
        press(&mut app, ":settings<CR>");
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("sidebar_width"), "{out}");
        assert!(out.contains("allowed: 10-60"), "{out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn an_edit_shows_the_typed_text_and_a_refusal_shows_beside_the_row() {
        let mut app = app_80x24();
        press(&mut app, ":settings<CR><CR><C-u>5");
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("sidebar_width             5"), "{out}");
        press(&mut app, "<CR>");
        update(
            &mut app,
            Action::SettingSaved {
                key: "sidebar_width",
                result: Err("sidebar_width: must be between 10 and 60".into()),
            },
        );
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("must be between 10 and 60"), "{out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn a_restart_row_says_so() {
        let mut app = app_80x24();
        press(&mut app, ":settings<CR>");
        let i = crate::config::catalog::CATALOG
            .iter()
            .position(|d| d.key == "keymap_preset")
            .unwrap();
        app.settings_page.as_mut().unwrap().cursor = i;
        let new = Settings {
            keymap_preset: crate::config::settings::KeymapPreset::VimExtras,
            ..Settings::default()
        };
        update(
            &mut app,
            Action::SettingSaved {
                key: "keymap_preset",
                result: Ok(Box::new(new)),
            },
        );
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("vim-extras *"), "{out}");
        assert!(out.contains("* saved, restart to apply"), "{out}");
    }

    #[test]
    fn the_token_is_never_a_row() {
        let mut app = app_80x24();
        press(&mut app, ":settings<CR>G");
        let out = render_to_string(&app, 80, 24).to_lowercase();
        assert!(
            !out.contains("token") && !out.contains("server_url"),
            "{out}"
        );
    }

    #[test]
    fn a_small_terminal_scrolls_with_the_cursor_and_never_panics() {
        let mut app = app_80x24();
        app.size = ratatui::layout::Size::new(40, 16);
        press(&mut app, ":settings<CR>G");
        let out = render_to_string(&app, 40, 16);
        assert!(out.contains("ffprobe"), "{out}");
        insta::assert_snapshot!(out);
        for (w, h) in [(10, 3), (20, 5), (1, 1)] {
            app.size = ratatui::layout::Size::new(w, h);
            let _ = render_to_string(&app, w, h);
        }
    }
}
