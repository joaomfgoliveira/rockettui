//! The keymap page overlay: a bordered panel over the messages pane with a tab line for the three
//! modes, one row per action (its name and its keys, `*` after a customized one), and two lines
//! under the list: what the page is doing (recording, filter, or the keys it offers) and the last
//! message.
//!
//! The content comes from `app::keymap_page`; this only lays it out. It uses the help overlay's
//! frame and the picker's tab and selection colours, so a theme styles it with what it has. Key
//! notation is built by `format_keys`, and every string goes through the sanitizer all the same.

use crate::app::App;
use crate::app::keymap_page::{KeymapPage, TABS};
use crate::input::key::format_keys;
use crate::ui::sanitize::sanitize_line;
use crate::ui::switcher::window_start;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use unicode_width::UnicodeWidthStr;

const FOOTER_ROWS: u16 = 3;
const TITLE: &str = " Keymap (Esc to close) ";
const HINT: &str = "Enter set  a add  x remove  r reset  / find";

/// Draw the page over `area` when `app.keymap_page` is set.
pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let Some(page) = app.keymap_page.as_ref() else {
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
    if inner.height <= FOOTER_ROWS + 1 || inner.width < 8 {
        return;
    }

    let tabs: Vec<Span> = TABS
        .iter()
        .enumerate()
        .flat_map(|(i, (_, name))| {
            let style = if i == page.tab {
                theme.picker_tab_current
            } else {
                theme.picker_tab
            };
            [Span::styled(format!(" {name} "), style), Span::raw(" ")]
        })
        .collect();
    frame.render_widget(
        Paragraph::new(Line::from(tabs)),
        Rect { height: 1, ..inner },
    );

    let list = Rect {
        y: inner.y + 1,
        height: inner.height - 1 - FOOTER_ROWS,
        ..inner
    };
    render_rows(frame, list, app, page);

    let footer = Rect {
        y: inner.y + inner.height - FOOTER_ROWS,
        height: FOOTER_ROWS,
        ..inner
    };
    frame.render_widget(
        Paragraph::new(status_line(app, page)),
        Rect {
            height: 1,
            ..footer
        },
    );
    // A refusal can be long (a key path and the reason), so it wraps over the two rows left.
    frame.render_widget(
        Paragraph::new(message_line(app, page)).wrap(Wrap { trim: true }),
        Rect {
            y: footer.y + 1,
            height: footer.height - 1,
            ..footer
        },
    );
}

fn render_rows(frame: &mut Frame, list: Rect, app: &App, page: &KeymapPage) {
    let theme = &app.theme;
    let visible = page.visible();
    let rows = &page.rows[page.tab];
    if visible.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "no matching action",
                theme.picker_hint,
            ))),
            list,
        );
        return;
    }
    let height = usize::from(list.height);
    let start = window_start(page.cursor, height, visible.len());
    let name_width = rows.iter().map(|r| r.name.width()).max().unwrap_or(0);
    let lines: Vec<Line> = visible
        .iter()
        .enumerate()
        .skip(start)
        .take(height)
        .map(|(shown_at, &i)| {
            let row = &rows[i];
            let selected = shown_at == page.cursor;
            let pad = " ".repeat(name_width - row.name.width());
            let (name_style, key_style) = if selected {
                (theme.picker_selected, theme.picker_selected)
            } else {
                (theme.help_key, theme.help_desc)
            };
            let mut spans = vec![Span::styled(
                format!("{} {}{pad}  ", if selected { ">" } else { " " }, row.name),
                name_style,
            )];
            if row.keys.is_empty() {
                spans.push(Span::styled("(unbound)", theme.picker_hint));
            }
            for (k, seq) in row.keys.iter().enumerate() {
                let style = if selected && k == page.key_cursor && row.keys.len() > 1 {
                    theme.help_title
                } else {
                    key_style
                };
                let text = sanitize_line(&format_keys(seq)).into_owned();
                spans.push(Span::styled(text, style));
                spans.push(Span::styled("  ", key_style));
            }
            if row.customized {
                spans.push(Span::styled("*", theme.picker_hint));
            }
            Line::from(spans)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), list);
}

