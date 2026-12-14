//! Saving a change of one action's keys to `keymap.toml` (the `keymap-page` spec).
//!
//! The text is edited row by row with `toml_edit`, so every row the change does not touch (other
//! actions, `cmd:` rows, the `[video]` table), every comment and the order of the file stay as they
//! were. The result is checked by `keymap::build`, the validator startup uses, before the file is
//! replaced by `write::write_atomic`.
//!
//! The rows written for action `A` in a mode, with `P` the keys the preset gives `A` and `T` the
//! keys `A` should have afterwards:
//! - a key in `T` that is not in `P` gets the row `"key" = "A"` (which also takes it from whatever
//!   else held it);
//! - a key in `P` that is not in `T` gets the row `"key" = "none"`;
//! - a key in both gets no row, the preset already says it;
//! - every older row that names `A`, or sits on a key of `T` or `P`, is deleted first, so no key is
//!   ever written twice.

use super::diag::{ConfigFile, Severity};
use super::keymap::build;
use super::paths::read_source;
use super::settings::KeymapPreset;
use super::write::{SaveError, first_error, write_atomic};
use crate::action::Action;
use crate::app::Mode;
use crate::input::actions::name_of;
use crate::input::key::{Chord, format_keys, parse_keys};
use crate::input::keymap::Keymap;
use std::path::Path;
use toml_edit::{DocumentMut, Item, Table, value};

/// What the user did to the keys of one action in one mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// These sequences are the action's keys from now on (none at all unbinds it).
    Set(Vec<Vec<Chord>>),
    /// This sequence joins the action's keys.
    Add(Vec<Chord>),
    /// This sequence leaves the action's keys.
    Remove(Vec<Chord>),
    /// Back to what the preset gives.
    Reset,
}

/// The name of a mode's table in `keymap.toml`.
pub fn table_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Normal => "normal",
        Mode::Insert => "insert",
        Mode::Command => "command",
    }
}

/// The keys `action` has in `mode` of `keymap`, in notation order.
pub fn keys_of(keymap: &Keymap, mode: Mode, action: &Action) -> Vec<Vec<Chord>> {
    let mut keys: Vec<Vec<Chord>> = keymap
        .bindings(mode)
        .into_iter()
        .filter(|(_, bound)| *bound == action)
        .map(|(chords, _)| chords)
        .collect();
    keys.sort_by_key(|chords| format_keys(chords));
    keys
}

/// Build the keymap `text` gives on `preset`, or the first error the validator reports.
pub fn build_checked(preset: KeymapPreset, text: Option<&str>) -> Result<Keymap, SaveError> {
    let mut problems = Vec::new();
    let keymap = build(preset, text, &mut problems);
    if problems.iter().any(|p| p.severity == Severity::Error) {
        return Err(first_error(&problems));
    }
    Ok(keymap)
}

/// Every sequence has to survive being written and read back, or the file would not say what was
/// recorded (a function key has no notation).
fn writable(seq: &[Chord]) -> bool {
    !seq.is_empty() && parse_keys(&format_keys(seq)).is_ok_and(|back| back == seq)
}

fn push_unique(list: &mut Vec<Vec<Chord>>, seq: Vec<Chord>) {
    if !list.contains(&seq) {
        list.push(seq);
    }
}

