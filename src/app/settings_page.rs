//! The settings page (`:settings`, the `settings-page` spec): an overlay listing the scalar
//! settings of `config.toml`, changed in place and saved back through `config::write`.
//!
//! Like help it is a state (`App.settings_page`), not a mode. While it is open it takes every key.
//! A save is an `Effect` (the file IO), answered by `Action::SettingSaved`; the reducer then moves
//! just that one setting into the running `App.settings`, so a value changes at once when the app
//! reads it on use, or is marked "restart to apply" when only startup reads it.

use crate::app::App;
use crate::config::Settings;
use crate::config::catalog::{self, Apply, CATALOG, Descriptor, Kind};
use crate::config::write::SettingValue;
use crate::effect::Effect;
use crate::input::key::Chord;
use crossterm::event::{KeyCode, KeyModifiers};

/// The page's state. Typed text lives only in `edit` and holds a number or a program name, never
/// a credential: the token is not a row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsPage {
    /// The row under the cursor, an index into `CATALOG`.
    pub cursor: usize,
    /// The text of an inline edit in progress, `None` when no edit is open.
    pub edit: Option<String>,
    /// Why the last change was refused: the key and the message to show beside it.
    pub error: Option<(&'static str, String)>,
}

impl SettingsPage {
    pub fn descriptor(&self) -> &'static Descriptor {
        &CATALOG[self.cursor.min(CATALOG.len() - 1)]
    }
}

/// `:settings`: open the page on the first row.
pub fn open(app: &mut App) {
    app.settings_page = Some(SettingsPage::default());
}

/// The value shown for a row: the saved value of a restart-only row that was changed since start,
/// else what the running app uses.
pub fn shown_value(app: &App, descriptor: &Descriptor) -> String {
    if let Some((_, value)) = app
        .settings_restart
        .iter()
        .find(|(k, _)| *k == descriptor.key)
    {
        return value.clone();
    }
    catalog::display_value(&app.settings, descriptor.key)
}

/// Whether the row was saved but is not live yet.
pub fn awaits_restart(app: &App, descriptor: &Descriptor) -> bool {
    app.settings_restart
        .iter()
        .any(|(k, _)| *k == descriptor.key)
}

/// A key while the page is open. `Esc` closes it (or cancels an edit); `q` and Ctrl-c close it
/// outside an edit, so no key set can lock the user in.
pub fn key(app: &mut App, chord: Chord) {
    app.matcher.reset();
    let Some(page) = app.settings_page.as_mut() else {
        return;
    };
    if chord.code == KeyCode::Char('c') && chord.mods == KeyModifiers::CONTROL {
        app.settings_page = None;
        return;
    }
    if page.edit.is_some() {
        edit_key(app, chord);
        return;
    }
    let plain = chord.mods.is_empty() || chord.mods == KeyModifiers::SHIFT;
    if !plain {
        return;
    }
    let last = CATALOG.len() - 1;
    match chord.code {
        KeyCode::Esc | KeyCode::Char('q') => app.settings_page = None,
        KeyCode::Char('j') | KeyCode::Down => {
            page.cursor = (page.cursor + 1).min(last);
            page.error = None;
        }
        KeyCode::Char('k') | KeyCode::Up => {
            page.cursor = page.cursor.saturating_sub(1);
            page.error = None;
        }
        KeyCode::Char('g') | KeyCode::Home => {
            page.cursor = 0;
            page.error = None;
        }
        KeyCode::Char('G') | KeyCode::End => {
            page.cursor = last;
            page.error = None;
        }
        KeyCode::Char(' ') | KeyCode::Char('l') | KeyCode::Right => cycle(app, 1),
        KeyCode::Char('h') | KeyCode::Left => cycle(app, -1),
        KeyCode::Enter => {
            let descriptor = page.descriptor();
            if matches!(descriptor.kind, Kind::Int(..) | Kind::Text) {
                page.error = None;
                let shown = shown_value(app, descriptor);
                if let Some(page) = app.settings_page.as_mut() {
                    page.edit = Some(shown);
                }
            } else {
                cycle(app, 1);
            }
        }
        _ => {}
    }
}

