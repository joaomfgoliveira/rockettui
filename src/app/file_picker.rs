//! The file picker (`attach_file`, `<C-o>` in Insert mode): a popup that lists one directory, to
//! walk the filesystem with Vim keys and choose the files to attach to the draft (`file-attach`).
//!
//! Like the room switcher it is state on `App`, not a mode: while it is open the reducer hands it
//! every key. Unlike the switcher it has two states, as Vim does. Navigating, `h` `j` `k` `l` and
//! `.` are commands; after `/` every printable key is text of the filter, so the letters of a file
//! name can be typed. The listing is read when a directory is entered, not on every draw.
//!
//! Local, small filesystem reads on the reducer thread (a directory listing, a stat); nothing is
//! sent anywhere. Paths and the filter are the user's own text: `Debug` prints lengths only.

use crate::app::{App, MAX_CMDLINE, StatusMsg};
use crate::attach::ChooseError;
use crate::attach::{Entry, Listing};
use crate::effect::Effect;
use crate::input::key::Chord;
use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

/// The open picker.
#[derive(Clone, PartialEq, Eq)]
pub struct Picker {
    /// The directory listed.
    dir: PathBuf,
    listing: Listing,
    show_hidden: bool,
    filter: String,
    /// The filter line is open: every printable key is text.
    filtering: bool,
    /// Index into the visible entries.
    selected: usize,
    /// The files marked with `Space`, as full paths, in the order marked.
    marked: Vec<PathBuf>,
}

/// Redacting `Debug`: paths and the filter are never printed, only counts.
impl std::fmt::Debug for Picker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picker")
            .field("dir_len", &self.dir.as_os_str().len())
            .field("entries", &self.listing.entries.len())
            .field("filter_len", &self.filter.chars().count())
            .field("filtering", &self.filtering)
            .field("selected", &self.selected)
            .field("marked", &self.marked.len())
            .finish()
    }
}

/// One row the drawer shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub marked: bool,
}

/// What the drawer shows for the open picker, derived from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    /// The directory, with the home directory written as `~`.
    pub dir: String,
    pub rows: Vec<Row>,
    /// Index into `rows`, in range when there are any.
    pub selected: usize,
    pub filter: String,
    pub filtering: bool,
    pub show_hidden: bool,
    pub marked: usize,
    /// More entries than the listing holds.
    pub truncated: bool,
    /// The directory could not be read.
    pub unreadable: bool,
}

/// True when `needle` occurs in `hay` in order, with anything between, ignoring case.
fn matches_filter(name: &str, filter: &str) -> bool {
    let mut hay = name.chars().flat_map(char::to_lowercase);
    filter
        .chars()
        .flat_map(char::to_lowercase)
        .all(|c| hay.any(|h| h == c))
}

impl Picker {
    fn new(dir: PathBuf) -> Self {
        let mut picker = Picker {
            dir,
            listing: Listing {
                entries: Vec::new(),
                truncated: false,
                unreadable: false,
            },
            show_hidden: false,
            filter: String::new(),
            filtering: false,
            selected: 0,
            marked: Vec::new(),
        };
        picker.reload();
        picker
    }

    fn reload(&mut self) {
        self.listing = crate::attach::list_dir(&self.dir, self.show_hidden);
    }

    /// The entries the filter lets through.
    fn visible(&self) -> Vec<&Entry> {
        self.listing
            .entries
            .iter()
            .filter(|e| self.filter.is_empty() || matches_filter(&e.name, &self.filter))
            .collect()
    }

    fn selected_entry(&self) -> Option<&Entry> {
        self.visible().get(self.selected).copied()
    }

    fn path_of(&self, entry: &Entry) -> PathBuf {
        self.dir.join(&entry.name)
    }

    /// Go into `dir` without a key, for the tests of the drawing.
    #[cfg(test)]
    pub fn go_to_for_test(&mut self, dir: PathBuf) {
        self.go_to(dir);
    }

    fn clamp(&mut self) {
        let last = self.visible().len().saturating_sub(1);
        self.selected = self.selected.min(last);
    }

