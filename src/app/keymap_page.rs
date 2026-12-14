//! The keymap page (`:keymap`, the `keymap-page` spec): an overlay listing the actions of the
//! normal, insert and command modes with their keys, where keys are recorded, added, removed and
//! reset, and every change is saved to `keymap.toml` and applied to the running keymap.
//!
//! Like help it is a state (`App.keymap_page`), not a mode, and while it is open it takes every
//! key itself: its keys never go through the keymap, so no rebinding can lock the user out of it.
//! A save is an `Effect` (the file IO and the validator), answered by `Action::KeymapSaved` with the
//! text of the file; the reducer builds the keymap from it, which is pure, and swaps it in.

use crate::action::Action;
use crate::app::{App, Mode};
use crate::config::keymap::build;
use crate::config::keymap_edit::{Change, build_checked, keys_of};
use crate::config::settings::KeymapPreset;
use crate::effect::Effect;
use crate::input::actions::{ACTION_NAMES, action_from_name, name_of};
use crate::input::key::{Chord, format_keys};
use crate::input::keymap::Keymap;
use crate::input::trie::Lookup;
use crossterm::event::{KeyCode, KeyModifiers};

/// The tabs, in the order `Tab` visits them.
pub const TABS: [(Mode, &str); 3] = [
    (Mode::Normal, "normal"),
    (Mode::Insert, "insert"),
    (Mode::Command, "command"),
];

/// One action of a tab: its keys now, and whether they differ from the preset's.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: &'static str,
    pub action: Action,
    pub keys: Vec<Vec<Chord>>,
    pub customized: bool,
}

/// What the page shows under the list: a refusal or a note about the last change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub error: bool,
    pub text: String,
}

/// Keys being recorded for the action under the cursor.
#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    /// `a` records a key to add; `Enter` records the keys that replace the action's own.
    pub adding: bool,
    pub chords: Vec<Chord>,
}

#[derive(Debug)]
pub struct KeymapPage {
    pub tab: usize,
    /// Index into the visible rows of the tab.
    pub cursor: usize,
    /// Which of the row's keys `x` removes.
    pub key_cursor: usize,
    pub filter: String,
    /// True while the filter is being typed.
    pub typing: bool,
    pub recording: Option<Recording>,
    pub message: Option<Message>,
    /// The rows of each tab, in `TABS` order.
    pub rows: [Vec<Row>; 3],
    /// What the save in flight changes, so its answer can say what moved.
    pending: Option<(Mode, Action)>,
}

impl KeymapPage {
    pub fn mode(&self) -> Mode {
        TABS[self.tab].0
    }

    /// Indexes into `rows[tab]` of the rows the filter lets through.
    pub fn visible(&self) -> Vec<usize> {
        let wanted = self.filter.to_lowercase();
        self.rows[self.tab]
            .iter()
            .enumerate()
            .filter(|(_, row)| row.name.contains(&wanted))
            .map(|(i, _)| i)
            .collect()
    }

    /// The row under the cursor.
    pub fn row(&self) -> Option<&Row> {
        let at = *self.visible().get(self.cursor)?;
        self.rows[self.tab].get(at)
    }

    fn clamp(&mut self) {
        let shown = self.visible().len();
        self.cursor = self.cursor.min(shown.saturating_sub(1));
        let keys = self.row().map_or(0, |r| r.keys.len());
        self.key_cursor = self.key_cursor.min(keys.saturating_sub(1));
    }
}

/// The actions that make sense in `mode`: those the preset binds there, those bound there now, and
/// those no mode of the preset binds (they live on the normal tab).
fn applies(mode: Mode, action: &Action, preset: &Keymap, now: &Keymap) -> bool {
    let preset_here = !keys_of(preset, mode, action).is_empty();
    let preset_anywhere = TABS
        .iter()
        .any(|(m, _)| !keys_of(preset, *m, action).is_empty());
    preset_here
        || !keys_of(now, mode, action).is_empty()
        || (!preset_anywhere && mode == Mode::Normal)
}