/// Toggle a boolean or move an enum to the next (or previous) word, and save it.
fn cycle(app: &mut App, step: i64) {
    let Some(page) = app.settings_page.as_mut() else {
        return;
    };
    let descriptor = page.descriptor();
    let current = shown_value(app, descriptor);
    if let Some(value) = catalog::cycled(descriptor.kind, &current, step) {
        save(app, descriptor.key, value);
    }
}

/// A key while a value is being typed. Enter confirms, Esc cancels with nothing written.
fn edit_key(app: &mut App, chord: Chord) {
    let Some(page) = app.settings_page.as_mut() else {
        return;
    };
    let Some(text) = page.edit.as_mut() else {
        return;
    };
    match chord.code {
        KeyCode::Esc => page.edit = None,
        KeyCode::Backspace => {
            text.pop();
        }
        KeyCode::Char('u') if chord.mods == KeyModifiers::CONTROL => text.clear(),
        KeyCode::Char(c) if chord.mods.is_empty() || chord.mods == KeyModifiers::SHIFT => {
            if !c.is_control() {
                text.push(c);
            }
        }
        KeyCode::Enter => {
            let typed = std::mem::take(text);
            let descriptor = page.descriptor();
            page.edit = None;
            match catalog::value_from_text(descriptor.kind, &typed) {
                Ok(value) => save(app, descriptor.key, value),
                Err(message) => {
                    if let Some(page) = app.settings_page.as_mut() {
                        page.error = Some((descriptor.key, message));
                    }
                }
            }
        }
        _ => {}
    }
}

/// Ask for `value` to be written to `config.toml`. The running settings do not change until the
/// save is answered, so a refused value is never in use.
fn save(app: &mut App, key: &'static str, value: SettingValue) {
    if let Some(page) = app.settings_page.as_mut() {
        page.error = None;
    }
    app.effects.push(Effect::SaveSetting { key, value });
}

/// The answer of `Effect::SaveSetting`.
pub fn on_saved(app: &mut App, key: &'static str, result: Result<Settings, String>) {
    if let Some(descriptor) = catalog::find(key) {
        apply_saved(app, descriptor, result);
    }
}

