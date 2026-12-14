//! The theme picker (`:theme`, the `theme-picker` spec): an overlay listing every theme of the
//! gallery, previewed live and saved as the `theme` setting of `config.toml`.
//!
//! Like help and the settings page it is a state (`App.theme_picker`), not a mode, and while it is
//! open it takes every key. Moving the cursor only swaps the drawn `App.theme` for the gallery
//! entry under it: nothing is written. `Enter` (and `:theme <name>`) apply the theme for the session
//! and ask for the save with `Effect::SaveSetting`, answered by `Action::SettingSaved`; `Esc`
//! puts the theme that was active back.

use crate::app::{App, StatusMsg};
use crate::config::write::SettingValue;
use crate::effect::Effect;
use crate::input::key::Chord;
use crossterm::event::{KeyCode, KeyModifiers};

/// The `config.toml` key the picker saves.
pub const KEY: &str = "theme";

/// The picker's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemePicker {
    /// The row under the cursor, an index into the gallery.
    pub cursor: usize,
}

/// `:theme` with no argument: open the list with the cursor on the active theme.
pub fn open(app: &mut App) {
    let cursor = app.gallery.index_of(&app.theme_active).unwrap_or(0);
    app.theme_picker = Some(ThemePicker { cursor });
}

/// `:theme <name>`: apply and save that theme, or say which names exist.
pub fn cmd(app: &mut App, rest: &str) -> Result<(), String> {
    if rest.is_empty() {
        open(app);
        return Ok(());
    }
    if app.gallery.get(rest).is_none() {
        return Err(format!(
            "Unknown theme: {}. Themes: {}",
            crate::config::gallery::echo(rest),
            app.gallery.names().join(", ")
        ));
    }
    apply(app, rest);
    Ok(())
}

/// Draw with the theme named `name` and ask for it to be saved. The name must be in the gallery.
fn apply(app: &mut App, name: &str) {
    let Some(entry) = app.gallery.get(name) else {
        return;
    };
    app.theme = entry.theme.clone();
    app.theme_active = name.to_string();
    app.effects.push(Effect::SaveSetting {
        key: KEY,
        value: SettingValue::Text(name.to_string()),
    });
}

/// Draw the theme under the cursor, without keeping it.
fn preview(app: &mut App) {
    let Some(picker) = app.theme_picker.as_ref() else {
        return;
    };
    if let Some(entry) = app.gallery.entries().get(picker.cursor) {
        app.theme = entry.theme.clone();
    }
}

/// Put back the theme that was active when the picker opened (or was last applied).
fn restore(app: &mut App) {
    if let Some(entry) = app.gallery.get(&app.theme_active) {
        app.theme = entry.theme.clone();
    }
}

/// A key while the picker is open. `Esc`, `q` and Ctrl-c cancel; so no key set can lock the user in.
pub fn key(app: &mut App, chord: Chord) {
    app.matcher.reset();
    let Some(picker) = app.theme_picker.as_mut() else {
        return;
    };
    let last = app.gallery.len().saturating_sub(1);
    if chord.code == KeyCode::Char('c') && chord.mods == KeyModifiers::CONTROL {
        cancel(app);
        return;
    }
    let plain = chord.mods.is_empty() || chord.mods == KeyModifiers::SHIFT;
    if !plain {
        return;
    }
    match chord.code {
        KeyCode::Esc | KeyCode::Char('q') => cancel(app),
        KeyCode::Char('j') | KeyCode::Down => {
            picker.cursor = (picker.cursor + 1).min(last);
            preview(app);
        }
        KeyCode::Char('k') | KeyCode::Up => {
            picker.cursor = picker.cursor.saturating_sub(1);
            preview(app);
        }
        KeyCode::Char('g') | KeyCode::Home => {
            picker.cursor = 0;
            preview(app);
        }
        KeyCode::Char('G') | KeyCode::End => {
            picker.cursor = last;
            preview(app);
        }
        KeyCode::Enter => keep(app),
        _ => {}
    }
}

fn cancel(app: &mut App) {
    app.theme_picker = None;
    restore(app);
}

fn keep(app: &mut App) {
    let Some(picker) = app.theme_picker.take() else {
        return;
    };
    let Some(name) = app
        .gallery
        .entries()
        .get(picker.cursor)
        .map(|e| e.name.clone())
    else {
        return;
    };
    apply(app, &name);
}