/// `current` (the text of `keymap.toml`, `None` when absent) with the rows for `change` applied.
pub fn edited_text(
    current: Option<&str>,
    preset: KeymapPreset,
    mode: Mode,
    action: &Action,
    change: &Change,
) -> Result<String, SaveError> {
    let name = name_of(action).ok_or_else(|| SaveError::new("that action has no name"))?;
    // A file that is already wrong is not edited: its rows would be rewritten around the error.
    let now = build_checked(preset, current).map_err(|e| {
        SaveError::new(format!(
            "keymap.toml has a problem, fix it by hand first ({e})"
        ))
    })?;
    let preset_only = build_checked(preset, None)?;
    let preset_keys = keys_of(&preset_only, mode, action);
    let effective = keys_of(&now, mode, action);

    let mut target: Vec<Vec<Chord>> = Vec::new();
    match change {
        Change::Set(list) => list
            .iter()
            .cloned()
            .for_each(|s| push_unique(&mut target, s)),
        Change::Add(seq) => {
            effective
                .iter()
                .cloned()
                .for_each(|s| push_unique(&mut target, s));
            push_unique(&mut target, seq.clone());
        }
        Change::Remove(seq) => effective
            .iter()
            .filter(|s| *s != seq)
            .cloned()
            .for_each(|s| push_unique(&mut target, s)),
        Change::Reset => preset_keys
            .iter()
            .cloned()
            .for_each(|s| push_unique(&mut target, s)),
    }
    if target.iter().any(|s| !writable(s)) {
        return Err(SaveError::new("those keys cannot be written as a key"));
    }

    let mut doc: DocumentMut = match current {
        Some(text) => text
            .parse()
            .map_err(|_| SaveError::new("keymap.toml is not valid TOML; fix it by hand first"))?,
        None => DocumentMut::new(),
    };
    let table = table_name(mode);
    let existed = doc.get(table).is_some();
    if !existed {
        doc[table] = Item::Table(Table::new());
    }
    let rows = doc[table]
        .as_table_like_mut()
        .ok_or_else(|| SaveError::new(format!("[{table}] is not a table of keys")))?;

    // Delete first: rows that name the action, and rows on any key the action holds or held.
    let doomed: Vec<String> = rows
        .iter()
        .filter(|(key, item)| {
            let on_key = parse_keys(key)
                .is_ok_and(|chords| target.contains(&chords) || preset_keys.contains(&chords));
            on_key || item.as_str() == Some(name)
        })
        .map(|(key, _)| key.to_string())
        .collect();
    for key in doomed {
        rows.remove(&key);
    }
    for seq in target.iter().filter(|s| !preset_keys.contains(s)) {
        rows.insert(&format_keys(seq), value(name));
    }
    for seq in preset_keys.iter().filter(|s| !target.contains(s)) {
        rows.insert(&format_keys(seq), value("none"));
    }
    if !existed && rows.is_empty() {
        doc.remove(table);
    }
    Ok(doc.to_string())
}

/// Read `keymap.toml` of `dir` (`None` when it is absent).
pub fn read_keymap_text(dir: &Path) -> Result<Option<String>, SaveError> {
    let mut problems = Vec::new();
    let text = read_source(dir, ConfigFile::Keymap, &mut problems);
    match problems.first() {
        Some(problem) => Err(SaveError::new(format!("keymap.toml: {}", problem.message))),
        None => Ok(text),
    }
}

