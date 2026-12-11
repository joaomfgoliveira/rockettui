//! The file picker: a small bordered panel centred at the top of the screen, with the directory,
//! a filter line and the entries of the directory under them (`file-attach`).
//!
//! The content comes from `app::file_picker::view`; this only lays it out, in the place and
//! colours of the room switcher (`picker_*` in theme.toml), so a theme styles every overlay alike.
//! A row is a mark column, the name (a directory ends in `/`) and, for a file, its size at the
//! right. Names are the filesystem's own text and go through the sanitizer before they are
//! measured. The window of rows scrolls so the selection stays visible, and what does not fit is
//! cut, never overflowed. While the filter line is open the hardware cursor sits after its text.

use crate::app::App;
use crate::app::file_picker::{self, Row};
use crate::ui::layout::Areas;
use crate::ui::link_picker::fit_middle;
use crate::ui::sanitize::sanitize_line;
use crate::ui::switcher::{panel, window_start};
use crate::ui::wrap::fit_author;
use ratatui::Frame;
use ratatui::layout::Position;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use unicode_width::UnicodeWidthStr;

/// What the filter line starts with.
const PROMPT: &str = "/ ";
/// The rows above the entries: the directory and the filter line.
const HEADER_ROWS: usize = 2;

/// One entry row at `width` columns: a margin, the mark, the name and the size.
fn row_text(row: &Row, width: usize) -> String {
    let mark = if row.marked { '*' } else { ' ' };
    let size = if row.is_dir {
        String::new()
    } else {
        crate::attach::format_size(row.size)
    };
    let mut name = sanitize_line(&row.name).into_owned();
    if row.is_dir {
        name.push('/');
    }
    // " * " before the name, one space of margin after the size.
    let size_room = if size.is_empty() { 0 } else { size.width() + 2 };
    let name_room = width.saturating_sub(3 + size_room + 1);
    let name = fit_middle(&name, name_room);
    let gap = width.saturating_sub(3 + name.width() + size.width() + 1);
    format!(" {mark} {name}{}{size} ", " ".repeat(gap))
}

/// Where the hardware cursor goes: after the filter text, on the filter line. `None` unless the
/// filter line is open.
pub fn cursor_position(app: &App, areas: &Areas) -> Option<Position> {
    let view = file_picker::view(app).filter(|v| v.filtering)?;
    let (_, inner) = panel(areas);
    if inner.width == 0 || inner.height < 2 {
        return None;
    }
    let typed = sanitize_line(&view.filter).width();
    let x = inner.x + u16::try_from(PROMPT.width() + typed).unwrap_or(u16::MAX);
    Some(Position::new(x.min(inner.x + inner.width - 1), inner.y + 1))
}