/// The answer of `Effect::SaveSetting` for the `theme` key. The theme stays applied for the
/// session either way; a failed save is said in the status line (a key and a validator message,
/// never a line of the file).
pub fn on_saved(app: &mut App, result: Result<crate::config::Settings, String>) {
    match result {
        Ok(saved) => app.settings.theme = saved.theme,
        Err(message) => {
            app.status_msg = Some(StatusMsg::Error(format!(
                "Theme not saved: {}",
                crate::ui::sanitize::sanitize_line(&message)
            )));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::app::update::update;
    use crate::test_util::{app_80x24, press};

    fn nord(app: &App) -> crate::config::Theme {
        app.gallery.get("nord").unwrap().theme.clone()
    }

    fn move_to(app: &mut App, name: &str) {
        let target = app.gallery.index_of(name).unwrap();
        let from = app.theme_picker.as_ref().unwrap().cursor;
        for _ in from..target {
            press(app, "j");
        }
    }

    fn saves(app: &App) -> Vec<String> {
        app.effects
            .iter()
            .filter_map(|e| match e {
                Effect::SaveSetting {
                    key: KEY,
                    value: SettingValue::Text(name),
                } => Some(name.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn open_lists_the_gallery_with_the_cursor_on_the_active_theme() {
        let mut app = app_80x24();
        app.theme_active = "nord".to_string();
        press(&mut app, ":theme<CR>");
        let picker = app.theme_picker.as_ref().expect("open");
        assert_eq!(app.gallery.entries()[picker.cursor].name, "nord");
        assert!(app.effects.is_empty(), "opening writes nothing");
    }

    #[test]
    fn the_command_is_listed_in_help() {
        assert!(
            crate::app::command::COMMANDS
                .iter()
                .any(|c| c.names.contains(&"theme"))
        );
    }

    #[test]
    fn moving_previews_the_theme_and_writes_nothing() {
        let mut app = app_80x24();
        let before = app.theme.clone();
        press(&mut app, ":theme<CR>");
        move_to(&mut app, "nord");
        assert_eq!(app.theme, nord(&app));
        assert_ne!(app.theme, before);
        assert!(saves(&app).is_empty());
        assert_eq!(app.theme_active, "rockettui", "not kept yet");
    }

    #[test]
    fn enter_keeps_the_theme_closes_and_asks_for_the_save() {
        let mut app = app_80x24();
        press(&mut app, ":theme<CR>");
        move_to(&mut app, "nord");
        press(&mut app, "<CR>");
        assert!(app.theme_picker.is_none());
        assert_eq!(app.theme, nord(&app));
        assert_eq!(app.theme_active, "nord");
        assert_eq!(saves(&app), ["nord"]);
    }

    #[test]
    fn esc_restores_the_previous_theme_and_writes_nothing() {
        let mut app = app_80x24();
        let before = app.theme.clone();
        press(&mut app, ":theme<CR>");
        move_to(&mut app, "dracula");
        assert_ne!(app.theme, before);
        press(&mut app, "<Esc>");
        assert!(app.theme_picker.is_none());
        assert_eq!(app.theme, before);
        assert!(saves(&app).is_empty());
        // `q` and Ctrl-c cancel too.
        press(&mut app, ":theme<CR>");
        move_to(&mut app, "nord");
        press(&mut app, "q");
        assert_eq!(app.theme, before);
        press(&mut app, ":theme<CR>");
        move_to(&mut app, "nord");
        press(&mut app, "<C-c>");
        assert_eq!(app.theme, before);
    }

    #[test]
    fn cancel_restores_the_applied_theme_not_the_first_one() {
        let mut app = app_80x24();
        press(&mut app, ":theme nord<CR>");
        press(&mut app, ":theme<CR>");
        assert_eq!(
            app.gallery.entries()[app.theme_picker.as_ref().unwrap().cursor].name,
            "nord"
        );
        press(&mut app, "g");
        assert_ne!(app.theme, nord(&app));
        press(&mut app, "<Esc>");
        assert_eq!(app.theme, nord(&app));
    }

    #[test]
    fn the_cursor_stops_at_both_ends() {
        let mut app = app_80x24();
        press(&mut app, ":theme<CR>k");
        assert_eq!(app.theme_picker.as_ref().unwrap().cursor, 0);
        press(&mut app, "G");
        let last = app.gallery.len() - 1;
        assert_eq!(app.theme_picker.as_ref().unwrap().cursor, last);
        press(&mut app, "j");
        assert_eq!(app.theme_picker.as_ref().unwrap().cursor, last);
    }

    #[test]
    fn the_picker_takes_the_keys_and_the_room_underneath_is_not_acted_on() {
        let mut app = app_80x24();
        let focus = app.focus;
        press(&mut app, ":theme<CR>");
        press(&mut app, "i");
        assert!(app.theme_picker.is_some());
        assert_eq!(app.mode, crate::app::Mode::Normal, "i did not enter Insert");
        assert_eq!(app.focus, focus);
    }

    #[test]
    fn a_name_applies_and_saves_without_the_overlay() {
        let mut app = app_80x24();
        press(&mut app, ":theme nord<CR>");
        assert!(app.theme_picker.is_none());
        assert_eq!(app.theme, nord(&app));
        assert_eq!(saves(&app), ["nord"]);
    }

    #[test]
    fn an_unknown_name_changes_nothing_and_lists_the_valid_ones() {
        let mut app = app_80x24();
        let before = app.theme.clone();
        press(&mut app, ":theme nrod<CR>");
        assert_eq!(app.theme, before);
        assert!(saves(&app).is_empty());
        let Some(StatusMsg::Error(msg)) = &app.status_msg else {
            panic!("expected an error");
        };
        assert!(
            msg.contains("nrod") && msg.contains("nord") && msg.contains("rockettui"),
            "{msg}"
        );
    }

    #[test]
    fn a_failed_save_keeps_the_theme_and_says_why() {
        let mut app = app_80x24();
        press(&mut app, ":theme nord<CR>");
        update(
            &mut app,
            Action::SettingSaved {
                key: KEY,
                result: Err("config.toml is not valid TOML; fix it by hand first".into()),
            },
        );
        assert_eq!(app.theme, nord(&app));
        assert_eq!(app.theme_active, "nord");
        assert_eq!(
            app.settings.theme, "rockettui",
            "the saved name did not move"
        );
        let Some(StatusMsg::Error(msg)) = &app.status_msg else {
            panic!("expected an error");
        };
        assert!(
            msg.contains("not saved") && msg.contains("not valid TOML"),
            "{msg}"
        );
    }

    #[test]
    fn a_save_moves_the_saved_name() {
        let mut app = app_80x24();
        press(&mut app, ":theme nord<CR>");
        let saved = crate::config::Settings {
            theme: "nord".into(),
            ..Default::default()
        };
        update(
            &mut app,
            Action::SettingSaved {
                key: KEY,
                result: Ok(Box::new(saved)),
            },
        );
        assert_eq!(app.settings.theme, "nord");
        assert!(app.status_msg.is_none());
    }
}
