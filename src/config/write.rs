//! Saving one setting back to `config.toml` (the `settings-page` and `configuration` specs).
//!
//! With `keymap_edit` the only code that writes a config file, and only called for an explicit save
//! from the settings page (this module) or the keymap page (`keymap_edit`, which shares
//! `write_atomic`). `config.toml` may hold the token, so:
//! - the text is edited with `toml_edit`, which keeps every other line, comment and key as it was;
//! - the new text is checked with the loader's own validators before anything is replaced;
//! - the file is replaced atomically, from a temp file that is mode 0600 from its first byte;
//! - no error carries text of the document: only the key and the validator's message.

use super::diag::{ConfigFile, Severity, parse_table};
use super::paths::read_source;
use super::{Settings, connection, settings};
use std::fmt;
use std::path::Path;
use toml_edit::{DocumentMut, Item, Value};

/// A value the settings page can write. The page builds it from a descriptor's kind, so it is
/// never a table or an array.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingValue {
    Bool(bool),
    Int(i64),
    Text(String),
}

/// Why a save did not happen. The text is for the page; it holds a key name and a validator
/// message, never a line of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveError(String);

impl SaveError {
    pub(super) fn new(message: impl Into<String>) -> Self {
        SaveError(message.into())
    }

    pub fn message(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// `current` with `key` set to `value` at the top level. Every other byte of an existing document
/// is kept, and so is the comment after an existing value. `None` (no file) starts an empty one.
pub fn edited_text(
    current: Option<&str>,
    key: &str,
    value: &SettingValue,
) -> Result<String, SaveError> {
    let mut doc: DocumentMut = match current {
        Some(text) => text
            .parse()
            // The parser's own error would print the source line, which may hold the token.
            .map_err(|_| SaveError::new("config.toml is not valid TOML; fix it by hand first"))?,
        None => DocumentMut::new(),
    };
    let mut new: Value = match value {
        SettingValue::Bool(b) => (*b).into(),
        SettingValue::Int(n) => (*n).into(),
        SettingValue::Text(s) => s.as_str().into(),
    };
    match doc.get_mut(key) {
        Some(Item::Value(old)) => {
            *new.decor_mut() = old.decor().clone();
            *old = new;
        }
        Some(_) => {
            return Err(SaveError::new(format!(
                "{key}: the file has a table here, not a plain value"
            )));
        }
        None => {
            doc[key] = Item::Value(new);
        }
    }
    Ok(doc.to_string())
}

/// Run `text` through the validators startup uses for `config.toml`. `Ok` is the settings it
/// gives; the error is the first problem, as `key: message`.
pub fn validate(text: &str) -> Result<Settings, SaveError> {
    let mut problems = Vec::new();
    if parse_table(ConfigFile::Config, text, &mut problems).is_none() {
        return Err(first_error(&problems));
    }
    let parsed = settings::parse(Some(text), &mut problems);
    connection::parse_file(Some(text), &mut problems);
    if problems.iter().any(|p| p.severity == Severity::Error) {
        return Err(first_error(&problems));
    }
    Ok(parsed)
}

pub(super) fn first_error(problems: &[super::Problem]) -> SaveError {
    let problem = problems.iter().find(|p| p.severity == Severity::Error);
    let Some(problem) = problem else {
        return SaveError::new("config.toml is not valid");
    };
    let message = crate::ui::sanitize::sanitize_line(&problem.message);
    match &problem.key {
        Some(key) => SaveError::new(format!(
            "{}: {message}",
            crate::ui::sanitize::sanitize_line(key)
        )),
        None => SaveError::new(message.into_owned()),
    }
}

/// Set `key` in `<dir>/config.toml` and return the settings the new file gives. Creates the file
/// (mode 0600) and `dir` when they are missing. Nothing is written when the new text would not
/// pass `validate`.
pub fn save_setting(dir: &Path, key: &str, value: &SettingValue) -> Result<Settings, SaveError> {
    let mut read_problems = Vec::new();
    let current = read_source(dir, ConfigFile::Config, &mut read_problems);
    if let Some(problem) = read_problems.first() {
        return Err(SaveError::new(format!("config.toml: {}", problem.message)));
    }
    let text = edited_text(current.as_deref(), key, value)?;
    let parsed = validate(&text)?;
    if key == "keymap_preset" {
        // The preset also builds the keymap, so the user's rows must still work on it.
        let rows = super::keymap_edit::read_keymap_text(dir)?;
        super::keymap_edit::build_checked(parsed.keymap_preset, rows.as_deref()).map_err(|e| {
            SaveError::new(format!("keymap.toml does not work with that preset ({e})"))
        })?;
    }
    write_atomic(dir, ConfigFile::Config, &text)
        .map_err(|e| SaveError::new(format!("cannot write config.toml ({})", e.kind())))?;
    Ok(parsed)
}

/// Replace `file` of `dir` with `text`, and tell `seen` so the file watcher does not reload the
/// app's own write.
pub(super) fn write_atomic(dir: &Path, file: ConfigFile, text: &str) -> std::io::Result<()> {
    let before = super::seen::before_write(dir, file);
    replace_file(dir, file, text)?;
    super::seen::note_write(dir, file, before, text);
    Ok(())
}

#[cfg(unix)]
fn replace_file(dir: &Path, file: ConfigFile, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    std::fs::create_dir_all(dir)?;
    let path = dir.join(file.file_name());
    // Replace the file a symlink points at, not the link.
    let target = std::fs::canonicalize(&path).unwrap_or(path);
    let parent = target.parent().unwrap_or(dir);
    let existing_mode = std::fs::metadata(&target)
        .ok()
        .map(|m| m.permissions().mode() & 0o7777);
    let temp = parent.join(format!(".{}.tmp-{}", file.file_name(), std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let result = (|| {
        // 0600 from the first byte: the token is never readable by others, not even briefly.
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(text.as_bytes())?;
        if let Some(mode) = existing_mode {
            file.set_permissions(std::fs::Permissions::from_mode(mode))?;
        }
        file.sync_all()?;
        std::fs::rename(&temp, &target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

#[cfg(not(unix))]
fn replace_file(dir: &Path, file: ConfigFile, text: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(file.file_name());
    let temp = dir.join(format!(".{}.tmp", file.file_name()));
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, &path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::temp_config_dir;

    const FILE: &str = "# my config\nserver_url = \"https://chat.example.org\"\ntoken = \"SECRET-TOKEN-VALUE\"\n\nsidebar_width = 30 # keep it narrow\nhistory_size = 100\n";

    fn read(dir: &Path) -> String {
        std::fs::read_to_string(dir.join("config.toml")).unwrap()
    }

    #[test]
    fn existing_value_changes_and_everything_else_stays() {
        let out = edited_text(Some(FILE), "sidebar_width", &SettingValue::Int(40)).unwrap();
        assert_eq!(
            out,
            FILE.replace("sidebar_width = 30", "sidebar_width = 40")
        );
    }

    #[test]
    fn a_new_key_is_appended_after_the_rest() {
        let out = edited_text(Some(FILE), "inline_images", &SettingValue::Bool(false)).unwrap();
        assert!(out.starts_with(FILE));
        assert!(out.ends_with("inline_images = false\n"), "{out}");
    }

    #[test]
    fn no_file_starts_with_only_the_key() {
        let out = edited_text(
            None,
            "message_layout",
            &SettingValue::Text("two_line".into()),
        )
        .unwrap();
        assert_eq!(out, "message_layout = \"two_line\"\n");
    }

    #[test]
    fn invalid_toml_is_refused_without_quoting_it() {
        let err = edited_text(
            Some("token = \"SECRET\nbroken ="),
            "history_size",
            &SettingValue::Int(5),
        )
        .unwrap_err();
        assert!(!err.message().contains("SECRET"), "{err}");
    }

    #[test]
    fn a_table_where_a_value_goes_is_refused() {
        let err = edited_text(
            Some("[open]\nimage = [\"x\"]\n"),
            "open",
            &SettingValue::Int(1),
        )
        .unwrap_err();
        assert!(err.message().starts_with("open:"), "{err}");
    }

    #[test]
    fn save_keeps_comments_and_the_token_byte_for_byte() {
        let dir = temp_config_dir("write-keep", &[("config.toml", FILE)]);
        let settings = save_setting(&dir, "sidebar_width", &SettingValue::Int(40)).unwrap();
        assert_eq!(settings.sidebar_width, 40);
        let after = read(&dir);
        assert!(after.contains("token = \"SECRET-TOKEN-VALUE\"\n"));
        assert!(after.contains("# my config\n"));
        assert!(after.contains("sidebar_width = 40 # keep it narrow\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_invalid_value_leaves_the_file_alone_and_names_the_range() {
        let dir = temp_config_dir("write-invalid", &[("config.toml", FILE)]);
        let err = save_setting(&dir, "sidebar_width", &SettingValue::Int(5)).unwrap_err();
        assert!(err.message().starts_with("sidebar_width:"), "{err}");
        assert!(
            err.message().contains("10") && err.message().contains("60"),
            "{err}"
        );
        assert!(!err.message().contains("SECRET"), "{err}");
        assert_eq!(read(&dir), FILE);
        let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(leftovers.len(), 1, "no temp file stays behind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_file_is_not_touched() {
        let broken = "token = \"SECRET\nsidebar_width =";
        let dir = temp_config_dir("write-broken", &[("config.toml", broken)]);
        let err = save_setting(&dir, "history_size", &SettingValue::Int(10)).unwrap_err();
        assert!(!err.message().contains("SECRET"), "{err}");
        assert_eq!(read(&dir), broken);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn mode_is_kept_on_replace_and_600_on_create() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o7777;

        let dir = temp_config_dir("write-mode", &[("config.toml", FILE)]);
        let path = dir.join("config.toml");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        save_setting(&dir, "history_size", &SettingValue::Int(10)).unwrap();
        assert_eq!(mode(&path), 0o600);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        save_setting(&dir, "history_size", &SettingValue::Int(11)).unwrap();
        assert_eq!(
            mode(&path),
            0o640,
            "an existing mode is kept, not widened or narrowed"
        );
        let _ = std::fs::remove_dir_all(&dir);

        let fresh = temp_config_dir("write-create", &[]).join("nested");
        let settings = save_setting(&fresh, "history_size", &SettingValue::Int(7)).unwrap();
        assert_eq!(settings.history_size, 7);
        assert_eq!(mode(&fresh.join("config.toml")), 0o600);
        assert_eq!(read(&fresh), "history_size = 7\n");
        let _ = std::fs::remove_dir_all(fresh.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_config_is_written_through() {
        let dir = temp_config_dir("write-link", &[("real.toml", "history_size = 5\n")]);
        std::os::unix::fs::symlink(dir.join("real.toml"), dir.join("config.toml")).unwrap();
        save_setting(&dir, "history_size", &SettingValue::Int(9)).unwrap();
        assert!(
            dir.join("config.toml")
                .symlink_metadata()
                .unwrap()
                .is_symlink()
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("real.toml")).unwrap(),
            "history_size = 9\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_preset_that_breaks_the_users_keymap_is_refused_and_nothing_is_written() {
        // The keymap is built with the new preset before anything is written; a file that cannot
        // be built stops the save.
        let dir = temp_config_dir(
            "write-preset",
            &[
                ("config.toml", "history_size = 5\n"),
                ("keymap.toml", "[normal]\n\"<Bogus>\" = \"move_down\"\n"),
            ],
        );
        let err = save_setting(
            &dir,
            "keymap_preset",
            &SettingValue::Text("vim-extras".into()),
        )
        .unwrap_err();
        assert!(err.message().contains("keymap.toml"), "{err}");
        assert_eq!(read(&dir), "history_size = 5\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_preset_that_works_with_the_users_keymap_is_saved() {
        let dir = temp_config_dir(
            "write-preset-ok",
            &[("keymap.toml", "[normal]\n\"<C-n>\" = \"move_down\"\n")],
        );
        let settings = save_setting(
            &dir,
            "keymap_preset",
            &SettingValue::Text("vim-extras".into()),
        )
        .unwrap();
        assert_eq!(
            settings.keymap_preset,
            crate::config::settings::KeymapPreset::VimExtras
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validation_covers_text_and_enum_settings() {
        assert!(validate("timestamp_format = \"%H:%M:%S\"\n").is_ok());
        assert!(validate("message_layout = \"wide\"\n").is_err());
        assert!(validate("ffmpeg = \"\"\n").is_err());
    }
}
