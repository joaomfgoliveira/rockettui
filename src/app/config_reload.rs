//! Reloading the config files into the running app (the `config-reload` spec).
//!
//! A reload is an `Effect::ReloadConfig` (the file IO and the loader's checks), answered by
//! `Action::ConfigReloaded` or `Action::ConfigReloadFailed`. A good answer replaces the settings,
//! keymap, theme and gallery all at once and keeps the config that was running for one `undo`; a
//! bad one changes nothing. The connection is not part of it: `Reloaded` has none.

use crate::app::{App, StatusMsg};
use crate::config::{ReloadFailure, Reloaded, THEME_NOTICE_PREFIX};
use crate::effect::Effect;

/// Ask for a reload.
pub fn start(app: &mut App) {
    app.effects.push(Effect::ReloadConfig);
}

/// The file watcher saw a change: reload, unless `auto_reload` is off.
pub fn on_files_changed(app: &mut App) {
    if app.settings.auto_reload {
        start(app);
    }
}

/// A valid reload: swap everything, remember what was running.
pub fn on_reloaded(app: &mut App, reloaded: Reloaded) {
    let previous = swap_in(app, reloaded);
    app.previous_config = Some(previous);
    app.status_msg = Some(StatusMsg::Info("Config reloaded".to_string()));
}

/// An invalid reload: nothing changes, and the kept config stays as it was.
pub fn on_failed(app: &mut App, failure: &ReloadFailure) {
    app.status_msg = Some(StatusMsg::Error(failure.line()));
}

/// `:reload undo`: put back the config from before the last reload. A second call goes forward
/// again, because what was running is kept in its place.
pub fn undo(app: &mut App) -> Result<(), String> {
    let Some(previous) = app.previous_config.take() else {
        return Err("Nothing to undo".to_string());
    };
    let current = swap_in(app, previous);
    app.previous_config = Some(current);
    app.status_msg = Some(StatusMsg::Info("Config reload undone".to_string()));
    Ok(())
}

