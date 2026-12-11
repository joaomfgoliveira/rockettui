//! Attaching files from disk to a draft (`file-attach`): the one gate every path passes through,
//! the directory listing the picker and the path completion share, and the read of the file when
//! its upload starts.
//!
//! Blocking: the reads touch the filesystem, so the upload reads off the async threads. Nothing
//! here logs or prints a path or what a file holds, and the types that hold them print lengths
//! only.

use std::ffi::OsString;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The largest file attached, in bytes. The usual upload limit of a Rocket.Chat server is 20 MiB;
/// the server's own setting still decides and shows as a failed row when it is lower.
pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;
/// The most entries one directory listing holds. A bigger directory is cut and says so.
pub const MAX_LIST_ENTRIES: usize = 5000;
/// The most characters of a file name kept.
const MAX_NAME_CHARS: usize = 120;
/// The name used when nothing of the real one is left.
const FALLBACK_NAME: &str = "file";

/// A file that passed the checks: where it is, what it is called, how big it was and its media
/// type. The contents are read only when the upload starts (`read_checked`). `Debug` prints
/// lengths only.
#[derive(Clone, PartialEq, Eq)]
pub struct FileRef {
    path: PathBuf,
    name: String,
    size: u64,
    mime: &'static str,
}

impl FileRef {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The sanitized name the chip, the row and the upload carry.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The size seen when the file was attached.
    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn mime(&self) -> &'static str {
        self.mime
    }
}

impl std::fmt::Debug for FileRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "FileRef {{ path_len: {}, name_len: {}, size: {} }}",
            self.path.as_os_str().len(),
            self.name.len(),
            self.size
        )
    }
}

/// What a chip of the draft holds, and what an upload sends: an image read from the clipboard, or
/// a file on disk that is read when its upload starts. `Debug` prints sizes only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attachment {
    Image(crate::clipboard::ClipboardImage),
    File(FileRef),
}

impl Attachment {
    /// The media type the upload carries.
    pub fn mime(&self) -> &'static str {
        match self {
            Attachment::Image(image) => image.kind.mime(),
            Attachment::File(file) => file.mime(),
        }
    }

    /// The bytes of the upload. Blocking for a file (see `read_checked`).
    pub fn read(&self) -> Result<Vec<u8>, AttachRefused> {
        match self {
            Attachment::Image(image) => Ok(image.bytes.to_vec()),
            Attachment::File(file) => read_checked(file),
        }
    }
}

/// Why a path was not taken. Each one has a fixed message that never names the path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachRefused {
    /// Missing, a directory, a device, a socket or a FIFO.
    NotAFile,
    /// It cannot be opened or read.
    Unreadable,
    /// Over `MAX_FILE_BYTES`.
    TooLarge,
    /// Nothing in it to send.
    Empty,
}

impl AttachRefused {
    pub fn message(self) -> &'static str {
        match self {
            AttachRefused::NotAFile => "Not a file",
            AttachRefused::Unreadable => "That file cannot be read",
            AttachRefused::TooLarge => "File is too large (20 MiB at most)",
            AttachRefused::Empty => "File is empty",
        }
    }
}

/// `raw` with a leading `~` standing for `home`. `~user` and a `~` with no home stay as typed.
pub fn expand_home(raw: &str, home: Option<&Path>) -> PathBuf {
    if let Some(home) = home {
        if raw == "~" {
            return home.to_path_buf();
        }
        if let Some(rest) = raw.strip_prefix("~/") {
            return home.join(rest);
        }
    }
    PathBuf::from(raw)
}

/// The home directory from `$HOME`, when it is an absolute path.
pub fn home_dir(home: Option<OsString>) -> Option<PathBuf> {
    home.map(PathBuf::from).filter(|p| p.is_absolute())
}

/// Check the file at `raw` (`~` expanded) and describe it. A symlink is followed and its target
/// checked. Nothing is opened until the metadata says it is a regular file, so a FIFO cannot
/// block the app.
pub fn resolve(raw: &str, home: Option<&Path>) -> Result<FileRef, AttachRefused> {
    resolve_path(&expand_home(raw.trim(), home))
}