    /// Go into `dir`: the filter and the selection start over.
    fn go_to(&mut self, dir: PathBuf) {
        self.dir = dir;
        self.filter.clear();
        self.filtering = false;
        self.selected = 0;
        self.reload();
    }
}

/// `attach_file`: open the picker. It changes neither the mode, the draft nor the open room. It
/// starts where it was last left in this session, or where the app was started, or in the home
/// directory when that place is gone.
pub fn open(app: &mut App) {
    if app.editing.is_some() {
        app.status_msg = Some(StatusMsg::Error(
            "An edited message cannot hold a file".to_string(),
        ));
        return;
    }
    let usable = |dir: &Option<PathBuf>| dir.clone().filter(|d| d.is_dir());
    let state = &app.attach;
    let dir = usable(&state.last_dir)
        .or_else(|| {
            // A start directory that is gone is not replaced by the last one, which was checked.
            usable(&state.start_dir)
        })
        .or_else(|| usable(&state.home))
        .unwrap_or_else(|| PathBuf::from("/"));
    app.matcher.reset();
    app.attach.picker = Some(Picker::new(dir));
}

/// Close the picker and remember where it was.
fn close(app: &mut App) {
    if let Some(picker) = app.attach.picker.take() {
        app.attach.last_dir = Some(picker.dir);
    }
}

/// What the drawer shows now, `None` when the picker is closed.
pub fn view(app: &App) -> Option<View> {
    let picker = app.attach.picker.as_ref()?;
    let rows: Vec<Row> = picker
        .visible()
        .into_iter()
        .map(|e| Row {
            name: e.name.clone(),
            is_dir: e.is_dir,
            size: e.size,
            marked: !e.is_dir && picker.marked.contains(&picker.path_of(e)),
        })
        .collect();
    let dir = match app
        .attach
        .home
        .as_deref()
        .and_then(|h| picker.dir.strip_prefix(h).ok())
    {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", rest.display()),
        None => picker.dir.display().to_string(),
    };
    Some(View {
        dir,
        selected: picker.selected.min(rows.len().saturating_sub(1)),
        rows,
        filter: picker.filter.clone(),
        filtering: picker.filtering,
        show_hidden: picker.show_hidden,
        marked: picker.marked.len(),
        truncated: picker.listing.truncated,
        unreadable: picker.listing.unreadable,
    })
}

/// A key while the picker is open: it never reaches the keymap.
pub fn key(app: &mut App, chord: Chord) {
    let Some(picker) = app.attach.picker.as_ref() else {
        return;
    };
    let filtering = picker.filtering;
    let ctrl = |c: char| chord.code == KeyCode::Char(c) && chord.mods == KeyModifiers::CONTROL;
    let plain = |c: char| chord.code == KeyCode::Char(c) && chord.mods.is_empty();
    // `<C-c>` leaves from either state, so nothing can lock the user in.
    if ctrl('c') {
        close(app);
        return;
    }
    // The keys that move the selection work on the filter line too.
    if ctrl('n') || ctrl('j') || chord.code == KeyCode::Down || (!filtering && plain('j')) {
        move_selection(app, true);
        return;
    }
    if ctrl('p') || ctrl('k') || chord.code == KeyCode::Up || (!filtering && plain('k')) {
        move_selection(app, false);
        return;
    }
    if filtering {
        filter_key(app, chord);
        return;
    }
    let esc = chord.code == KeyCode::Esc && chord.mods.is_empty();
    if esc {
        close(app);
    } else if chord.code == KeyCode::Enter {
        choose(app);
    } else if plain('l') || chord.code == KeyCode::Right {
        enter_directory(app);
    } else if plain('h') || chord.code == KeyCode::Left || chord.code == KeyCode::Backspace {
        parent(app);
    } else if plain('.') {
        toggle_hidden(app);
    } else if plain('o') {
        open_chooser(app);
    } else if plain('/') {
        if let Some(p) = app.attach.picker.as_mut() {
            p.filtering = true;
        }
    } else if plain(' ') {
        mark(app);
    }
}