/// The rows of `mode` for `keymap`, with the customized mark worked out against `preset`.
pub fn rows_for(keymap: &Keymap, preset: KeymapPreset, mode: Mode) -> Vec<Row> {
    let preset_map =
        build_checked(preset, None).unwrap_or_else(|_| crate::input::keymap::default_keymap());
    ACTION_NAMES
        .iter()
        .filter_map(|name| {
            let action = action_from_name(name)?;
            applies(mode, &action, &preset_map, keymap).then(|| {
                let keys = keys_of(keymap, mode, &action);
                let customized = keys != keys_of(&preset_map, mode, &action);
                Row {
                    name,
                    action,
                    keys,
                    customized,
                }
            })
        })
        .collect()
}

fn all_rows(app: &App) -> [Vec<Row>; 3] {
    let preset = app.settings.keymap_preset;
    TABS.map(|(mode, _)| rows_for(&app.keymap, preset, mode))
}

/// `:keymap`: open the page on the normal tab.
pub fn open(app: &mut App) {
    app.keymap_page = Some(KeymapPage {
        tab: 0,
        cursor: 0,
        key_cursor: 0,
        filter: String::new(),
        typing: false,
        recording: None,
        message: None,
        rows: all_rows(app),
        pending: None,
    });
}

/// Whether a recording has keys that the key timeout should end (the loop in `lib.rs` sets a
/// deadline while this is true).
pub fn recording_pending(app: &App) -> bool {
    app.keymap_page
        .as_ref()
        .and_then(|p| p.recording.as_ref())
        .is_some_and(|r| !r.chords.is_empty())
}

/// What a key asks the app to do beyond changing the page.
enum Intent {
    Nothing,
    Close,
    Save(Box<(Mode, Action, Change)>),
}

/// A key while the page is open.
pub fn key(app: &mut App, chord: Chord) {
    app.matcher.reset();
    let Some(page) = app.keymap_page.as_mut() else {
        return;
    };
    match handle(page, chord) {
        Intent::Nothing => {}
        Intent::Close => app.keymap_page = None,
        Intent::Save(request) => {
            let (mode, action, change) = *request;
            save(app, mode, action, change);
        }
    }
}

fn handle(page: &mut KeymapPage, chord: Chord) -> Intent {
    if chord.code == KeyCode::Char('c') && chord.mods == KeyModifiers::CONTROL {
        // Cancels a recording, or a filter being typed; otherwise closes, so it is always a way out.
        if page.recording.take().is_some() {
            return Intent::Nothing;
        }
        if page.typing {
            page.typing = false;
            page.filter.clear();
            page.clamp();
            return Intent::Nothing;
        }
        return Intent::Close;
    }
    if let Some(recording) = page.recording.as_mut() {
        recording.chords.push(chord);
        return Intent::Nothing;
    }
    if page.typing {
        typing_key(page, chord);
        return Intent::Nothing;
    }
    let plain = chord.mods.is_empty() || chord.mods == KeyModifiers::SHIFT;
    let shift_tab = chord.code == KeyCode::Tab && chord.mods == KeyModifiers::SHIFT;
    if shift_tab {
        switch_tab(page, TABS.len() - 1);
        return Intent::Nothing;
    }
    if !plain {
        return Intent::Nothing;
    }
    let shown = page.visible().len();
    match chord.code {
        KeyCode::Esc => {
            if page.filter.is_empty() {
                return Intent::Close;
            }
            page.filter.clear();
            page.cursor = 0;
        }
        KeyCode::Char('q') => return Intent::Close,
        KeyCode::Tab => switch_tab(page, 1),
        KeyCode::Char('j') | KeyCode::Down => move_cursor(page, page.cursor + 1),
        KeyCode::Char('k') | KeyCode::Up => move_cursor(page, page.cursor.saturating_sub(1)),
        KeyCode::Char('g') | KeyCode::Home => move_cursor(page, 0),
        KeyCode::Char('G') | KeyCode::End => move_cursor(page, shown.saturating_sub(1)),
        KeyCode::Char('l') | KeyCode::Right => {
            let keys = page.row().map_or(0, |r| r.keys.len());
            page.key_cursor = (page.key_cursor + 1).min(keys.saturating_sub(1));
        }
        KeyCode::Char('h') | KeyCode::Left => page.key_cursor = page.key_cursor.saturating_sub(1),
        KeyCode::Char('/') => {
            page.typing = true;
            page.message = None;
        }
        KeyCode::Enter | KeyCode::Char('a') => {
            if page.row().is_some() {
                page.message = None;
                page.recording = Some(Recording {
                    adding: chord.code == KeyCode::Char('a'),
                    chords: Vec::new(),
                });
            }
        }
        KeyCode::Char('x') => return remove_selected(page),
        KeyCode::Char('r') => return reset_row(page),
        _ => {}
    }
    page.clamp();
    Intent::Nothing
}

