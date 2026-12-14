//! Watching the config directory for edits (the `config-reload` spec).
//!
//! The directory is watched, not the files: an editor that saves through a temporary file and a
//! rename replaces the file, and a watch on the old one would be lost. Events for the three file
//! names are debounced, and once the directory has been quiet for `QUIET` the files are compared
//! with what the app last saw (`config::seen`). Only a real difference sends
//! `Action::ConfigFilesChanged`, so the app's own writes never cause a reload.
//!
//! The reducer decides what a change means (it drops it when `auto_reload` is off); this module
//! never reads a setting and never reads a file's text beyond a digest.

use crate::action::Action;
use crate::config::diag::ConfigFile;
use crate::config::seen;
use notify::{EventKind, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::mpsc::{Sender, UnboundedReceiver, unbounded_channel};

/// How long the directory must be quiet before the files are looked at.
pub const QUIET: Duration = Duration::from_millis(300);

/// True for the path of one of the three config files.
fn is_config_file(path: &Path) -> bool {
    path.file_name().is_some_and(|name| {
        [ConfigFile::Config, ConfigFile::Keymap, ConfigFile::Theme]
            .iter()
            .any(|file| name == file.file_name())
    })
}

/// Keeps the watch alive; dropping it stops the watch and the task.
pub struct ConfigWatch {
    _watcher: notify::RecommendedWatcher,
}

/// Start watching `dir`. Fails, with a reason for the status row, when the directory is missing
/// or the platform cannot watch it. A missing directory is never created.
pub fn spawn(dir: PathBuf, tx: Sender<Action>) -> Result<ConfigWatch, String> {
    if !dir.is_dir() {
        return Err("the config directory does not exist".to_string());
    }
    let (event_tx, event_rx) = unbounded_channel::<()>();
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        if let Ok(event) = result
            && !matches!(event.kind, EventKind::Access(_))
            && event.paths.iter().any(|path| is_config_file(path))
        {
            let _ = event_tx.send(());
        }
    })
    .map_err(|e| format!("cannot watch the config directory ({e})"))?;
    watcher
        .watch(&dir, RecursiveMode::NonRecursive)
        .map_err(|e| format!("cannot watch the config directory ({e})"))?;
    tokio::spawn(settle(event_rx, QUIET, move || {
        let dir = dir.clone();
        let tx = tx.clone();
        async move {
            let unchanged = tokio::task::spawn_blocking(move || seen::unchanged(&dir))
                .await
                .unwrap_or(true);
            if !unchanged {
                let _ = tx.send(Action::ConfigFilesChanged).await;
            }
        }
    }));
    Ok(ConfigWatch { _watcher: watcher })
}

/// For each burst of events, wait until none has come for `quiet`, then run `settled` once.
/// Ends when the senders are gone.
async fn settle<F, Fut>(mut events: UnboundedReceiver<()>, quiet: Duration, mut settled: F)
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    while events.recv().await.is_some() {
        loop {
            match tokio::time::timeout(quiet, events.recv()).await {
                Ok(Some(())) => {}
                Ok(None) => return,
                Err(_) => break,
            }
        }
        settled().await;
    }
}

/// Drain what is queued, for tests that wait for "nothing arrives".
#[cfg(test)]
fn drain(rx: &mut tokio::sync::mpsc::Receiver<Action>) -> usize {
    let mut n = 0;
    while rx.try_recv().is_ok() {
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::temp_config_dir;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::sync::mpsc::Receiver;

    #[test]
    fn only_the_three_files_count() {
        for name in ["config.toml", "keymap.toml", "theme.toml"] {
            assert!(is_config_file(
                Path::new("/x/rockettui").join(name).as_path()
            ));
        }
        assert!(!is_config_file(Path::new(
            "/x/rockettui/.config.toml.tmp-1"
        )));
        assert!(!is_config_file(Path::new("/x/rockettui/other.toml")));
    }

    #[tokio::test(start_paused = true)]
    async fn a_burst_of_events_settles_once() {
        let (tx, rx) = unbounded_channel();
        let count = Arc::new(AtomicUsize::new(0));
        let seen_count = count.clone();
        let task = tokio::spawn(settle(rx, QUIET, move || {
            seen_count.fetch_add(1, Ordering::SeqCst);
            async {}
        }));
        // A save through a temporary file and a rename: several events close together.
        for _ in 0..5 {
            tx.send(()).unwrap();
            tokio::time::advance(Duration::from_millis(50)).await;
        }
        assert_eq!(
            count.load(Ordering::SeqCst),
            0,
            "still inside the quiet time"
        );
        tokio::time::advance(QUIET + Duration::from_millis(10)).await;
        tokio::task::yield_now().await;
        assert_eq!(count.load(Ordering::SeqCst), 1);
        // A later edit is a second burst. Let the task see the event and arm its timer first.
        tx.send(()).unwrap();
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        tokio::time::advance(QUIET + Duration::from_millis(10)).await;
        tokio::task::yield_now().await;
        assert_eq!(count.load(Ordering::SeqCst), 2);
        drop(tx);
        task.await.unwrap();
    }

    async fn next_change(rx: &mut Receiver<Action>, wait: Duration) -> bool {
        matches!(
            tokio::time::timeout(wait, rx.recv()).await,
            Ok(Some(Action::ConfigFilesChanged))
        )
    }

    #[tokio::test]
    async fn an_editor_save_is_reported_once_and_an_own_write_never() {
        let dir = temp_config_dir("watch-real", &[("config.toml", "sidebar_width = 30\n")]);
        let _ = crate::config::load_from_dir(&dir);
        let (tx, mut rx) = tokio::sync::mpsc::channel(8);
        let _watch = spawn(dir.clone(), tx).expect("the directory can be watched");
        let wait = QUIET * 6;

        // The app's own write.
        crate::config::write::save_setting(
            &dir,
            "sidebar_width",
            &crate::config::write::SettingValue::Int(40),
        )
        .unwrap();
        assert!(
            !next_change(&mut rx, wait).await,
            "own write must not reload"
        );

        // An editor: temporary file, then rename over the config.
        std::fs::write(dir.join(".config.toml.swp"), "sidebar_width = 50\n").unwrap();
        std::fs::rename(dir.join(".config.toml.swp"), dir.join("config.toml")).unwrap();
        assert!(
            next_change(&mut rx, wait).await,
            "an editor save must be seen"
        );
        assert_eq!(drain(&mut rx), 0, "once, not once per event");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_missing_directory_is_refused_and_not_created() {
        let dir =
            std::env::temp_dir().join(format!("rockettui-test-nowatch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (tx, _rx) = tokio::sync::mpsc::channel(1);
        assert!(spawn(dir.clone(), tx).is_err());
        assert!(!dir.exists());
    }
}