/// Replace the running config with `new` and return what was running. Closes the pages that show
/// config, and drops a half-typed key sequence, because both were made for the old config. The
/// room, drafts, scroll position and connection are not touched.
fn swap_in(app: &mut App, new: Reloaded) -> Reloaded {
    let old_settings = std::mem::replace(&mut app.settings, new.settings);
    let old_keymap = std::mem::replace(&mut app.keymap, new.keymap);
    // What is drawn now, which may be a theme picked and not saved.
    let old_theme = std::mem::replace(&mut app.theme, new.theme);
    let old_gallery = std::mem::replace(&mut app.gallery, new.gallery);
    // The theme notices belong to the files; the connection warnings are from the start.
    let (old_notices, kept): (Vec<String>, Vec<String>) = std::mem::take(&mut app.warnings)
        .into_iter()
        .partition(|w| w.starts_with(THEME_NOTICE_PREFIX));
    app.warnings = kept;
    app.warnings.extend(new.warnings);
    app.message_layout = app.settings.message_layout;
    app.theme_active = app.settings.theme.clone();
    app.settings_restart.clear();
    app.settings_page = None;
    app.theme_picker = None;
    app.keymap_page = None;
    app.help = None;
    app.matcher.reset();
    Reloaded {
        settings: old_settings,
        keymap: old_keymap,
        theme: old_theme,
        gallery: old_gallery,
        warnings: old_notices,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::app::update::update;
    use crate::test_util::{app_with_config, config_from_toml, press, temp_config_dir};

    fn reloaded(toml: &str) -> Reloaded {
        Reloaded::from(config_from_toml(toml))
    }

    fn app() -> App {
        app_with_config(crate::config::Config::default(), 80, 24)
    }

    fn status(app: &App) -> String {
        match &app.status_msg {
            Some(StatusMsg::Info(text) | StatusMsg::Error(text)) => text.clone(),
            None => String::new(),
        }
    }

    #[test]
    fn a_reload_swaps_settings_and_keeps_the_session() {
        let mut app = app();
        press(&mut app, "<CR>");
        let room = app.current_room.clone();
        assert!(room.is_some());
        app.input.insert_str("half a draft");
        let draft = app.input.text();
        update(
            &mut app,
            Action::ConfigReloaded(Box::new(reloaded(
                "sidebar_width = 33\nmessage_layout = \"two_line\"\n",
            ))),
        );
        assert_eq!(app.settings.sidebar_width, 33);
        assert_eq!(app.message_layout, crate::ui::wrap::MessageLayout::TwoLine);
        assert_eq!(app.current_room, room, "the open room stays");
        assert_eq!(app.input.text(), draft, "the draft stays");
        assert_eq!(status(&app), "Config reloaded");
    }

    #[test]
    fn a_reload_closes_the_pages_and_drops_a_pending_sequence() {
        let mut app = app();
        crate::app::settings_page::open(&mut app);
        assert!(app.settings_page.is_some());
        update(&mut app, Action::ConfigReloaded(Box::new(reloaded(""))));
        assert!(app.settings_page.is_none());

        crate::app::keymap_page::open(&mut app);
        crate::app::theme_picker::open(&mut app);
        app.help = Some(0);
        update(&mut app, Action::ConfigReloaded(Box::new(reloaded(""))));
        assert!(app.keymap_page.is_none() && app.theme_picker.is_none() && app.help.is_none());

        let mut app = self::app();
        press(&mut app, "g");
        assert!(app.keys_pending());
        update(&mut app, Action::ConfigReloaded(Box::new(reloaded(""))));
        assert!(!app.keys_pending());
    }

    #[test]
    fn the_theme_of_the_files_replaces_a_picked_one() {
        let mut app = app();
        let file_theme = app.theme.clone();
        let other = app
            .gallery
            .names()
            .into_iter()
            .find(|name| *name != app.theme_active)
            .expect("the gallery has more than one theme")
            .to_string();
        let entry = app.gallery.get(&other).expect("listed name").theme.clone();
        app.theme = entry;
        app.theme_active = other;
        assert_ne!(app.theme, file_theme);
        update(&mut app, Action::ConfigReloaded(Box::new(reloaded(""))));
        assert_eq!(app.theme, file_theme);
        assert_eq!(app.theme_active, app.settings.theme);
    }

    #[test]
    fn a_failed_reload_changes_nothing_and_says_why() {
        let dir = temp_config_dir(
            "reload-fail",
            &[("config.toml", "sidebar_width = 99\nhistory_size = \"x\"\n")],
        );
        let failure = crate::config::reload_dir(&dir)
            .err()
            .expect("the files are invalid");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(failure.more, 1);
        assert!(failure.first.contains("config.toml"), "{}", failure.first);

        let mut app = app();
        let before = app.settings.clone();
        let keymap = app.keymap.clone();
        update(&mut app, Action::ConfigReloadFailed(failure));
        assert_eq!(app.settings, before);
        assert!(app.keymap == keymap);
        assert!(app.previous_config.is_none());
        let line = status(&app);
        assert!(line.starts_with("Reload failed: config.toml"), "{line}");
        assert!(line.ends_with("(+1 more)"), "{line}");
        assert!(matches!(app.status_msg, Some(StatusMsg::Error(_))));
    }

    #[test]
    fn a_keymap_that_locks_the_user_out_fails_the_reload() {
        let dir = temp_config_dir(
            "reload-lockout",
            &[(
                "keymap.toml",
                "[insert]\n\"<Esc>\" = \"none\"\n\"<C-c>\" = \"none\"\n",
            )],
        );
        let result = crate::config::reload_dir(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        let Err(failure) = result else {
            panic!("a keymap with no way out of insert mode must fail");
        };
        assert!(failure.first.contains("keymap.toml"), "{}", failure.first);
    }

    #[test]
    fn undo_goes_back_and_a_second_undo_goes_forward() {
        let mut app = app();
        update(
            &mut app,
            Action::ConfigReloaded(Box::new(reloaded("sidebar_width = 33\n"))),
        );
        let original = crate::config::Settings::default().sidebar_width;
        assert_eq!(app.settings.sidebar_width, 33);
        undo(&mut app).unwrap();
        assert_eq!(app.settings.sidebar_width, original);
        undo(&mut app).unwrap();
        assert_eq!(app.settings.sidebar_width, 33);
    }

    #[test]
    fn nothing_to_undo_says_so() {
        let mut app = app();
        let before = app.settings.clone();
        assert_eq!(undo(&mut app), Err("Nothing to undo".to_string()));
        assert_eq!(app.settings, before);
    }

    #[test]
    fn a_failed_reload_leaves_the_undo_slot_alone() {
        let mut app = app();
        update(
            &mut app,
            Action::ConfigReloaded(Box::new(reloaded("sidebar_width = 33\n"))),
        );
        let slot = app.previous_config.clone();
        update(
            &mut app,
            Action::ConfigReloadFailed(ReloadFailure {
                first: "config.toml: bad".to_string(),
                more: 0,
            }),
        );
        assert!(app.previous_config == slot);
        undo(&mut app).unwrap();
        assert_eq!(
            app.settings.sidebar_width,
            crate::config::Settings::default().sidebar_width
        );
    }

    #[test]
    fn a_file_change_reloads_only_with_auto_reload_on() {
        let mut app = app();
        app.effects.clear();
        update(&mut app, Action::ConfigFilesChanged);
        assert_eq!(app.effects.pop(), Some(Effect::ReloadConfig));
        app.settings.auto_reload = false;
        update(&mut app, Action::ConfigFilesChanged);
        assert!(app.effects.is_empty());
    }

    #[test]
    fn connection_warnings_survive_and_theme_notices_follow_the_files() {
        let mut app = app();
        app.warnings = vec![
            "config.toml holds the token but is mode 0644: chmod 600 it".to_string(),
            format!("{THEME_NOTICE_PREFIX}\"gone\" does not exist, using rockettui"),
        ];
        update(&mut app, Action::ConfigReloaded(Box::new(reloaded(""))));
        assert_eq!(
            app.warnings,
            vec!["config.toml holds the token but is mode 0644: chmod 600 it".to_string()]
        );
    }
}