/// A key on the filter line: text, with the few keys that end or clear it.
fn filter_key(app: &mut App, chord: Chord) {
    let Some(picker) = app.attach.picker.as_mut() else {
        return;
    };
    if chord.code == KeyCode::Esc && chord.mods.is_empty() {
        picker.filtering = false;
        picker.filter.clear();
        picker.selected = 0;
    } else if chord.code == KeyCode::Enter {
        picker.filtering = false;
    } else if chord.code == KeyCode::Backspace {
        picker.filter.pop();
        picker.selected = 0;
    } else if chord.code == KeyCode::Char('u') && chord.mods == KeyModifiers::CONTROL {
        picker.filter.clear();
        picker.selected = 0;
    } else if let KeyCode::Char(c) = chord.code
        && chord.mods.is_empty()
        && !c.is_control()
        && picker.filter.chars().count() < MAX_CMDLINE
    {
        picker.filter.push(c);
        picker.selected = 0;
    }
}

/// `o`: show the system's file chooser, opened on the folder being listed. The files picked there
/// become chips and the picker closes; cancelling the chooser leaves the picker as it was.
fn open_chooser(app: &mut App) {
    if app.attach.chooser_open {
        app.status_msg = Some(StatusMsg::Info(
            "the file chooser is already open".to_string(),
        ));
        return;
    }
    let Some(picker) = app.attach.picker.as_ref() else {
        return;
    };
    let dir = crate::effect::FolderPath::new(picker.dir.clone());
    app.attach.chooser_open = true;
    app.status_msg = Some(StatusMsg::Info("opening the file chooser...".to_string()));
    app.effects.push(Effect::ChooseFiles { dir });
}

/// The chooser answered: attach what was picked, or say why nothing was.
pub fn on_files_chosen(app: &mut App, result: Result<Vec<std::path::PathBuf>, ChooseError>) {
    app.attach.chooser_open = false;
    match result {
        Ok(paths) if paths.is_empty() => app.status_msg = None,
        Ok(paths) => {
            close(app);
            attach_all(app, &paths);
        }
        Err(ChooseError::NoChooser) => {
            app.status_msg = Some(StatusMsg::Error(
                "no file chooser found: install zenity or kdialog".to_string(),
            ));
        }
        Err(ChooseError::Failed) => {
            app.status_msg = Some(StatusMsg::Error("the file chooser failed".to_string()));
        }
    }
}

/// A paste: into the filter line when it is open, otherwise nothing.
pub fn paste(app: &mut App, text: &str) {
    let Some(picker) = app.attach.picker.as_mut().filter(|p| p.filtering) else {
        return;
    };
    let room = MAX_CMDLINE.saturating_sub(picker.filter.chars().count());
    picker.filter.extend(
        crate::ui::sanitize::sanitize_line(text)
            .chars()
            .filter(|c| !c.is_control())
            .take(room),
    );
    picker.selected = 0;
}

fn move_selection(app: &mut App, down: bool) {
    let Some(picker) = app.attach.picker.as_mut() else {
        return;
    };
    let last = picker.visible().len().saturating_sub(1);
    picker.selected = if down {
        (picker.selected + 1).min(last)
    } else {
        picker.selected.saturating_sub(1)
    };
}

/// `l` or `Right` on a directory: go into it. On a file nothing happens.
fn enter_directory(app: &mut App) {
    let Some(picker) = app.attach.picker.as_mut() else {
        return;
    };
    let Some(entry) = picker.selected_entry().filter(|e| e.is_dir) else {
        return;
    };
    let target = picker.path_of(entry);
    picker.go_to(target);
}

/// `h`, `Left` or `Backspace`: go to the parent, with the directory just left selected.
fn parent(app: &mut App) {
    let Some(picker) = app.attach.picker.as_mut() else {
        return;
    };
    let Some(parent) = picker.dir.parent().map(Path::to_path_buf) else {
        return;
    };
    let came_from = picker
        .dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    picker.go_to(parent);
    if let Some(name) = came_from {
        select_named(picker, &name);
    }
}