/// `resolve` for a path that is already a path (the picker's), with nothing to expand.
pub fn resolve_path(typed: &Path) -> Result<FileRef, AttachRefused> {
    if typed.as_os_str().is_empty() {
        return Err(AttachRefused::NotAFile);
    }
    let path = std::fs::canonicalize(typed).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => AttachRefused::NotAFile,
        _ => AttachRefused::Unreadable,
    })?;
    let meta = std::fs::metadata(&path).map_err(|_| AttachRefused::Unreadable)?;
    if !meta.is_file() {
        return Err(AttachRefused::NotAFile);
    }
    if meta.len() == 0 {
        return Err(AttachRefused::Empty);
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(AttachRefused::TooLarge);
    }
    open(&path).map_err(|_| AttachRefused::Unreadable)?;
    // The name follows the path as typed, so a link called `report.pdf` is sent as that.
    let name = file_name(typed.file_name().or_else(|| path.file_name()));
    let mime = mime_for(&name);
    Ok(FileRef {
        path,
        name,
        size: meta.len(),
        mime,
    })
}

/// Open for reading without ever blocking on a FIFO that appeared after the check.
fn open(path: &Path) -> std::io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
}

/// Read the file for its upload. The checks run again on the open file, so a file that was
/// replaced, emptied or grown since it was attached is judged by what it is now. At most
/// `MAX_FILE_BYTES` are ever held.
pub fn read_checked(file: &FileRef) -> Result<Vec<u8>, AttachRefused> {
    let mut handle = open(&file.path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => AttachRefused::NotAFile,
        _ => AttachRefused::Unreadable,
    })?;
    let meta = handle.metadata().map_err(|_| AttachRefused::Unreadable)?;
    if !meta.is_file() {
        return Err(AttachRefused::NotAFile);
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(AttachRefused::TooLarge);
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    (&mut handle)
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| AttachRefused::Unreadable)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(AttachRefused::TooLarge);
    }
    if bytes.is_empty() {
        return Err(AttachRefused::Empty);
    }
    Ok(bytes)
}

/// The name a file goes by: the last component with control characters and separators removed,
/// cut to a sane length, or `file` when nothing is left.
pub fn file_name(last: Option<&std::ffi::OsStr>) -> String {
    let raw = last.map(|n| n.to_string_lossy()).unwrap_or_default();
    let cleaned: String = crate::ui::sanitize::sanitize_line(&raw)
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\'))
        .take(MAX_NAME_CHARS)
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        FALLBACK_NAME.to_string()
    } else {
        cleaned.to_string()
    }
}

/// The media type for a file name, from its extension. The server looks at the content too, so
/// a short table is enough; anything else is `application/octet-stream`.
pub fn mime_for(name: &str) -> &'static str {
    let ext = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext.to_ascii_lowercase(),
        _ => return "application/octet-stream",
    };
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "txt" | "log" | "md" => "text/plain",
        "csv" => "text/csv",
        "json" => "application/json",
        "zip" => "application/zip",
        "gz" | "tgz" => "application/gzip",
        "tar" => "application/x-tar",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        _ => "application/octet-stream",
    }
}

/// A size for a chip or a list row: `812 B`, `2.1 KiB`, `14.0 MiB`.
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 3] = ["KiB", "MiB", "GiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// Why the system's file chooser gave no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChooseError {
    /// None of the known chooser programs is installed.
    NoChooser,
    /// A chooser started but failed.
    Failed,
}

/// The file chooser programs that are known, and how each is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChooserKind {
    Zenity,
    Kdialog,
}

/// A chooser program: the name or path to run, and the way to talk to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chooser {
    pub program: String,
    pub kind: ChooserKind,
}

/// The choosers to try, in order. `zenity` (GTK, also on other desktops) and `kdialog` (KDE) cover
/// the Linux desktops; there is none for other systems.
pub fn default_choosers() -> Vec<Chooser> {
    if cfg!(target_os = "linux") {
        vec![
            Chooser {
                program: "zenity".to_string(),
                kind: ChooserKind::Zenity,
            },
            Chooser {
                program: "kdialog".to_string(),
                kind: ChooserKind::Kdialog,
            },
        ]
    } else {
        Vec::new()
    }
}