fn typing_key(page: &mut KeymapPage, chord: Chord) {
    match chord.code {
        KeyCode::Esc => {
            page.typing = false;
            page.filter.clear();
        }
        KeyCode::Enter => page.typing = false,
        KeyCode::Backspace => {
            page.filter.pop();
        }
        KeyCode::Char(c)
            if (chord.mods.is_empty() || chord.mods == KeyModifiers::SHIFT) && !c.is_control() =>
        {
            page.filter.push(c);
        }
        _ => {}
    }
    page.cursor = 0;
    page.clamp();
}

fn switch_tab(page: &mut KeymapPage, step: usize) {
    page.tab = (page.tab + step) % TABS.len();
    page.cursor = 0;
    page.key_cursor = 0;
    page.message = None;
    page.clamp();
}

fn move_cursor(page: &mut KeymapPage, to: usize) {
    page.cursor = to;
    page.key_cursor = 0;
    page.message = None;
}

fn remove_selected(page: &mut KeymapPage) -> Intent {
    let mode = page.mode();
    let Some(row) = page.row() else {
        return Intent::Nothing;
    };
    let Some(seq) = row.keys.get(page.key_cursor) else {
        page.message = Some(Message {
            error: false,
            text: "this action has no key to remove".to_string(),
        });
        return Intent::Nothing;
    };
    Intent::Save(Box::new((
        mode,
        row.action.clone(),
        Change::Remove(seq.clone()),
    )))
}

fn reset_row(page: &mut KeymapPage) -> Intent {
    let mode = page.mode();
    let Some(row) = page.row() else {
        return Intent::Nothing;
    };
    if !row.customized {
        page.message = Some(Message {
            error: false,
            text: "already the preset's keys".to_string(),
        });
        return Intent::Nothing;
    }
    Intent::Save(Box::new((mode, row.action.clone(), Change::Reset)))
}

/// The key timeout ended a recording that has keys: save them.
pub fn on_timeout(app: &mut App) {
    let Some(page) = app.keymap_page.as_mut() else {
        return;
    };
    let Some(recording) = page.recording.as_ref() else {
        return;
    };
    if recording.chords.is_empty() {
        return;
    }
    let Some(recording) = page.recording.take() else {
        return;
    };
    let Some(row) = page.row() else {
        return;
    };
    let action = row.action.clone();
    let mode = page.mode();
    let change = if recording.adding {
        Change::Add(recording.chords)
    } else {
        Change::Set(vec![recording.chords])
    };
    save(app, mode, action, change);
}

fn save(app: &mut App, mode: Mode, action: Action, change: Change) {
    let preset = app.settings.keymap_preset;
    if let Some(page) = app.keymap_page.as_mut() {
        page.message = None;
        page.pending = Some((mode, action.clone()));
    }
    app.effects.push(Effect::SaveKeymapEdit {
        preset,
        mode,
        action,
        change,
    });
}