fn select_named(picker: &mut Picker, name: &str) {
    if let Some(i) = picker.visible().iter().position(|e| e.name == name) {
        picker.selected = i;
    }
}

fn toggle_hidden(app: &mut App) {
    let Some(picker) = app.attach.picker.as_mut() else {
        return;
    };
    let keep = picker.selected_entry().map(|e| e.name.clone());
    picker.show_hidden = !picker.show_hidden;
    picker.reload();
    picker.selected = 0;
    if let Some(name) = keep {
        select_named(picker, &name);
    }
    picker.clamp();
}

fn error(app: &mut App, text: &str) {
    app.status_msg = Some(StatusMsg::Error(text.to_string()));
}

/// `Space` on a file: mark or unmark it and move down. A file the checks refuse is not marked.
fn mark(app: &mut App) {
    let room = app.input.chip_room();
    let Some(picker) = app.attach.picker.as_mut() else {
        return;
    };
    let Some(entry) = picker.selected_entry().filter(|e| !e.is_dir) else {
        return;
    };
    let path = picker.path_of(entry);
    if let Some(at) = picker.marked.iter().position(|m| *m == path) {
        picker.marked.remove(at);
    } else if let Err(why) = crate::attach::resolve_path(&path) {
        error(app, why.message());
        return;
    } else if picker.marked.len() >= room {
        let text = format!(
            "At most {} attachments in a message",
            crate::app::input_buf::MAX_CHIPS
        );
        error(app, &text);
        return;
    } else {
        picker.marked.push(path);
    }
    move_selection(app, true);
}

/// `Enter`: on a directory go into it; on a file attach it, or every marked file when some are
/// marked, and close the picker.
fn choose(app: &mut App) {
    let Some(picker) = app.attach.picker.as_ref() else {
        return;
    };
    let Some(entry) = picker.selected_entry() else {
        return;
    };
    if entry.is_dir {
        enter_directory(app);
        return;
    }
    let paths = if picker.marked.is_empty() {
        vec![picker.path_of(entry)]
    } else {
        picker.marked.clone()
    };
    close(app);
    attach_all(app, &paths);
}