/// Apply `change` to the keys of `action` in `mode` of `<dir>/keymap.toml` and return the text
/// written. Creates the file (mode 0600) and `dir` when missing. Nothing is written when the result
/// would not pass the validator.
pub fn save_keymap_edit(
    dir: &Path,
    preset: KeymapPreset,
    mode: Mode,
    action: &Action,
    change: &Change,
) -> Result<String, SaveError> {
    let current = read_keymap_text(dir)?;
    let text = edited_text(current.as_deref(), preset, mode, action, change)?;
    build_checked(preset, Some(&text))?;
    write_atomic(dir, ConfigFile::Keymap, &text)
        .map_err(|e| SaveError::new(format!("cannot write keymap.toml ({})", e.kind())))?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::actions::{ACTION_NAMES, action_from_name};
    use crate::input::keymap::default_keymap;
    use crate::input::trie::Lookup;
    use crate::test_util::temp_config_dir;

    const PRESET: KeymapPreset = KeymapPreset::Vim;

    fn keys(text: &str) -> Vec<Chord> {
        parse_keys(text).unwrap()
    }

    fn act(name: &str) -> Action {
        action_from_name(name).unwrap()
    }

    fn edit(current: Option<&str>, mode: Mode, name: &str, change: Change) -> String {
        edited_text(current, PRESET, mode, &act(name), &change).unwrap()
    }

    fn built(text: &str) -> Keymap {
        build_checked(PRESET, Some(text)).unwrap_or_else(|e| panic!("{e}\n{text}"))
    }

    fn bound(map: &Keymap, mode: Mode, text: &str) -> Option<Action> {
        match map.lookup(mode, &keys(text)) {
            Lookup::Exact(a) | Lookup::ExactAndPrefix(a) => Some(a.clone()),
            _ => None,
        }
    }

    #[test]
    fn set_replaces_every_key_of_the_action() {
        let text = edit(
            None,
            Mode::Normal,
            "move_down",
            Change::Set(vec![keys("J")]),
        );
        assert!(text.contains("[normal]"), "{text}");
        assert!(text.contains("J = \"move_down\""), "{text}");
        assert!(text.contains("j = \"none\""), "{text}");
        let map = built(&text);
        assert_eq!(bound(&map, Mode::Normal, "J"), Some(Action::MoveDown));
        assert_eq!(bound(&map, Mode::Normal, "j"), None);
        // the arrow key of the preset goes too, since Set names every key
        assert_eq!(bound(&map, Mode::Normal, "<Down>"), None);
    }

    #[test]
    fn add_keeps_the_existing_keys() {
        let text = edit(None, Mode::Normal, "move_down", Change::Add(keys("<C-n>")));
        let map = built(&text);
        assert_eq!(bound(&map, Mode::Normal, "<C-n>"), Some(Action::MoveDown));
        assert_eq!(bound(&map, Mode::Normal, "j"), Some(Action::MoveDown));
        assert!(!text.contains("none"), "{text}");
    }

    #[test]
    fn removing_a_preset_key_writes_none() {
        let text = edit(None, Mode::Normal, "move_down", Change::Remove(keys("j")));
        assert!(text.contains("j = \"none\""), "{text}");
        assert_eq!(bound(&built(&text), Mode::Normal, "j"), None);
    }

    #[test]
    fn removing_a_user_key_deletes_its_row() {
        let first = edit(None, Mode::Normal, "move_down", Change::Add(keys("<C-n>")));
        let text = edit(
            Some(&first),
            Mode::Normal,
            "move_down",
            Change::Remove(keys("<C-n>")),
        );
        assert!(!text.contains("C-n"), "{text}");
    }

    #[test]
    fn reset_goes_back_to_the_preset_and_leaves_no_rows() {
        let set = edit(
            None,
            Mode::Normal,
            "move_down",
            Change::Set(vec![keys("J")]),
        );
        let text = edit(Some(&set), Mode::Normal, "move_down", Change::Reset);
        assert!(
            !text.contains("move_down") && !text.contains("none"),
            "{text}"
        );
        let map = built(&text);
        assert_eq!(bound(&map, Mode::Normal, "j"), Some(Action::MoveDown));
        assert_eq!(bound(&map, Mode::Normal, "J"), None);
    }

    #[test]
    fn a_key_taken_from_another_action_moves_and_is_written_once() {
        let start = "[normal]\nx = \"move_up\"\n";
        let text = edit(
            Some(start),
            Mode::Normal,
            "move_down",
            Change::Add(keys("x")),
        );
        assert_eq!(text.matches("x = ").count(), 1, "{text}");
        let map = built(&text);
        assert_eq!(bound(&map, Mode::Normal, "x"), Some(Action::MoveDown));
        // taking a preset key of another action
        let text = edit(None, Mode::Normal, "move_down", Change::Add(keys("k")));
        let map = built(&text);
        assert_eq!(bound(&map, Mode::Normal, "k"), Some(Action::MoveDown));
        assert!(keys_of(&map, Mode::Normal, &Action::MoveUp).is_empty());
    }

    #[test]
    fn every_other_row_comment_and_table_stays() {
        let start = "# my keys\n[normal]\n# the quit key\nQ = \"cmd:quit\"\n\n[video]\n\"<Space>\" = \"video_pause\"\n";
        let text = edit(
            Some(start),
            Mode::Normal,
            "move_down",
            Change::Add(keys("<C-n>")),
        );
        for line in start.lines() {
            assert!(text.contains(line), "lost `{line}`:\n{text}");
        }
        let map = built(&text);
        assert_eq!(
            bound(&map, Mode::Normal, "Q"),
            Some(Action::RunCommand("quit".into()))
        );
        assert_eq!(bound(&map, Mode::Normal, "<C-n>"), Some(Action::MoveDown));
    }

    #[test]
    fn a_different_spelling_of_a_key_is_the_same_key() {
        let start = "[normal]\n\"<c-n>\" = \"move_up\"\n";
        let text = edit(
            Some(start),
            Mode::Normal,
            "move_down",
            Change::Add(keys("<C-n>")),
        );
        assert_eq!(text.to_lowercase().matches("c-n").count(), 1, "{text}");
        assert_eq!(
            bound(&built(&text), Mode::Normal, "<C-n>"),
            Some(Action::MoveDown)
        );
    }

    #[test]
    fn a_function_key_cannot_be_written() {
        let f5 = vec![Chord {
            code: crossterm::event::KeyCode::F(5),
            mods: crossterm::event::KeyModifiers::NONE,
        }];
        let err = edited_text(
            None,
            PRESET,
            Mode::Normal,
            &Action::MoveDown,
            &Change::Add(f5),
        )
        .unwrap_err();
        assert!(err.message().contains("cannot be written"), "{err}");
    }

    #[test]
    fn a_file_that_is_already_wrong_is_not_edited() {
        let err = edited_text(
            Some("[normal]\n\"<Bogus>\" = \"move_down\"\n"),
            PRESET,
            Mode::Normal,
            &Action::MoveUp,
            &Change::Add(keys("x")),
        )
        .unwrap_err();
        assert!(err.message().contains("fix it by hand"), "{err}");
    }

    #[test]
    fn every_action_can_get_a_key_in_every_mode_and_be_reset() {
        let default = default_keymap();
        for mode in [Mode::Normal, Mode::Insert, Mode::Command] {
            for name in ACTION_NAMES {
                let action = act(name);
                let text = edit(None, mode, name, Change::Add(keys("<C-y>")));
                let map = built(&text);
                assert_eq!(
                    bound(&map, mode, "<C-y>"),
                    Some(action.clone()),
                    "{mode:?} {name}"
                );
                let back = edit(Some(&text), mode, name, Change::Reset);
                assert_eq!(
                    keys_of(&built(&back), mode, &action),
                    keys_of(&default, mode, &action),
                    "{mode:?} {name}"
                );
            }
        }
    }

    #[test]
    fn a_prefix_clash_is_refused_and_the_file_stays() {
        let dir = temp_config_dir("kedit-clash", &[("keymap.toml", "# mine\n")]);
        let err = save_keymap_edit(
            &dir,
            PRESET,
            Mode::Normal,
            &Action::GotoTop,
            &Change::Add(keys("g")),
        )
        .unwrap_err();
        assert!(err.message().contains("prefix"), "{err}");
        assert_eq!(
            std::fs::read_to_string(dir.join("keymap.toml")).unwrap(),
            "# mine\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn removing_the_last_way_out_of_insert_mode_is_refused() {
        let dir = temp_config_dir("kedit-lock", &[]);
        let err = save_keymap_edit(
            &dir,
            PRESET,
            Mode::Insert,
            &Action::Cancel,
            &Change::Set(vec![]),
        )
        .unwrap_err();
        assert!(err.message().contains("leaves insert mode"), "{err}");
        assert!(!dir.join("keymap.toml").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_plain_character_sequence_in_insert_mode_is_refused() {
        let err = edited_text(
            None,
            PRESET,
            Mode::Insert,
            &Action::Cancel,
            &Change::Add(keys("jk")),
        )
        .and_then(|t| build_checked(PRESET, Some(&t)).map(|_| t))
        .unwrap_err();
        assert!(err.message().contains("eat typed text"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn created_at_600_and_a_mode_that_is_there_is_kept() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o7777;
        let dir = temp_config_dir("kedit-mode", &[]).join("nested");
        save_keymap_edit(
            &dir,
            PRESET,
            Mode::Normal,
            &Action::MoveDown,
            &Change::Add(keys("<C-n>")),
        )
        .unwrap();
        let path = dir.join("keymap.toml");
        assert_eq!(mode(&path), 0o600);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        save_keymap_edit(
            &dir,
            PRESET,
            Mode::Normal,
            &Action::MoveDown,
            &Change::Add(keys("<C-m>x")),
        )
        .unwrap();
        assert_eq!(mode(&path), 0o644);
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn an_edit_in_one_mode_leaves_the_other_tables_alone() {
        let start = "[insert]\n\"<C-u>\" = \"delete_to_line_start\"\n";
        let text = edit(
            Some(start),
            Mode::Normal,
            "move_down",
            Change::Add(keys("<C-n>")),
        );
        assert!(
            text.contains("[insert]\n\"<C-u>\" = \"delete_to_line_start\"\n"),
            "{text}"
        );
    }
}