/// The most paths taken from one answer, and the most bytes read of it.
const MAX_CHOSEN: usize = 50;
const MAX_CHOOSER_OUTPUT: u64 = 256 * 1024;
/// Separates the paths of zenity's answer: a character no path of a person holds.
const ZENITY_SEPARATOR: char = '\u{1f}';

/// Show the system's file chooser, opened on `dir`, and return the paths picked (none when it was
/// cancelled). The first chooser that is installed is used. No shell, the standard input and
/// error detached. Blocking until the person is done: call it off the async threads. The paths
/// are only the person's pick: each still goes through `resolve_path`.
pub fn choose(choosers: &[Chooser], dir: &Path) -> Result<Vec<PathBuf>, ChooseError> {
    use std::os::unix::ffi::OsStringExt;
    use std::process::{Command, Stdio};
    for chooser in choosers {
        let mut command = Command::new(&chooser.program);
        match chooser.kind {
            ChooserKind::Zenity => {
                let mut start = dir.as_os_str().to_owned();
                start.push("/");
                let mut filename = OsString::from("--filename=");
                filename.push(start);
                command
                    .arg("--file-selection")
                    .arg("--multiple")
                    .arg("--title=Attach files")
                    .arg(format!("--separator={ZENITY_SEPARATOR}"))
                    .arg(filename);
            }
            ChooserKind::Kdialog => {
                command
                    .args(["--title", "Attach files", "--multiple", "--separate-output"])
                    .arg("--getopenfilename")
                    .arg(dir);
            }
        }
        let spawned = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err(ChooseError::Failed),
        };
        let mut out = Vec::new();
        if let Some(stdout) = child.stdout.take() {
            let _ = stdout.take(MAX_CHOOSER_OUTPUT).read_to_end(&mut out);
        }
        let status = child.wait().map_err(|_| ChooseError::Failed)?;
        // Cancelling the dialog is exit code 1 with nothing said.
        if !status.success() {
            return if status.code() == Some(1) && out.iter().all(u8::is_ascii_whitespace) {
                Ok(Vec::new())
            } else {
                Err(ChooseError::Failed)
            };
        }
        let paths = out
            .split(|b| *b == b'\n' || *b == ZENITY_SEPARATOR as u8)
            .filter(|part| !part.is_empty())
            .map(|part| PathBuf::from(OsString::from_vec(part.to_vec())))
            .filter(|p| p.is_absolute())
            .take(MAX_CHOSEN)
            .collect();
        return Ok(paths);
    }
    Err(ChooseError::NoChooser)
}

/// One row of a directory listing.
#[derive(Clone, PartialEq, Eq)]
pub struct Entry {
    /// The name as the filesystem has it (lossy). Sanitize before drawing.
    pub name: String,
    pub is_dir: bool,
    /// The size of a file; 0 for a directory.
    pub size: u64,
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Entry {{ name_len: {}, is_dir: {}, size: {} }}",
            self.name.len(),
            self.is_dir,
            self.size
        )
    }
}

/// What a directory held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    /// Directories first, then files, each by name ignoring case.
    pub entries: Vec<Entry>,
    /// More entries than `MAX_LIST_ENTRIES`: the rest are left out.
    pub truncated: bool,
    /// The directory could not be read.
    pub unreadable: bool,
}