/// What `new` gives `action` in `mode` that `old` gave to other actions: `move_up lost k`.
fn lost_keys(old: &Keymap, new: &Keymap, mode: Mode, action: &Action) -> Vec<String> {
    let mut lost: Vec<(&'static str, Vec<String>)> = Vec::new();
    let mut taken: Vec<_> = old
        .bindings(mode)
        .into_iter()
        .filter(|(_, was)| *was != action)
        .filter(|(chords, _)| {
            matches!(
                new.lookup(mode, chords),
                Lookup::Exact(now) | Lookup::ExactAndPrefix(now) if now == action
            )
        })
        .filter_map(|(chords, was)| Some((name_of(was)?, format_keys(&chords))))
        .collect();
    taken.sort();
    for (name, keys) in taken {
        match lost.iter_mut().find(|(n, _)| *n == name) {
            Some((_, list)) => list.push(keys),
            None => lost.push((name, vec![keys])),
        }
    }
    lost.into_iter()
        .map(|(name, keys)| format!("{name} lost {}", keys.join(", ")))
        .collect()
}

/// The answer of `Effect::SaveKeymapEdit` (and of a saved `keymap_preset`): the text of
/// `keymap.toml` now, `None` when there is no file, or why nothing changed.
pub fn on_saved(app: &mut App, result: Result<Option<String>, String>) {
    match result {
        Ok(text) => {
            let mut problems = Vec::new();
            let new = build(app.settings.keymap_preset, text.as_deref(), &mut problems);
            let pending = app.keymap_page.as_mut().and_then(|p| p.pending.take());
            let note = pending
                .as_ref()
                .map(|(mode, action)| lost_keys(&app.keymap, &new, *mode, action));
            app.keymap = new;
            app.matcher.reset();
            let rows = all_rows(app);
            if let Some(page) = app.keymap_page.as_mut() {
                let name = page.row().map(|r| r.name);
                page.rows = rows;
                if let Some(at) = name.and_then(|n| {
                    page.visible()
                        .iter()
                        .position(|&i| page.rows[page.tab][i].name == n)
                }) {
                    page.cursor = at;
                }
                page.message = note.filter(|n| !n.is_empty()).map(|n| Message {
                    error: false,
                    text: n.join("; "),
                });
                page.clamp();
            }
        }
        Err(text) => {
            if let Some(page) = app.keymap_page.as_mut() {
                page.pending = None;
                page.message = Some(Message { error: true, text });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::update::update;
    use crate::config::keymap_edit::edited_text;
    use crate::test_util::{app_80x24, press};

    fn open_page() -> App {
        let mut app = app_80x24();
        press(&mut app, ":keymap<CR>");
        app
    }

    fn keys(text: &str) -> Vec<Chord> {
        crate::input::key::parse_keys(text).unwrap()
    }

    /// Answer the saves the page asked for the way `Effect::SaveKeymapEdit` does, on `file` (the
    /// text of `keymap.toml`), without touching the disk.
    fn answer(app: &mut App, file: &mut Option<String>) {
        for effect in std::mem::take(&mut app.effects) {
            let Effect::SaveKeymapEdit {
                preset,
                mode,
                action,
                change,
            } = effect
            else {
                continue;
            };
            let result = edited_text(file.as_deref(), preset, mode, &action, &change)
                .and_then(|text| build_checked(preset, Some(&text)).map(|_| text))
                .map(|text| {
                    *file = Some(text.clone());
                    Some(text)
                })
                .map_err(|e| e.message().to_string());
            update(app, Action::KeymapSaved { result });
        }
    }

    fn go_to(app: &mut App, name: &str) {
        let page = app.keymap_page.as_mut().unwrap();
        let at = page
            .visible()
            .iter()
            .position(|&i| page.rows[page.tab][i].name == name)
            .unwrap_or_else(|| panic!("{name} is not listed"));
        page.cursor = at;
        page.key_cursor = 0;
    }

    fn row<'a>(app: &'a App, name: &str) -> &'a Row {
        let page = app.keymap_page.as_ref().unwrap();
        page.rows[page.tab]
            .iter()
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("{name} is not listed"))
    }

    fn record(app: &mut App, typed: &str) {
        press(app, typed);
        update(app, Action::KeyTimeout);
    }

    fn bound(app: &App, mode: Mode, text: &str) -> Option<Action> {
        match app.keymap.lookup(mode, &keys(text)) {
            Lookup::Exact(a) | Lookup::ExactAndPrefix(a) => Some(a.clone()),
            _ => None,
        }
    }

    #[test]
    fn the_command_opens_the_page_on_the_normal_tab() {
        let app = open_page();
        let page = app.keymap_page.as_ref().unwrap();
        assert_eq!(page.mode(), Mode::Normal);
        assert_eq!(app.mode, Mode::Normal);
        let r = row(&app, "move_down");
        assert!(r.keys.contains(&keys("j")));
        assert!(!r.customized);
    }

    #[test]
    fn every_listed_action_round_trips_through_its_name() {
        let app = open_page();
        for rows in &app.keymap_page.as_ref().unwrap().rows {
            for r in rows {
                assert_eq!(name_of(&r.action), Some(r.name), "{}", r.name);
                assert_eq!(action_from_name(r.name).as_ref(), Some(&r.action));
            }
        }
    }

    #[test]
    fn tabs_list_the_actions_of_their_mode_and_unbound_ones_on_the_normal_tab() {
        let mut app = open_page();
        assert!(
            app.keymap_page.as_ref().unwrap().rows[0]
                .iter()
                .any(|r| r.name == "goto_top")
        );
        assert!(
            !app.keymap_page.as_ref().unwrap().rows[1]
                .iter()
                .any(|r| r.name == "goto_top")
        );
        assert!(
            app.keymap_page.as_ref().unwrap().rows[1]
                .iter()
                .any(|r| r.name == "cancel")
        );
        // no default key anywhere: listed, unbound, on the normal tab
        assert!(row(&app, "close_thread").keys.is_empty());
        press(&mut app, "<Tab>");
        assert_eq!(app.keymap_page.as_ref().unwrap().mode(), Mode::Insert);
    }

    #[test]
    fn tab_and_shift_tab_move_between_tabs_and_wrap() {
        let mut app = open_page();
        press(&mut app, "<Tab><Tab>");
        assert_eq!(app.keymap_page.as_ref().unwrap().mode(), Mode::Command);
        press(&mut app, "<Tab>");
        assert_eq!(app.keymap_page.as_ref().unwrap().mode(), Mode::Normal);
        press(&mut app, "<S-Tab>");
        assert_eq!(app.keymap_page.as_ref().unwrap().mode(), Mode::Command);
    }

    #[test]
    fn the_filter_narrows_keeps_and_clears() {
        let mut app = open_page();
        press(&mut app, "/thread");
        let page = app.keymap_page.as_ref().unwrap();
        assert!(page.typing);
        assert!(
            page.visible()
                .iter()
                .all(|&i| page.rows[0][i].name.contains("thread"))
        );
        assert!(!page.visible().is_empty());
        press(&mut app, "<CR>");
        assert!(!app.keymap_page.as_ref().unwrap().typing);
        assert!(!app.keymap_page.as_ref().unwrap().filter.is_empty());
        press(&mut app, "<Esc>");
        assert_eq!(app.keymap_page.as_ref().unwrap().filter, "");
        assert!(app.keymap_page.is_some(), "the first Esc clears the filter");
        press(&mut app, "<Esc>");
        assert!(app.keymap_page.is_none());
    }

    #[test]
    fn enter_records_a_sequence_that_replaces_the_keys() {
        let mut app = open_page();
        go_to(&mut app, "move_down");
        press(&mut app, "<CR>");
        assert!(app.keymap_page.as_ref().unwrap().recording.is_some());
        press(&mut app, "J");
        assert!(app.keys_pending(), "the loop waits for the pause");
        update(&mut app, Action::KeyTimeout);
        assert_eq!(
            app.effects,
            [Effect::SaveKeymapEdit {
                preset: KeymapPreset::Vim,
                mode: Mode::Normal,
                action: Action::MoveDown,
                change: Change::Set(vec![keys("J")]),
            }]
        );
        let mut file = None;
        answer(&mut app, &mut file);
        assert_eq!(row(&app, "move_down").keys, vec![keys("J")]);
        assert!(row(&app, "move_down").customized);
        assert_eq!(bound(&app, Mode::Normal, "J"), Some(Action::MoveDown));
        assert_eq!(bound(&app, Mode::Normal, "j"), None);
    }

    #[test]
    fn a_multi_key_sequence_is_one_recording() {
        let mut app = open_page();
        go_to(&mut app, "open_thread");
        press(&mut app, "<CR>");
        record(&mut app, "gx");
        let [Effect::SaveKeymapEdit { change, .. }] = &app.effects[..] else {
            panic!("{:?}", app.effects);
        };
        assert_eq!(change, &Change::Set(vec![keys("gx")]));
    }

    #[test]
    fn esc_and_enter_can_be_recorded_and_do_not_close_the_page() {
        let mut app = open_page();
        go_to(&mut app, "cancel");
        press(&mut app, "<CR><Esc>");
        assert!(app.keymap_page.is_some());
        assert_eq!(
            app.keymap_page
                .as_ref()
                .unwrap()
                .recording
                .as_ref()
                .unwrap()
                .chords,
            keys("<Esc>")
        );
        update(&mut app, Action::KeyTimeout);
        assert!(matches!(
            &app.effects[..],
            [Effect::SaveKeymapEdit { change: Change::Set(s), .. }] if s == &vec![keys("<Esc>")]
        ));
        let mut app = open_page();
        go_to(&mut app, "select");
        press(&mut app, "<CR><CR>");
        assert_eq!(
            app.keymap_page
                .as_ref()
                .unwrap()
                .recording
                .as_ref()
                .unwrap()
                .chords,
            keys("<CR>")
        );
    }

    #[test]
    fn ctrl_c_cancels_a_recording_and_saves_nothing() {
        let mut app = open_page();
        go_to(&mut app, "enter_insert");
        press(&mut app, "<CR>J<C-c>");
        update(&mut app, Action::KeyTimeout);
        assert!(app.effects.is_empty());
        let page = app.keymap_page.as_ref().unwrap();
        assert!(page.recording.is_none());
        assert_eq!(row(&app, "enter_insert").keys.len(), 3);
        press(&mut app, "<C-c>");
        assert!(app.keymap_page.is_none(), "outside a recording it closes");
    }

    #[test]
    fn a_pause_with_no_key_pressed_saves_nothing() {
        let mut app = open_page();
        press(&mut app, "<CR>");
        update(&mut app, Action::KeyTimeout);
        assert!(app.effects.is_empty());
        assert!(app.keymap_page.as_ref().unwrap().recording.is_some());
    }

    #[test]
    fn a_adds_a_key_and_keeps_the_others() {
        let mut app = open_page();
        go_to(&mut app, "move_down");
        press(&mut app, "a");
        record(&mut app, "<C-n>");
        let mut file = None;
        answer(&mut app, &mut file);
        let r = row(&app, "move_down");
        assert!(r.keys.contains(&keys("j")) && r.keys.contains(&keys("<C-n>")));
    }

    #[test]
    fn x_removes_the_chosen_key_and_h_l_choose() {
        let mut app = open_page();
        go_to(&mut app, "enter_insert");
        let before = row(&app, "enter_insert").keys.clone();
        assert_eq!(before, vec![keys("a"), keys("i"), keys("o")]);
        press(&mut app, "lx");
        let mut file = None;
        answer(&mut app, &mut file);
        let after = &row(&app, "enter_insert").keys;
        assert_eq!(after, &vec![keys("a"), keys("o")], "the second key went");
        assert!(file.unwrap().contains("i = \"none\""));
    }

    #[test]
    fn r_goes_back_to_the_preset() {
        let mut app = open_page();
        go_to(&mut app, "move_down");
        press(&mut app, "<CR>");
        record(&mut app, "J");
        let mut file = None;
        answer(&mut app, &mut file);
        assert!(row(&app, "move_down").customized);
        press(&mut app, "r");
        answer(&mut app, &mut file);
        assert!(!row(&app, "move_down").customized);
        assert_eq!(bound(&app, Mode::Normal, "j"), Some(Action::MoveDown));
        // nothing to reset: a note, no save
        press(&mut app, "r");
        assert!(app.effects.is_empty());
    }

    #[test]
    fn a_key_taken_from_another_action_says_who_lost_it() {
        let mut app = open_page();
        go_to(&mut app, "move_down");
        press(&mut app, "a");
        record(&mut app, "k");
        let mut file = None;
        answer(&mut app, &mut file);
        assert_eq!(bound(&app, Mode::Normal, "k"), Some(Action::MoveDown));
        let message = app.keymap_page.as_ref().unwrap().message.clone().unwrap();
        assert!(!message.error);
        assert_eq!(message.text, "move_up lost k");
    }

    #[test]
    fn a_refused_change_shows_the_message_and_keeps_the_keys() {
        let mut app = open_page();
        go_to(&mut app, "goto_top");
        press(&mut app, "a");
        record(&mut app, "g");
        let mut file = None;
        answer(&mut app, &mut file);
        let message = app.keymap_page.as_ref().unwrap().message.clone().unwrap();
        assert!(message.error);
        assert!(message.text.contains("prefix"), "{}", message.text);
        assert_eq!(file, None);
        assert_eq!(bound(&app, Mode::Normal, "gg"), Some(Action::GotoTop));
        assert!(!row(&app, "goto_top").customized);
    }

    #[test]
    fn a_saved_binding_works_at_once_and_help_lists_it() {
        let mut app = open_page();
        go_to(&mut app, "move_down");
        press(&mut app, "a");
        record(&mut app, "<C-n>");
        let mut file = None;
        answer(&mut app, &mut file);
        press(&mut app, "q");
        assert!(app.keymap_page.is_none());
        assert_eq!(bound(&app, Mode::Normal, "<C-n>"), Some(Action::MoveDown));
        let lines = crate::app::help::build(&app.keymap);
        assert!(
            lines.iter().any(|l| format!("{l:?}").contains("<C-n>")),
            "help lists the new key"
        );
    }

    #[test]
    fn rows_the_page_does_not_edit_keep_working() {
        let mut app = open_page();
        let mut file = Some(
            "[normal]\nQ = \"cmd:quit\"\n\n[video]\n\"<Space>\" = \"video_pause\"\n".to_string(),
        );
        // the running keymap is the one the file gives, as at startup
        update(
            &mut app,
            Action::KeymapSaved {
                result: Ok(file.clone()),
            },
        );
        go_to(&mut app, "move_down");
        press(&mut app, "a");
        record(&mut app, "<C-n>");
        answer(&mut app, &mut file);
        assert_eq!(
            bound(&app, Mode::Normal, "Q"),
            Some(Action::RunCommand("quit".into()))
        );
        assert!(file.unwrap().contains("[video]"));
        assert!(
            app.keymap
                .video_bindings()
                .iter()
                .any(|(_, a)| **a == Action::VideoPause)
        );
    }

    #[test]
    fn the_pages_own_keys_survive_unbinding_everything() {
        let mut app = open_page();
        go_to(&mut app, "move_down");
        let mut file = None;
        press(&mut app, "x");
        answer(&mut app, &mut file);
        press(&mut app, "x");
        answer(&mut app, &mut file);
        assert!(row(&app, "move_down").keys.is_empty());
        let before = app.keymap_page.as_ref().unwrap().cursor;
        press(&mut app, "j");
        assert_eq!(app.keymap_page.as_ref().unwrap().cursor, before + 1);
    }

    #[test]
    fn a_new_preset_rebuilds_the_keymap() {
        let mut app = open_page();
        assert_eq!(bound(&app, Mode::Normal, "<Tab>"), None);
        app.settings.keymap_preset = KeymapPreset::VimExtras;
        update(&mut app, Action::KeymapSaved { result: Ok(None) });
        assert_eq!(bound(&app, Mode::Normal, "<Tab>"), Some(Action::FocusNext));
        assert!(row(&app, "focus_next").keys.contains(&keys("<Tab>")));
        assert!(!row(&app, "focus_next").customized);
    }

    #[test]
    fn the_command_is_listed_in_help() {
        let lines = crate::app::help::build(&app_80x24().keymap);
        assert!(lines.iter().any(|l| format!("{l:?}").contains(":keymap")));
    }
}