/// Put each file in the draft, in order. One status line says what happened.
fn attach_all(app: &mut App, paths: &[PathBuf]) {
    let mut added = 0;
    let mut failure = None;
    for path in paths {
        let result = crate::attach::resolve_path(path)
            .map_err(|why| why.message().to_string())
            .and_then(|file| crate::app::attach::add_file(app, file));
        match result {
            Ok(()) => added += 1,
            Err(text) => failure = Some(text),
        }
    }
    if let Some(text) = failure {
        app.status_msg = Some(StatusMsg::Error(text));
    } else if added > 1 {
        app.status_msg = Some(StatusMsg::Info(format!("Attached {added} files")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Mode;
    use crate::test_util::{app_80x24, press};

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rockettui-test-picker-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A tree: `docs/` (with `inner.txt`), `a.txt`, `b.txt`, `hello.log`, `.hidden`.
    fn tree(tag: &str) -> (PathBuf, App) {
        let dir = temp_dir(tag);
        std::fs::create_dir(dir.join("docs")).unwrap();
        std::fs::write(dir.join("docs").join("inner.txt"), b"i").unwrap();
        for name in ["a.txt", "b.txt", "hello.log", ".hidden"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let mut app = app_80x24();
        app.attach.home = Some(dir.clone());
        app.attach.start_dir = Some(dir.clone());
        (dir, app)
    }

    fn open_picker(app: &mut App) {
        press(app, "i<C-o>");
    }

    fn names(app: &App) -> Vec<String> {
        view(app)
            .unwrap()
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect()
    }

    fn selected(app: &App) -> String {
        let v = view(app).unwrap();
        v.rows[v.selected].name.clone()
    }

    fn chips(app: &App) -> Vec<String> {
        app.input
            .attachments()
            .iter()
            .map(|(_, a)| match a {
                crate::attach::Attachment::File(f) => f.name().to_string(),
                crate::attach::Attachment::Image(_) => "image".to_string(),
            })
            .collect()
    }

    fn error(app: &App) -> String {
        match &app.status_msg {
            Some(StatusMsg::Error(text)) => text.clone(),
            _ => panic!("expected an error status"),
        }
    }

    #[test]
    fn it_opens_over_insert_mode_and_lists_directories_first_without_hidden_files() {
        let (_, mut app) = tree("open");
        open_picker(&mut app);
        assert_eq!(app.mode, Mode::Insert, "the mode is unchanged");
        assert!(app.input.is_empty());
        assert_eq!(names(&app), ["docs", "a.txt", "b.txt", "hello.log"]);
        assert_eq!(view(&app).unwrap().dir, "~");
        assert_eq!(selected(&app), "docs");
    }

    #[test]
    fn jk_and_the_arrows_move_and_stop_at_the_ends() {
        let (_, mut app) = tree("move");
        open_picker(&mut app);
        press(&mut app, "k");
        assert_eq!(selected(&app), "docs");
        press(&mut app, "jj");
        assert_eq!(selected(&app), "b.txt");
        press(&mut app, "<Down><Down><Down><Down>");
        assert_eq!(selected(&app), "hello.log");
        press(&mut app, "<Up><C-k>");
        assert_eq!(selected(&app), "a.txt");
        press(&mut app, "<C-j><C-n><C-p>");
        assert_eq!(selected(&app), "b.txt");
    }

    #[test]
    fn l_enters_a_directory_and_h_leaves_it_with_the_directory_selected() {
        let (_, mut app) = tree("dirs");
        open_picker(&mut app);
        press(&mut app, "l");
        assert_eq!(names(&app), ["inner.txt"]);
        assert_eq!(view(&app).unwrap().dir, "~/docs");
        press(&mut app, "h");
        assert_eq!(view(&app).unwrap().dir, "~");
        assert_eq!(selected(&app), "docs");
        press(&mut app, "l<Left>");
        assert_eq!(view(&app).unwrap().dir, "~");
        press(&mut app, "<Right><BS>");
        assert_eq!(view(&app).unwrap().dir, "~");
        // `l` on a file does nothing.
        press(&mut app, "jl");
        assert_eq!(selected(&app), "a.txt");
    }

    #[test]
    fn the_root_has_no_parent_and_an_unreadable_directory_can_be_left() {
        let (dir, mut app) = tree("root");
        open_picker(&mut app);
        app.attach
            .picker
            .as_mut()
            .unwrap()
            .go_to(PathBuf::from("/"));
        press(&mut app, "hh");
        assert_eq!(view(&app).unwrap().dir, "/");
        app.attach.picker.as_mut().unwrap().go_to(dir.join("nope"));
        let v = view(&app).unwrap();
        assert!(v.rows.is_empty() && v.unreadable);
        press(&mut app, "h");
        assert_eq!(view(&app).unwrap().dir, "~");
    }

    #[test]
    fn a_dot_shows_and_hides_hidden_entries_and_keeps_the_selection() {
        let (_, mut app) = tree("hidden");
        open_picker(&mut app);
        press(&mut app, "jj");
        press(&mut app, ".");
        assert_eq!(
            names(&app),
            ["docs", ".hidden", "a.txt", "b.txt", "hello.log"]
        );
        assert_eq!(selected(&app), "b.txt");
        press(&mut app, ".");
        assert_eq!(names(&app), ["docs", "a.txt", "b.txt", "hello.log"]);
    }

    #[test]
    fn the_slash_opens_a_filter_where_navigation_letters_are_text() {
        let (_, mut app) = tree("filter");
        open_picker(&mut app);
        press(&mut app, "/hello.log");
        let v = view(&app).unwrap();
        assert_eq!(v.filter, "hello.log");
        assert!(v.filtering);
        assert_eq!(names(&app), ["hello.log"]);
        assert_eq!(v.dir, "~", "the letters did not move the directory");
        press(&mut app, "<C-u>/");
        assert_eq!(
            view(&app).unwrap().filter,
            "/",
            "a slash is text on the line"
        );
        press(&mut app, "<C-u>");
        press(&mut app, "txt");
        assert_eq!(names(&app), ["a.txt", "b.txt"]);
        press(&mut app, "<BS>");
        assert_eq!(view(&app).unwrap().filter, "tx");
    }

    #[test]
    fn the_filter_ignores_case_and_matches_a_subsequence() {
        let (_, mut app) = tree("subseq");
        open_picker(&mut app);
        press(&mut app, "/HLG");
        assert_eq!(names(&app), ["hello.log"]);
    }

    #[test]
    fn enter_keeps_the_filter_and_esc_clears_it() {
        let (_, mut app) = tree("filterend");
        open_picker(&mut app);
        press(&mut app, "/txt<CR>");
        let v = view(&app).unwrap();
        assert!(!v.filtering);
        assert_eq!(names(&app), ["a.txt", "b.txt"]);
        press(&mut app, "j");
        assert_eq!(selected(&app), "b.txt");
        press(&mut app, "/<Esc>");
        assert_eq!(names(&app), ["docs", "a.txt", "b.txt", "hello.log"]);
        assert!(view(&app).unwrap().filter.is_empty());
        assert!(
            app.attach.picker.is_some(),
            "Esc on the line does not close the picker"
        );
    }

    #[test]
    fn the_arrows_move_the_selection_while_filtering() {
        let (_, mut app) = tree("filtermove");
        open_picker(&mut app);
        press(&mut app, "/txt<Down>");
        assert_eq!(selected(&app), "b.txt");
        press(&mut app, "<Up>");
        assert_eq!(selected(&app), "a.txt");
    }

    #[test]
    fn entering_or_leaving_a_directory_clears_the_filter() {
        let (_, mut app) = tree("filterdir");
        open_picker(&mut app);
        press(&mut app, "/doc<CR>l");
        assert_eq!(view(&app).unwrap().filter, "");
        assert_eq!(names(&app), ["inner.txt"]);
        press(&mut app, "/in<CR>h");
        assert_eq!(view(&app).unwrap().filter, "");
        assert_eq!(names(&app).len(), 4);
    }

    #[test]
    fn a_paste_goes_to_the_filter_line_only_when_it_is_open() {
        let (_, mut app) = tree("paste");
        open_picker(&mut app);
        crate::app::update::update(&mut app, crate::action::Action::Paste("hello".to_string()));
        assert_eq!(view(&app).unwrap().filter, "");
        press(&mut app, "/");
        crate::app::update::update(
            &mut app,
            crate::action::Action::Paste("hel\nlo".to_string()),
        );
        assert_eq!(view(&app).unwrap().filter, "hel lo");
        assert!(app.input.is_empty(), "nothing reached the draft");
    }

    #[test]
    fn enter_on_a_file_attaches_it_and_closes_the_picker() {
        let (_, mut app) = tree("choose");
        open_picker(&mut app);
        press(&mut app, "j<CR>");
        assert!(app.attach.picker.is_none());
        assert_eq!(chips(&app), ["a.txt"]);
        assert_eq!(app.mode, Mode::Insert);
    }

    #[test]
    fn enter_on_a_directory_goes_into_it() {
        let (_, mut app) = tree("enterdir");
        open_picker(&mut app);
        press(&mut app, "<CR>");
        assert_eq!(view(&app).unwrap().dir, "~/docs");
        assert!(app.input.attachments().is_empty());
    }

    #[test]
    fn space_marks_files_and_enter_attaches_the_marked_ones_in_order() {
        let (_, mut app) = tree("marks");
        open_picker(&mut app);
        press(&mut app, "jj ");
        let v = view(&app).unwrap();
        assert!(v.rows[2].marked && v.marked == 1);
        assert_eq!(selected(&app), "hello.log", "Space moves down");
        press(&mut app, "kk ");
        assert_eq!(view(&app).unwrap().marked, 2);
        press(&mut app, "<CR>");
        assert!(app.attach.picker.is_none());
        assert_eq!(chips(&app), ["b.txt", "a.txt"], "in the order marked");
        assert!(matches!(&app.status_msg, Some(StatusMsg::Info(t)) if t == "Attached 2 files"));
    }

    #[test]
    fn space_on_a_marked_file_unmarks_it_and_on_a_directory_does_nothing() {
        let (_, mut app) = tree("unmark");
        open_picker(&mut app);
        press(&mut app, " ");
        assert_eq!(view(&app).unwrap().marked, 0);
        press(&mut app, "j k ");
        assert_eq!(view(&app).unwrap().marked, 0, "marked then unmarked");
    }

    #[test]
    fn a_refused_file_is_not_marked_and_says_why() {
        let (dir, mut app) = tree("refused");
        std::fs::File::create(dir.join("big.bin"))
            .unwrap()
            .set_len(crate::attach::MAX_FILE_BYTES + 1)
            .unwrap();
        std::fs::write(dir.join("empty.txt"), b"").unwrap();
        open_picker(&mut app);
        press(&mut app, "/big<CR> ");
        assert_eq!(error(&app), "File is too large (20 MiB at most)");
        assert_eq!(view(&app).unwrap().marked, 0);
        press(&mut app, "/<Esc>/empty<CR> ");
        assert_eq!(error(&app), "File is empty");
        press(&mut app, "<CR>");
        assert!(app.input.attachments().is_empty(), "nothing was attached");
        assert_eq!(error(&app), "File is empty");
    }

    #[test]
    fn marking_stops_at_the_room_left_in_the_draft() {
        let (dir, mut app) = tree("limit");
        for i in 0..6 {
            std::fs::write(dir.join(format!("f{i}.dat")), b"x").unwrap();
        }
        open_picker(&mut app);
        press(&mut app, "/dat<CR>");
        press(&mut app, "     ");
        assert_eq!(view(&app).unwrap().marked, 5);
        press(&mut app, " ");
        assert_eq!(error(&app), "At most 5 attachments in a message");
        assert_eq!(view(&app).unwrap().marked, 5);
    }

    #[test]
    fn escape_and_ctrl_c_close_without_changing_the_draft_or_quitting() {
        let (_, mut app) = tree("close");
        open_picker(&mut app);
        app.input.insert_str("keep");
        press(&mut app, "<Esc>");
        assert!(app.attach.picker.is_none() && !app.should_quit);
        assert_eq!(app.input.text(), "keep");
        assert_eq!(app.mode, Mode::Insert);
        open_picker(&mut app);
        press(&mut app, "/ab<C-c>");
        assert!(app.attach.picker.is_none() && !app.should_quit);
        assert!(app.input.attachments().is_empty());
    }

    #[test]
    fn it_reopens_where_it_was_left_and_falls_back_to_home_when_that_is_gone() {
        let (dir, mut app) = tree("reopen");
        open_picker(&mut app);
        press(&mut app, "l<Esc>");
        open_picker(&mut app);
        assert_eq!(view(&app).unwrap().dir, "~/docs");
        press(&mut app, "<Esc>");
        std::fs::remove_dir_all(dir.join("docs")).unwrap();
        open_picker(&mut app);
        assert_eq!(
            view(&app).unwrap().dir,
            "~",
            "home, as the last place is gone"
        );
    }

    #[test]
    fn it_starts_in_the_start_directory_the_first_time() {
        let (dir, mut app) = tree("start");
        app.attach.home = None;
        open_picker(&mut app);
        assert_eq!(view(&app).unwrap().dir, dir.display().to_string());
    }

    #[test]
    fn it_does_not_open_while_a_message_is_being_edited() {
        let (_, mut app) = tree("editing");
        app.editing = Some(crate::app::edit::Editing::test_stub());
        open_picker(&mut app);
        assert!(app.attach.picker.is_none());
        assert_eq!(error(&app), "An edited message cannot hold a file");
    }

    fn chosen(app: &mut App, paths: &[&std::path::Path]) {
        let paths = paths.iter().map(|p| p.to_path_buf()).collect();
        crate::app::update::update(app, crate::action::Action::FilesChosen(Ok(paths)));
    }

    #[test]
    fn o_asks_for_the_system_chooser_on_the_listed_folder_and_the_picker_stays() {
        let (dir, mut app) = tree("chooser");
        open_picker(&mut app);
        press(&mut app, "l");
        app.effects.clear();
        press(&mut app, "o");
        assert!(app.attach.picker.is_some() && app.attach.chooser_open);
        match app.effects.as_slice() {
            [Effect::ChooseFiles { dir: shown }] => assert_eq!(shown.as_path(), dir.join("docs")),
            other => panic!("expected one ChooseFiles, got {} effects", other.len()),
        }
        // A second press while it is on screen starts nothing more.
        app.effects.clear();
        press(&mut app, "o");
        assert!(app.effects.is_empty());
    }

    #[test]
    fn the_files_picked_in_the_chooser_become_chips_and_the_picker_closes() {
        let (dir, mut app) = tree("chosen");
        open_picker(&mut app);
        press(&mut app, "o");
        chosen(
            &mut app,
            &[&dir.join("b.txt"), &dir.join("docs").join("inner.txt")],
        );
        assert!(!app.attach.chooser_open);
        assert!(app.attach.picker.is_none());
        assert_eq!(chips(&app), ["b.txt", "inner.txt"]);
        assert!(matches!(&app.status_msg, Some(StatusMsg::Info(t)) if t == "Attached 2 files"));
        assert_eq!(
            app.attach.last_dir.as_deref(),
            Some(dir.as_path()),
            "the picker remembers where it was"
        );
    }

    #[test]
    fn cancelling_the_chooser_changes_nothing() {
        let (_, mut app) = tree("cancel");
        open_picker(&mut app);
        press(&mut app, "o");
        chosen(&mut app, &[]);
        assert!(!app.attach.chooser_open);
        assert!(app.attach.picker.is_some());
        assert!(app.input.attachments().is_empty());
        assert!(app.status_msg.is_none());
    }

    #[test]
    fn a_path_the_checks_refuse_is_not_attached_and_says_why() {
        let (dir, mut app) = tree("chosen-refused");
        open_picker(&mut app);
        press(&mut app, "o");
        chosen(&mut app, &[&dir.join("docs"), &dir.join("gone.txt")]);
        assert!(app.input.attachments().is_empty());
        assert_eq!(error(&app), "Not a file");
    }

    #[test]
    fn a_missing_or_failing_chooser_is_said_in_fixed_words() {
        for (why, text) in [
            (
                ChooseError::NoChooser,
                "no file chooser found: install zenity or kdialog",
            ),
            (ChooseError::Failed, "the file chooser failed"),
        ] {
            let (_, mut app) = tree("chooser-error");
            open_picker(&mut app);
            press(&mut app, "o");
            crate::app::update::update(&mut app, crate::action::Action::FilesChosen(Err(why)));
            assert_eq!(error(&app), text);
            assert!(!app.attach.chooser_open && app.attach.picker.is_some());
        }
    }

    #[test]
    fn o_is_text_on_the_filter_line_and_asks_for_nothing() {
        let (_, mut app) = tree("chooser-filter");
        open_picker(&mut app);
        app.effects.clear();
        press(&mut app, "/o");
        assert_eq!(view(&app).unwrap().filter, "o");
        assert!(app.effects.is_empty() && !app.attach.chooser_open);
    }

    #[test]
    fn the_effect_and_the_answer_print_no_path() {
        let effect = Effect::ChooseFiles {
            dir: crate::effect::FolderPath::new(PathBuf::from("/home/SECRETDIR")),
        };
        assert!(!format!("{effect:?}").contains("SECRET"));
        let answer = crate::action::Action::FilesChosen(Ok(vec![PathBuf::from(
            "/home/SECRETDIR/SECRETFILE",
        )]));
        assert!(!format!("{answer:?}").contains("SECRET"));
    }

    #[test]
    fn debug_prints_counts_only() {
        let (_, mut app) = tree("debug-SECRETDIR");
        open_picker(&mut app);
        press(&mut app, "/SECRETFILTER");
        let shown = format!("{:?}", app.attach.picker);
        assert!(
            !shown.contains("SECRET") && !shown.contains("rockettui"),
            "{shown}"
        );
    }
}