/// List `dir`. A symlink counts as what it points to; one that points nowhere is a file of size
/// 0. Hidden entries (a leading dot) are left out unless `show_hidden`.
pub fn list_dir(dir: &Path, show_hidden: bool) -> Listing {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Listing {
            entries: Vec::new(),
            truncated: false,
            unreadable: true,
        };
    };
    let mut entries = Vec::new();
    let mut truncated = false;
    for item in read.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        if entries.len() >= MAX_LIST_ENTRIES {
            truncated = true;
            break;
        }
        let meta = std::fs::metadata(item.path()).ok();
        let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
        let size = match &meta {
            Some(m) if m.is_file() => m.len(),
            _ => 0,
        };
        entries.push(Entry { name, is_dir, size });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
    Listing {
        entries,
        truncated,
        unreadable: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rockettui-test-attach-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, bytes).expect("write");
        path
    }

    fn resolve_path(path: &Path) -> Result<FileRef, AttachRefused> {
        resolve(path.to_str().unwrap(), None)
    }

    #[test]
    fn a_regular_file_is_taken_with_its_name_size_and_type() {
        let dir = temp_dir("ok");
        let path = write(&dir, "report.pdf", b"%PDF-1.4 hello");
        let file = resolve_path(&path).expect("taken");
        assert_eq!(file.name(), "report.pdf");
        assert_eq!(file.size(), 14);
        assert_eq!(file.mime(), "application/pdf");
        assert_eq!(read_checked(&file).unwrap(), b"%PDF-1.4 hello");
    }

    #[test]
    fn a_tilde_stands_for_the_home_directory() {
        let dir = temp_dir("tilde");
        write(&dir, "a b.txt", b"x");
        let file = resolve("~/a b.txt", Some(&dir)).expect("taken");
        assert_eq!(file.name(), "a b.txt");
        assert_eq!(resolve("~/a b.txt", None), Err(AttachRefused::NotAFile));
        assert_eq!(expand_home("~", Some(&dir)), dir);
        assert_eq!(
            expand_home("~other/x", Some(&dir)),
            PathBuf::from("~other/x")
        );
    }

    #[test]
    fn a_missing_path_and_an_empty_one_are_not_files() {
        let dir = temp_dir("missing");
        assert_eq!(
            resolve_path(&dir.join("nope")),
            Err(AttachRefused::NotAFile)
        );
        assert_eq!(resolve("", None), Err(AttachRefused::NotAFile));
        assert_eq!(resolve("   ", None), Err(AttachRefused::NotAFile));
    }

    #[test]
    fn a_directory_is_refused() {
        let dir = temp_dir("dir");
        assert_eq!(resolve_path(&dir), Err(AttachRefused::NotAFile));
    }

    #[test]
    fn a_fifo_is_refused_without_blocking() {
        let dir = temp_dir("fifo");
        let path = dir.join("pipe");
        let c = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        assert_eq!(resolve_path(&path), Err(AttachRefused::NotAFile));
    }

    #[test]
    fn a_symlink_is_followed_and_keeps_the_name_it_was_typed_with() {
        let dir = temp_dir("link");
        let target = write(&dir, "blob-123", b"data");
        let link = dir.join("report.pdf");
        symlink(&target, &link).unwrap();
        let file = resolve_path(&link).expect("taken");
        assert_eq!(file.name(), "report.pdf");
        assert_eq!(file.path(), std::fs::canonicalize(&target).unwrap());
        let to_dir = dir.join("dirlink");
        symlink(&dir, &to_dir).unwrap();
        assert_eq!(resolve_path(&to_dir), Err(AttachRefused::NotAFile));
    }

    #[test]
    fn an_empty_file_is_refused() {
        let dir = temp_dir("empty");
        let path = write(&dir, "e.txt", b"");
        assert_eq!(resolve_path(&path), Err(AttachRefused::Empty));
    }

    #[test]
    fn an_unreadable_file_is_refused() {
        let dir = temp_dir("unreadable");
        let path = write(&dir, "secret.txt", b"x");
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o000))
            .unwrap();
        // Root reads anything, so the check only holds for an ordinary user.
        if unsafe { libc::geteuid() } != 0 {
            assert_eq!(resolve_path(&path), Err(AttachRefused::Unreadable));
        }
    }

    #[test]
    fn a_file_over_the_cap_is_refused_and_one_at_the_cap_is_not() {
        let dir = temp_dir("big");
        let path = dir.join("big.bin");
        let f = File::create(&path).unwrap();
        f.set_len(MAX_FILE_BYTES + 1).unwrap();
        assert_eq!(resolve_path(&path), Err(AttachRefused::TooLarge));
        f.set_len(MAX_FILE_BYTES).unwrap();
        assert!(resolve_path(&path).is_ok());
    }

    #[test]
    fn the_read_judges_the_file_by_what_it_is_now() {
        let dir = temp_dir("changed");
        let path = write(&dir, "a.txt", b"one");
        let file = resolve_path(&path).unwrap();
        std::fs::write(&path, b"two!").unwrap();
        assert_eq!(read_checked(&file).unwrap(), b"two!");
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(MAX_FILE_BYTES + 1)
            .unwrap();
        assert_eq!(read_checked(&file), Err(AttachRefused::TooLarge));
        std::fs::write(&path, b"").unwrap();
        assert_eq!(read_checked(&file), Err(AttachRefused::Empty));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(read_checked(&file), Err(AttachRefused::NotAFile));
        std::fs::create_dir(&path).unwrap();
        assert_eq!(read_checked(&file), Err(AttachRefused::NotAFile));
    }

    #[test]
    fn a_name_loses_control_characters_and_separators() {
        let dir = temp_dir("names");
        let path = write(&dir, "a\u{1b}[2Jb\u{7}.txt", b"x");
        let file = resolve_path(&path).expect("taken");
        assert_eq!(file.name(), "a[2Jb.txt");
        assert!(!file.name().chars().any(|c| c.is_control()));
        let os = |s: &str| Some(std::ffi::OsStr::new(s).to_owned());
        assert_eq!(file_name(os("a\\b/c").as_deref()), "abc");
        assert_eq!(file_name(os("\u{1b}\u{7}").as_deref()), "file");
        assert_eq!(file_name(os("..").as_deref()), "file");
        assert_eq!(file_name(None), "file");
        assert_eq!(
            file_name(os(&"x".repeat(500)).as_deref()).len(),
            MAX_NAME_CHARS
        );
    }

    #[test]
    fn the_type_follows_the_extension() {
        assert_eq!(mime_for("a.PDF"), "application/pdf");
        assert_eq!(mime_for("a.tar.gz"), "application/gzip");
        assert_eq!(mime_for("noext"), "application/octet-stream");
        assert_eq!(mime_for(".bashrc"), "application/octet-stream");
        assert_eq!(mime_for("a.weird"), "application/octet-stream");
    }

    #[test]
    fn sizes_are_short() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(812), "812 B");
        assert_eq!(format_size(2150), "2.1 KiB");
        assert_eq!(format_size(14 * 1024 * 1024), "14.0 MiB");
    }

    #[test]
    fn a_listing_has_directories_first_then_names_ignoring_case() {
        let dir = temp_dir("list");
        write(&dir, "b.txt", b"12345");
        write(&dir, "A.txt", b"1");
        write(&dir, ".hidden", b"1");
        std::fs::create_dir(dir.join("zdir")).unwrap();
        std::fs::create_dir(dir.join(".hdir")).unwrap();
        let names = |l: &Listing| l.entries.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
        let shown = list_dir(&dir, false);
        assert_eq!(names(&shown), ["zdir", "A.txt", "b.txt"]);
        assert!(shown.entries[0].is_dir && shown.entries[0].size == 0);
        assert_eq!(shown.entries[2].size, 5);
        assert!(!shown.truncated && !shown.unreadable);
        let all = list_dir(&dir, true);
        assert_eq!(names(&all), [".hdir", "zdir", ".hidden", "A.txt", "b.txt"]);
    }

    #[test]
    fn a_listing_follows_symlinks_and_tolerates_broken_ones() {
        let dir = temp_dir("list-links");
        let sub = dir.join("sub");
        std::fs::create_dir(&sub).unwrap();
        symlink(&sub, dir.join("to-sub")).unwrap();
        symlink(dir.join("gone"), dir.join("broken")).unwrap();
        let listing = list_dir(&dir, false);
        let by = |n: &str| {
            listing
                .entries
                .iter()
                .find(|e| e.name == n)
                .unwrap()
                .clone()
        };
        assert!(by("to-sub").is_dir);
        assert!(!by("broken").is_dir && by("broken").size == 0);
    }

    #[test]
    fn a_big_directory_is_cut_and_says_so() {
        let dir = temp_dir("list-big");
        for i in 0..MAX_LIST_ENTRIES + 3 {
            std::fs::File::create(dir.join(format!("f{i}"))).unwrap();
        }
        let listing = list_dir(&dir, false);
        assert_eq!(listing.entries.len(), MAX_LIST_ENTRIES);
        assert!(listing.truncated);
    }

    #[test]
    fn an_unreadable_directory_is_an_empty_listing_with_the_flag() {
        let dir = temp_dir("list-missing");
        let listing = list_dir(&dir.join("nope"), false);
        assert!(listing.entries.is_empty() && listing.unreadable);
    }

    #[test]
    fn debug_prints_lengths_only() {
        let dir = temp_dir("debug-SECRETDIR");
        let path = write(&dir, "SECRETNAME.txt", b"x");
        let file = resolve_path(&path).unwrap();
        let shown = format!("{file:?}");
        assert!(
            !shown.contains("SECRET") && !shown.contains("rockettui"),
            "{shown}"
        );
        assert!(shown.contains("name_len: 14"), "{shown}");
        let entry = Entry {
            name: "SECRETNAME".to_string(),
            is_dir: false,
            size: 1,
        };
        assert!(!format!("{entry:?}").contains("SECRET"));
        for refused in [
            AttachRefused::NotAFile,
            AttachRefused::Unreadable,
            AttachRefused::TooLarge,
            AttachRefused::Empty,
        ] {
            assert!(!refused.message().contains('/'), "{refused:?}");
        }
    }

    // ---- the system's file chooser ----

    fn fake(dir: &Path, name: &str, body: &str, kind: ChooserKind) -> Chooser {
        Chooser {
            program: crate::video::fake::script(dir, name, body),
            kind,
        }
    }

    #[test]
    fn the_chooser_is_run_on_the_folder_and_its_picks_come_back_in_order() {
        let dir = temp_dir("choose-zenity");
        let log = dir.join("args.log");
        let zenity = fake(
            &dir,
            "zenity",
            &format!(
                "printf '%s\\n' \"$@\" > '{}'\nprintf '/a/one.txt\\037/b/two words.txt\\n'",
                log.display()
            ),
            ChooserKind::Zenity,
        );
        let picks = choose(&[zenity], &dir).expect("an answer");
        assert_eq!(
            picks,
            [
                PathBuf::from("/a/one.txt"),
                PathBuf::from("/b/two words.txt")
            ]
        );
        let args = std::fs::read_to_string(&log).unwrap();
        assert!(
            args.contains("--file-selection") && args.contains("--multiple"),
            "{args}"
        );
        assert!(
            args.contains(&format!("--filename={}/", dir.display())),
            "{args}"
        );
    }

    #[test]
    fn kdialog_answers_one_path_a_line_and_relative_paths_are_dropped() {
        let dir = temp_dir("choose-kdialog");
        let kdialog = fake(
            &dir,
            "kdialog",
            "printf '/a/x.txt\\nrelative.txt\\n\\n/b/y.txt\\n'",
            ChooserKind::Kdialog,
        );
        assert_eq!(
            choose(&[kdialog], &dir).unwrap(),
            [PathBuf::from("/a/x.txt"), PathBuf::from("/b/y.txt")]
        );
    }

    #[test]
    fn cancelling_is_an_empty_answer_and_a_crash_is_a_failure() {
        let dir = temp_dir("choose-cancel");
        let cancelled = fake(&dir, "cancel", "exit 1", ChooserKind::Zenity);
        assert_eq!(choose(&[cancelled], &dir), Ok(Vec::new()));
        let crashed = fake(&dir, "crash", "echo oops >&2; exit 2", ChooserKind::Zenity);
        assert_eq!(choose(&[crashed], &dir), Err(ChooseError::Failed));
        let said_something = fake(&dir, "odd", "echo /x; exit 1", ChooserKind::Zenity);
        assert_eq!(choose(&[said_something], &dir), Err(ChooseError::Failed));
    }

    #[test]
    fn the_first_chooser_that_is_installed_is_used() {
        let dir = temp_dir("choose-order");
        let missing = Chooser {
            program: dir.join("not-installed").display().to_string(),
            kind: ChooserKind::Zenity,
        };
        let second = fake(&dir, "second", "echo /from/second", ChooserKind::Kdialog);
        assert_eq!(
            choose(&[missing.clone(), second], &dir).unwrap(),
            [PathBuf::from("/from/second")]
        );
        assert_eq!(choose(&[missing], &dir), Err(ChooseError::NoChooser));
        assert_eq!(choose(&[], &dir), Err(ChooseError::NoChooser));
    }

    #[test]
    fn at_most_fifty_picks_are_taken() {
        let dir = temp_dir("choose-many");
        let many = fake(
            &dir,
            "many",
            "i=0; while [ $i -lt 80 ]; do echo /f/$i; i=$((i+1)); done",
            ChooserKind::Kdialog,
        );
        assert_eq!(choose(&[many], &dir).unwrap().len(), MAX_CHOSEN);
    }
}
