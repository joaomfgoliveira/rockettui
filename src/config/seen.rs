//! What the running app last saw of each config file, so the file watcher can tell an outside edit
//! from the app's own write (the `config-reload` spec).
//!
//! Each file is remembered as a digest of its text (`None` for an absent file). The loader notes
//! what it read, and `write_atomic` notes what it wrote, but only when the file still held what
//! the app had seen just before the write: an edit that landed in between stays unseen, so the
//! watcher reloads it. The digest is not a security measure and nothing of the text is kept.
//!
//! The state is per process and keyed by directory, because the writers (the settings page and
//! the keymap page) have no `App` to hand it to.

use super::diag::ConfigFile;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

/// A digest of the text of a file, `None` for a file that is absent.
type Digest = Option<u64>;

static SEEN: LazyLock<Mutex<HashMap<(PathBuf, ConfigFile), Digest>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

const FILES: [ConfigFile; 3] = [ConfigFile::Config, ConfigFile::Keymap, ConfigFile::Theme];

fn digest(text: Option<&str>) -> Digest {
    text.map(|text| {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        hasher.finish()
    })
}

fn read_digest(dir: &Path, file: ConfigFile) -> Digest {
    digest(
        std::fs::read_to_string(dir.join(file.file_name()))
            .ok()
            .as_deref(),
    )
}

fn with_seen<T>(f: impl FnOnce(&mut HashMap<(PathBuf, ConfigFile), Digest>) -> T) -> T {
    // A poisoned lock only means another thread panicked; the map is still a valid map.
    let mut guard = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// The loader read `file` of `dir` and got `text` (`None` when it is absent or unreadable).
pub fn note_read(dir: &Path, file: ConfigFile, text: Option<&str>) {
    let digest = digest(text);
    with_seen(|seen| seen.insert((dir.to_path_buf(), file), digest));
}

/// The digest of `file` as it is on disk right now, taken just before the app writes it.
pub fn before_write(dir: &Path, file: ConfigFile) -> Digest {
    read_digest(dir, file)
}

/// The app wrote `text` to `file` of `dir`; `before` is `before_write`'s answer. The write is
/// counted as seen only if the file held what the app had seen, so an edit made in between is
/// still reloaded.
pub fn note_write(dir: &Path, file: ConfigFile, before: Digest, text: &str) {
    let after = digest(Some(text));
    with_seen(|seen| {
        let key = (dir.to_path_buf(), file);
        if seen.get(&key) == Some(&before) {
            seen.insert(key, after);
        }
    });
}

/// True when the three files of `dir` are all as the app last saw them. A file the app has never
/// read counts as changed.
pub fn unchanged(dir: &Path) -> bool {
    with_seen(|seen| {
        FILES
            .iter()
            .all(|file| seen.get(&(dir.to_path_buf(), *file)) == Some(&read_digest(dir, *file)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::temp_config_dir;

    #[test]
    fn a_file_the_app_never_read_counts_as_changed() {
        let dir = temp_config_dir("seen-never", &[("config.toml", "a = 1\n")]);
        assert!(!unchanged(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_the_loader_read_is_unchanged_until_the_file_differs() {
        let dir = temp_config_dir("seen-read", &[("config.toml", "sidebar_width = 30\n")]);
        let _ = crate::config::load_from_dir(&dir);
        assert!(unchanged(&dir), "absent files count as read too");
        std::fs::write(dir.join("config.toml"), "sidebar_width = 31\n").unwrap();
        assert!(!unchanged(&dir));
        let _ = crate::config::load_from_dir(&dir);
        assert!(unchanged(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_own_write_is_seen_and_an_edit_in_between_is_not() {
        let dir = temp_config_dir("seen-write", &[("config.toml", "sidebar_width = 30\n")]);
        let _ = crate::config::load_from_dir(&dir);

        // The app writes: nothing to reload afterwards.
        crate::config::write::write_atomic(&dir, ConfigFile::Config, "sidebar_width = 40\n")
            .unwrap();
        assert!(unchanged(&dir), "the app's own write is not a change");

        // An editor changes the file, then the app writes on top of it.
        std::fs::write(dir.join("config.toml"), "sidebar_width = 41\n").unwrap();
        crate::config::write::write_atomic(&dir, ConfigFile::Config, "sidebar_width = 42\n")
            .unwrap();
        assert!(!unchanged(&dir), "the editor's change was never loaded");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