fn status_line<'a>(app: &App, page: &KeymapPage) -> Line<'a> {
    let theme = &app.theme;
    if let Some(recording) = &page.recording {
        let keys = sanitize_line(&format_keys(&recording.chords)).into_owned();
        let what = if recording.adding { "add" } else { "set" };
        return Line::from(vec![
            Span::styled(format!("recording ({what}): "), theme.help_title),
            Span::styled(keys, theme.help_key),
            Span::styled("  pause to save, Ctrl-c cancels", theme.picker_hint),
        ]);
    }
    if page.typing || !page.filter.is_empty() {
        let cursor = if page.typing { "_" } else { "" };
        return Line::from(vec![
            Span::styled("/", theme.help_title),
            Span::styled(
                format!("{}{cursor}", sanitize_line(&page.filter)),
                theme.help_key,
            ),
        ]);
    }
    Line::from(Span::styled(HINT, theme.picker_hint))
}

fn message_line<'a>(app: &App, page: &KeymapPage) -> Line<'a> {
    match &page.message {
        Some(message) => {
            let style = if message.error {
                app.theme.status_error
            } else {
                app.theme.picker_hint
            };
            Line::from(Span::styled(
                sanitize_line(&message.text).into_owned(),
                style,
            ))
        }
        None => Line::default(),
    }
}

#[cfg(test)]
mod tests {
    use crate::action::Action;
    use crate::app::update::update;
    use crate::test_util::{app_80x24, press, render_to_string};

    #[test]
    fn closed_draws_nothing() {
        let app = app_80x24();
        assert!(!render_to_string(&app, 80, 24).contains("Keymap"));
    }

    #[test]
    fn the_normal_tab_lists_actions_with_their_keys() {
        let mut app = app_80x24();
        press(&mut app, ":keymap<CR>");
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("> move_down"), "{out}");
        assert!(
            out.contains("normal") && out.contains("insert") && out.contains("command"),
            "{out}"
        );
        insta::assert_snapshot!(out);
    }

    #[test]
    fn an_unbound_action_and_a_customized_one_are_marked() {
        let mut app = app_80x24();
        press(&mut app, ":keymap<CR>/thread<CR>");
        let out = render_to_string(&app, 80, 24);
        assert!(
            out.contains("close_thread") && out.contains("(unbound)"),
            "{out}"
        );
        assert!(!out.contains("move_down"), "{out}");
        // a saved change marks its row
        let mut app = app_80x24();
        press(&mut app, ":keymap<CR>");
        let text = "[normal]\n\"<C-n>\" = \"move_down\"\n".to_string();
        update(
            &mut app,
            Action::KeymapSaved {
                result: Ok(Some(text)),
            },
        );
        let out = render_to_string(&app, 80, 24);
        let line = out.lines().find(|l| l.contains("move_down")).unwrap();
        assert!(line.contains("<C-n>") && line.contains('*'), "{line}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn a_recording_shows_the_keys_so_far() {
        let mut app = app_80x24();
        press(&mut app, ":keymap<CR><CR>g");
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("recording (set): g"), "{out}");
        assert!(out.contains("Ctrl-c cancels"), "{out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn a_refusal_is_shown_under_the_list() {
        let mut app = app_80x24();
        press(&mut app, ":keymap<CR>");
        update(
            &mut app,
            Action::KeymapSaved {
                result: Err(
                    "normal.\"g\": `g` is a prefix of `gg`; unbind one with \"none\"".into(),
                ),
            },
        );
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("is a prefix of"), "{out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn the_insert_tab_has_its_own_actions() {
        let mut app = app_80x24();
        press(&mut app, ":keymap<CR><Tab>");
        let out = render_to_string(&app, 80, 24);
        assert!(
            out.contains("submit_input") || out.contains("cancel"),
            "{out}"
        );
        assert!(!out.contains("goto_top"), "{out}");
    }

    #[test]
    fn a_small_terminal_scrolls_with_the_cursor_and_never_panics() {
        let mut app = app_80x24();
        app.size = ratatui::layout::Size::new(40, 16);
        press(&mut app, ":keymap<CR>G");
        let out = render_to_string(&app, 40, 16);
        insta::assert_snapshot!(out);
        for (w, h) in [(10, 3), (20, 5), (1, 1), (40, 8)] {
            app.size = ratatui::layout::Size::new(w, h);
            let _ = render_to_string(&app, w, h);
        }
    }
}