/// Draw the picker when it is open.
pub fn render(frame: &mut Frame, areas: &Areas, app: &App) {
    let Some(view) = file_picker::view(app) else {
        return;
    };
    let theme = &app.theme;
    let (area, inner) = panel(areas);
    frame.render_widget(Clear, area);

    let title = " Attach files ";
    let hint = " hjkl  Space mark  / filter  o dialog ";
    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.picker_border)
        .title(Span::styled(title, theme.picker_title));
    if usize::from(area.width) >= title.width() + hint.width() + 4 {
        block =
            block.title_bottom(Line::from(Span::styled(hint, theme.picker_hint)).right_aligned());
    }
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let width = usize::from(inner.width);
    let visible = usize::from(inner.height).saturating_sub(HEADER_ROWS);
    let mut lines: Vec<Line<'static>> = Vec::new();

    // The directory, with what is marked and whether hidden entries show.
    let mut tags = String::new();
    if view.show_hidden {
        tags.push_str(" [hidden]");
    }
    if view.marked > 0 {
        tags.push_str(&format!(" [{} marked]", view.marked));
    }
    let dir_room = width.saturating_sub(tags.width() + 1);
    let dir = fit_middle(&sanitize_line(&view.dir), dir_room);
    lines.push(Line::from(vec![
        Span::styled(format!(" {dir}"), theme.picker_title),
        Span::styled(tags, theme.picker_hint),
    ]));

    // The filter line: the text, or what `/` does while there is none.
    if view.filtering || !view.filter.is_empty() {
        let typed = sanitize_line(&view.filter).into_owned();
        let typed = fit_author(&typed, width.saturating_sub(PROMPT.width())).into_owned();
        lines.push(Line::from(vec![
            Span::styled(PROMPT, theme.picker_item),
            Span::styled(typed, theme.picker_input),
        ]));
    } else {
        lines.push(Line::from(Span::styled(
            " press / to filter".to_string(),
            theme.picker_hint,
        )));
    }

    let start = window_start(view.selected, visible, view.rows.len());
    if view.rows.is_empty() {
        let text = if view.unreadable {
            "cannot read this directory"
        } else if view.filter.is_empty() {
            "empty directory"
        } else {
            "no matching entries"
        };
        lines.push(Line::from(Span::styled(
            fit_author(&format!(" {text}"), width).into_owned(),
            theme.picker_hint,
        )));
    }
    for (i, row) in view.rows.iter().enumerate().skip(start).take(visible) {
        let style: Style = if i == view.selected {
            theme.picker_item.patch(theme.picker_selected)
        } else {
            theme.picker_item
        };
        lines.push(Line::from(Span::styled(row_text(row, width), style)));
    }
    if view.truncated && lines.len() < usize::from(inner.height) {
        lines.push(Line::from(Span::styled(
            fit_author(" more entries than are listed", width).into_owned(),
            theme.picker_hint,
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);
    if let Some(position) = cursor_position(app, areas) {
        frame.set_cursor_position(position);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{app_80x24, press, render_to_string};
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rockettui-test-uipicker-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn picker_app(tag: &str) -> (PathBuf, App) {
        let dir = temp_dir(tag);
        std::fs::create_dir(dir.join("Documents")).unwrap();
        std::fs::write(dir.join("report.pdf"), vec![0u8; 2150]).unwrap();
        std::fs::write(dir.join("notes.txt"), b"hello").unwrap();
        std::fs::write(dir.join("photo.png"), vec![0u8; 3 * 1024 * 1024]).unwrap();
        let mut app = app_80x24();
        app.attach.home = Some(dir.clone());
        app.attach.start_dir = Some(dir.clone());
        (dir, app)
    }

    #[test]
    fn nothing_is_drawn_while_closed() {
        let (_, app) = picker_app("closed");
        assert!(!render_to_string(&app, 80, 24).contains("Attach files"));
    }

    #[test]
    fn the_picker_lists_the_directory_with_sizes_and_marks() {
        let (_, mut app) = picker_app("list");
        press(&mut app, "i<C-o>jj ");
        let out = render_to_string(&app, 80, 24);
        assert!(
            out.contains("Attach files") && out.contains("[1 marked]"),
            "{out}"
        );
        assert!(
            out.contains("Documents/") && out.contains("2.1 KiB"),
            "{out}"
        );
        assert!(
            out.contains("* photo.png") || out.contains("* notes.txt"),
            "{out}"
        );
        insta::assert_snapshot!(out);
    }

    #[test]
    fn the_filter_line_shows_its_text() {
        let (_, mut app) = picker_app("filter");
        press(&mut app, "i<C-o>/rep");
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("/ rep") && out.contains("report.pdf"), "{out}");
        assert!(!out.contains("notes.txt"), "{out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn an_empty_or_unreadable_directory_says_so() {
        let (dir, mut app) = picker_app("empty");
        press(&mut app, "i<C-o>/zzz<CR>");
        assert!(render_to_string(&app, 80, 24).contains("no matching entries"));
        press(&mut app, "/<Esc>");
        app.attach
            .picker
            .as_mut()
            .unwrap()
            .go_to_for_test(dir.join("nope"));
        assert!(render_to_string(&app, 80, 24).contains("cannot read this directory"));
    }

    #[test]
    fn hostile_names_are_sanitized_and_long_ones_cut() {
        let (dir, mut app) = picker_app("hostile");
        std::fs::write(dir.join("a\u{1b}[2Jb\u{7}.txt"), b"x").unwrap();
        std::fs::write(dir.join(format!("{}.txt", "n".repeat(200))), b"x").unwrap();
        press(&mut app, "i<C-o>");
        let out = render_to_string(&app, 80, 24);
        assert!(!out.contains('\u{1b}') && !out.contains('\u{7}'), "{out:?}");
        assert!(out.contains('\u{2026}'), "{out}");
        for line in out.lines() {
            assert!(line.width() <= 80, "{line}");
        }
    }

    #[test]
    fn no_size_panics_with_the_picker_open() {
        let (_, mut app) = picker_app("sizes");
        press(&mut app, "i<C-o>/r");
        for (w, h) in [(80, 24), (40, 10), (20, 5), (10, 3), (1, 1), (200, 60)] {
            let _ = render_to_string(&app, w, h);
        }
    }
}