fn apply_saved(app: &mut App, descriptor: &Descriptor, result: Result<Settings, String>) {
    let key = descriptor.key;
    match result {
        Ok(saved) => {
            match descriptor.apply {
                Apply::Live => {
                    catalog::copy_value(&saved, &mut app.settings, key);
                    app.message_layout = app.settings.message_layout;
                    app.settings_restart.retain(|(k, _)| *k != key);
                }
                Apply::Restart => {
                    let value = catalog::display_value(&saved, key);
                    app.settings_restart.retain(|(k, _)| *k != key);
                    // Back at the value the running app uses: nothing is waiting for a restart.
                    if value != catalog::display_value(&app.settings, key) {
                        app.settings_restart.push((descriptor.key, value));
                    }
                }
            }
            if let Some(page) = app.settings_page.as_mut() {
                page.error = None;
            }
        }
        Err(message) => {
            if let Some(page) = app.settings_page.as_mut() {
                page.error = Some((descriptor.key, message));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::app::Mode;
    use crate::app::update::update;
    use crate::test_util::{app_80x24, press};
    use crate::ui::wrap::MessageLayout;

    fn at(app: &mut App, key: &str) {
        let i = CATALOG.iter().position(|d| d.key == key).expect("a row");
        app.settings_page.as_mut().expect("open").cursor = i;
    }

    fn open_at(key: &str) -> App {
        let mut app = app_80x24();
        press(&mut app, ":settings<CR>");
        at(&mut app, key);
        app.effects.clear();
        app
    }

    fn saved(key: &'static str, settings: Settings) -> Action {
        Action::SettingSaved {
            key,
            result: Ok(Box::new(settings)),
        }
    }

    #[test]
    fn the_command_opens_the_page_and_esc_closes_it() {
        let mut app = app_80x24();
        press(&mut app, ":settings<CR>");
        assert_eq!(app.settings_page, Some(SettingsPage::default()));
        assert_eq!(app.mode, Mode::Normal);
        press(&mut app, "<Esc>");
        assert_eq!(app.settings_page, None);
    }

    #[test]
    fn keys_move_the_cursor_and_do_not_reach_the_room_underneath() {
        let mut app = app_80x24();
        let focus = app.focus;
        let room = app.current_room.clone();
        press(&mut app, ":settings<CR>jjj");
        assert_eq!(app.settings_page.as_ref().unwrap().cursor, 3);
        press(&mut app, "k");
        assert_eq!(app.settings_page.as_ref().unwrap().cursor, 2);
        press(&mut app, "G");
        assert_eq!(
            app.settings_page.as_ref().unwrap().cursor,
            CATALOG.len() - 1
        );
        press(&mut app, "jj");
        assert_eq!(
            app.settings_page.as_ref().unwrap().cursor,
            CATALOG.len() - 1
        );
        press(&mut app, "g");
        assert_eq!(app.settings_page.as_ref().unwrap().cursor, 0);
        assert_eq!((app.focus, &app.current_room), (focus, &room));
    }

    #[test]
    fn space_toggles_a_boolean_and_asks_for_a_save() {
        let mut app = open_at("inline_images");
        press(&mut app, " ");
        assert_eq!(
            app.effects,
            [Effect::SaveSetting {
                key: "inline_images",
                value: SettingValue::Bool(false)
            }]
        );
        assert!(
            app.settings.inline_images,
            "nothing is in use until the save is answered"
        );
    }

    #[test]
    fn l_and_h_cycle_an_enum_both_ways() {
        let mut app = open_at("link_preview");
        press(&mut app, "l");
        press(&mut app, "h");
        assert_eq!(
            app.effects,
            [
                Effect::SaveSetting {
                    key: "link_preview",
                    value: SettingValue::Text("normal".into())
                },
                Effect::SaveSetting {
                    key: "link_preview",
                    value: SettingValue::Text("off".into())
                },
            ]
        );
    }

    #[test]
    fn enter_types_a_number_and_confirms_it() {
        let mut app = open_at("sidebar_width");
        press(&mut app, "<CR>");
        assert_eq!(
            app.settings_page.as_ref().unwrap().edit.as_deref(),
            Some("28")
        );
        press(&mut app, "<BS><BS>40<CR>");
        assert_eq!(app.settings_page.as_ref().unwrap().edit, None);
        assert_eq!(
            app.effects,
            [Effect::SaveSetting {
                key: "sidebar_width",
                value: SettingValue::Int(40)
            }]
        );
    }

    #[test]
    fn esc_cancels_an_edit_and_writes_nothing() {
        let mut app = open_at("history_size");
        press(&mut app, "<CR>9<Esc>");
        assert!(app.effects.is_empty());
        assert_eq!(app.settings_page.as_ref().unwrap().edit, None);
        assert!(
            app.settings_page.is_some(),
            "Esc ends the edit, not the page"
        );
    }

    #[test]
    fn q_is_text_inside_an_edit_and_closes_outside_one() {
        let mut app = open_at("ffmpeg");
        press(&mut app, "<CR>q");
        assert!(app.settings_page.is_some());
        assert_eq!(
            app.settings_page.as_ref().unwrap().edit.as_deref(),
            Some("ffmpegq")
        );
        press(&mut app, "<Esc>q");
        assert_eq!(app.settings_page, None);
    }

    #[test]
    fn text_that_is_not_a_number_is_refused_at_once() {
        let mut app = open_at("history_size");
        press(&mut app, "<CR><C-u>abc<CR>");
        assert!(app.effects.is_empty());
        let (key, message) = app.settings_page.as_ref().unwrap().error.clone().unwrap();
        assert_eq!(key, "history_size");
        assert!(message.contains("number"), "{message}");
    }

    #[test]
    fn a_refused_save_shows_the_reason_and_keeps_the_value() {
        let mut app = open_at("sidebar_width");
        update(
            &mut app,
            Action::SettingSaved {
                key: "sidebar_width",
                result: Err("sidebar_width: must be between 10 and 60".into()),
            },
        );
        assert_eq!(
            app.settings.sidebar_width,
            Settings::default().sidebar_width
        );
        let (key, message) = app.settings_page.as_ref().unwrap().error.clone().unwrap();
        assert_eq!(key, "sidebar_width");
        assert!(message.contains("10") && message.contains("60"));
        press(&mut app, "j");
        assert_eq!(
            app.settings_page.as_ref().unwrap().error,
            None,
            "moving clears it"
        );
    }

    #[test]
    fn a_live_setting_takes_effect_when_the_save_is_answered() {
        let mut app = open_at("sidebar_width");
        let new = Settings {
            sidebar_width: 40,
            ..Settings::default()
        };
        update(&mut app, saved("sidebar_width", new));
        assert_eq!(app.settings.sidebar_width, 40);
        assert!(app.settings_restart.is_empty());
    }

    #[test]
    fn the_layout_follows_the_setting_without_a_restart() {
        let mut app = open_at("message_layout");
        let new = Settings {
            message_layout: MessageLayout::TwoLine,
            ..Settings::default()
        };
        update(&mut app, saved("message_layout", new));
        assert_eq!(app.message_layout, MessageLayout::TwoLine);
    }

    #[test]
    fn a_save_moves_only_its_own_setting() {
        let mut app = open_at("sidebar_width");
        app.settings.history_size = 77;
        let new = Settings {
            sidebar_width: 33,
            history_size: 5,
            ..Settings::default()
        };
        update(&mut app, saved("sidebar_width", new));
        assert_eq!(
            (app.settings.sidebar_width, app.settings.history_size),
            (33, 77)
        );
    }

    /// No setting is restart-only today, so the machinery is tried with a row that says it is.
    const RESTART_ROW: Descriptor = Descriptor {
        key: "keymap_preset",
        kind: Kind::Choice(&["vim", "vim-extras"]),
        apply: Apply::Restart,
        default: "vim",
        note: "",
    };

    #[test]
    fn a_restart_only_setting_is_saved_and_marked() {
        let mut app = open_at("keymap_preset");
        let new = Settings {
            keymap_preset: crate::config::settings::KeymapPreset::VimExtras,
            ..Settings::default()
        };
        apply_saved(&mut app, &RESTART_ROW, Ok(new));
        assert_eq!(
            app.settings.keymap_preset,
            Settings::default().keymap_preset
        );
        assert!(awaits_restart(&app, &RESTART_ROW));
        assert_eq!(shown_value(&app, &RESTART_ROW), "vim-extras");
        // Cycling on from the saved value starts at the saved value, not the running one.
        press(&mut app, "l");
        assert_eq!(
            app.effects,
            [Effect::SaveSetting {
                key: "keymap_preset",
                value: SettingValue::Text("vim".into())
            }]
        );
        apply_saved(&mut app, &RESTART_ROW, Ok(Settings::default()));
        assert!(
            !awaits_restart(&app, &RESTART_ROW),
            "back at the running value"
        );
    }

    #[test]
    fn the_preset_is_live_and_not_marked() {
        let mut app = open_at("keymap_preset");
        let new = Settings {
            keymap_preset: crate::config::settings::KeymapPreset::VimExtras,
            ..Settings::default()
        };
        update(&mut app, saved("keymap_preset", new));
        assert_eq!(
            app.settings.keymap_preset,
            crate::config::settings::KeymapPreset::VimExtras
        );
        let d = catalog::find("keymap_preset").unwrap();
        assert!(!awaits_restart(&app, d));
    }

    #[test]
    fn the_command_is_listed_in_help() {
        let lines = crate::app::help::build(&app_80x24().keymap);
        assert!(
            lines.iter().any(|l| format!("{l:?}").contains(":settings")),
            "{lines:?}"
        );
    }
}
