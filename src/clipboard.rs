//! Reading the system clipboard through the user's own tool: `wl-paste` under Wayland, `xclip`
//! under X11 (`clipboard-image-paste`). A terminal never delivers image bytes through a paste, so
//! the app asks the clipboard itself, and only when the user presses the paste key.
//!
//! Blocking: call it off the async threads. Nothing here logs or prints what was read, and the
//! types that hold it print lengths only.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

/// The largest image taken from the clipboard, in bytes. Below the usual upload limit of a
/// Rocket.Chat server (20 MiB), and enforced while reading so a huge clipboard never fills memory.
pub const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
/// The most clipboard text read when there is no image.
const MAX_TEXT_BYTES: usize = 1024 * 1024;
/// How long a clipboard tool may take before it is killed.
const TOOL_TIMEOUT: Duration = Duration::from_secs(5);

/// The image formats taken from the clipboard, in order of preference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Jpeg,
}

impl ImageKind {
    pub fn mime(self) -> &'static str {
        match self {
            ImageKind::Png => "image/png",
            ImageKind::Jpeg => "image/jpeg",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ImageKind::Png => "png",
            ImageKind::Jpeg => "jpg",
        }
    }
}

/// An image read from the clipboard. Shared, not copied, when it moves between the draft, the
/// pending row and the request. `Debug` prints the size only.
#[derive(Clone, PartialEq, Eq)]
pub struct ClipboardImage {
    pub kind: ImageKind,
    pub bytes: Arc<[u8]>,
}

impl std::fmt::Debug for ClipboardImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ClipboardImage {{ {:?}, <{}> bytes }}",
            self.kind,
            self.bytes.len()
        )
    }
}

/// What the clipboard held.
#[derive(Clone, PartialEq, Eq)]
pub enum Clip {
    Image(ClipboardImage),
    /// No image, but text.
    Text(String),
    /// Empty, or only formats that are of no use here.
    Nothing,
}

impl std::fmt::Debug for Clip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Clip::Image(image) => write!(f, "Clip::Image({image:?})"),
            Clip::Text(text) => write!(f, "Clip::Text(<{}> bytes)", text.len()),
            Clip::Nothing => write!(f, "Clip::Nothing"),
        }
    }
}

/// Why the clipboard could not be read. No payload: nothing that was read ends up in an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardError {
    /// The tool for this session is not installed.
    ToolMissing(Tool),
    /// Neither `WAYLAND_DISPLAY` nor `DISPLAY` is set, so there is no clipboard to ask.
    NoSession,
    /// The image is over `MAX_IMAGE_BYTES`.
    TooLarge,
    /// The tool failed or took too long.
    Failed,
}

/// The clipboard tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    WlPaste,
    Xclip,
}

impl Tool {
    pub fn program(self) -> &'static str {
        match self {
            Tool::WlPaste => "wl-paste",
            Tool::Xclip => "xclip",
        }
    }

    /// The package to install, for the status message.
    pub fn package(self) -> &'static str {
        match self {
            Tool::WlPaste => "wl-clipboard",
            Tool::Xclip => "xclip",
        }
    }
}

/// How one run of a tool ended, when it did not give its output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunError {
    /// The program is not installed.
    Missing,
    /// It exited with a failure, or took too long.
    Failed,
    /// It wrote more than the limit.
    TooLarge,
}

/// Runs a program and returns what it wrote, at most `limit` bytes. Blocking.
pub trait Runner {
    fn run(&self, program: &str, args: &[&str], limit: usize) -> Result<Vec<u8>, RunError>;
}

/// The real thing: a child process, with its output read on another thread so the limit and the
/// timeout both hold.
pub struct Process {
    timeout: Duration,
}

impl Process {
    pub fn new() -> Self {
        Process {
            timeout: TOOL_TIMEOUT,
        }
    }
}

impl Default for Process {
    fn default() -> Self {
        Self::new()
    }
}

impl Runner for Process {
    fn run(&self, program: &str, args: &[&str], limit: usize) -> Result<Vec<u8>, RunError> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    RunError::Missing
                } else {
                    RunError::Failed
                }
            })?;
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(RunError::Failed);
        };
        let (tx, rx) = mpsc::channel();
        // One byte past the limit tells "exactly the limit" from "more than it".
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let read = stdout.take(limit as u64 + 1).read_to_end(&mut bytes);
            let _ = tx.send(read.map(|_| bytes));
        });
        let outcome = match rx.recv_timeout(self.timeout) {
            Ok(Ok(bytes)) if bytes.len() > limit => Err(RunError::TooLarge),
            Ok(Ok(bytes)) => Ok(bytes),
            Ok(Err(_)) | Err(_) => Err(RunError::Failed),
        };
        // An answer within the limit means the tool has finished or is about to; anything else
        // ends it now.
        if outcome.is_err() {
            let _ = child.kill();
        }
        let status = child.wait();
        match outcome {
            Ok(bytes) if status.is_ok_and(|s| s.success()) => Ok(bytes),
            Ok(_) => Err(RunError::Failed),
            Err(error) => Err(error),
        }
    }
}

/// Which session the clipboard belongs to, from the two display variables (empty counts as unset).
/// Wayland wins when both are set, as a Wayland session with XWayland sets both.
pub fn session_tool(wayland_display: Option<&str>, display: Option<&str>) -> Option<Tool> {
    let set = |v: Option<&str>| v.is_some_and(|v| !v.is_empty());
    if set(wayland_display) {
        Some(Tool::WlPaste)
    } else if set(display) {
        Some(Tool::Xclip)
    } else {
        None
    }
}

/// The tool for the running session.
pub fn session_tool_from_env() -> Option<Tool> {
    session_tool(
        std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
        std::env::var("DISPLAY").ok().as_deref(),
    )
}

/// The command line that lists the formats on the clipboard.
fn list_args(tool: Tool) -> Vec<&'static str> {
    match tool {
        Tool::WlPaste => vec!["--list-types"],
        Tool::Xclip => vec!["-selection", "clipboard", "-t", "TARGETS", "-o"],
    }
}

/// The command line that writes the clipboard in `mime`.
fn read_args(tool: Tool, mime: &'static str) -> Vec<&'static str> {
    match tool {
        Tool::WlPaste => vec!["--no-newline", "--type", mime],
        Tool::Xclip => vec!["-selection", "clipboard", "-t", mime, "-o"],
    }
}

fn is_text_type(target: &str) -> bool {
    matches!(target, "UTF8_STRING" | "STRING" | "TEXT") || target.starts_with("text/plain")
}

/// The text target to ask for: the UTF-8 forms first.
fn text_target(targets: &[&str]) -> Option<&'static str> {
    if targets.contains(&"text/plain;charset=utf-8") {
        Some("text/plain;charset=utf-8")
    } else if targets.contains(&"UTF8_STRING") {
        Some("UTF8_STRING")
    } else if targets.iter().any(|t| is_text_type(t)) {
        Some("text/plain")
    } else {
        None
    }
}

/// Read the clipboard of the session: an image when it holds one (PNG before JPEG), else its text.
pub fn read(runner: &dyn Runner, tool: Tool) -> Result<Clip, ClipboardError> {
    let list = match runner.run(tool.program(), &list_args(tool), 64 * 1024) {
        Ok(bytes) => bytes,
        Err(RunError::Missing) => return Err(ClipboardError::ToolMissing(tool)),
        // `wl-paste` and `xclip` both exit with a failure when nothing was ever copied.
        Err(RunError::Failed) => return Ok(Clip::Nothing),
        Err(RunError::TooLarge) => return Err(ClipboardError::Failed),
    };
    let listing = String::from_utf8_lossy(&list);
    let targets: Vec<&str> = listing.lines().map(str::trim).collect();
    let kind = [ImageKind::Png, ImageKind::Jpeg]
        .into_iter()
        .find(|k| targets.contains(&k.mime()));
    if let Some(kind) = kind {
        return match runner.run(
            tool.program(),
            &read_args(tool, kind.mime()),
            MAX_IMAGE_BYTES,
        ) {
            Ok(bytes) if bytes.is_empty() => Ok(Clip::Nothing),
            Ok(bytes) => Ok(Clip::Image(ClipboardImage {
                kind,
                bytes: bytes.into(),
            })),
            Err(RunError::TooLarge) => Err(ClipboardError::TooLarge),
            Err(RunError::Missing) => Err(ClipboardError::ToolMissing(tool)),
            Err(RunError::Failed) => Err(ClipboardError::Failed),
        };
    }
    let Some(target) = text_target(&targets) else {
        return Ok(Clip::Nothing);
    };
    match runner.run(tool.program(), &read_args(tool, target), MAX_TEXT_BYTES) {
        Ok(bytes) if bytes.is_empty() => Ok(Clip::Nothing),
        Ok(bytes) => Ok(Clip::Text(String::from_utf8_lossy(&bytes).into_owned())),
        // Text is a convenience: too much of it is the same as none.
        Err(RunError::TooLarge) => Ok(Clip::Nothing),
        Err(RunError::Missing) => Err(ClipboardError::ToolMissing(tool)),
        Err(RunError::Failed) => Err(ClipboardError::Failed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Answers by the first argument that tells the calls apart: the listing or the type asked for.
    struct Fake {
        list: Result<Vec<u8>, RunError>,
        data: Result<Vec<u8>, RunError>,
        calls: RefCell<Vec<(String, Vec<String>, usize)>>,
    }

    impl Fake {
        fn new(list: Result<&str, RunError>, data: Result<&[u8], RunError>) -> Self {
            Fake {
                list: list.map(|l| l.as_bytes().to_vec()),
                data: data.map(<[u8]>::to_vec),
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl Runner for Fake {
        fn run(&self, program: &str, args: &[&str], limit: usize) -> Result<Vec<u8>, RunError> {
            self.calls.borrow_mut().push((
                program.to_string(),
                args.iter().map(|a| a.to_string()).collect(),
                limit,
            ));
            if args.contains(&"--list-types") || args.contains(&"TARGETS") {
                self.list.clone()
            } else {
                self.data.clone()
            }
        }
    }

    #[test]
    fn an_image_is_read_as_png_first() {
        let fake = Fake::new(
            Ok("text/plain\nimage/jpeg\nimage/png\n"),
            Ok(b"\x89PNGdata"),
        );
        let clip = read(&fake, Tool::WlPaste).unwrap();
        let Clip::Image(image) = clip else {
            panic!("expected an image");
        };
        assert_eq!(image.kind, ImageKind::Png);
        assert_eq!(&*image.bytes, b"\x89PNGdata");
        let calls = fake.calls.borrow();
        assert_eq!(calls[1].1, ["--no-newline", "--type", "image/png"]);
        assert_eq!(calls[1].2, MAX_IMAGE_BYTES);
    }

    #[test]
    fn jpeg_is_taken_when_there_is_no_png() {
        let fake = Fake::new(Ok("image/jpeg\n"), Ok(b"jpegdata"));
        let Clip::Image(image) = read(&fake, Tool::WlPaste).unwrap() else {
            panic!("expected an image");
        };
        assert_eq!(image.kind, ImageKind::Jpeg);
    }

    #[test]
    fn text_only_gives_the_text() {
        let fake = Fake::new(
            Ok("text/plain;charset=utf-8\ntext/plain\n"),
            Ok("héllo".as_bytes()),
        );
        assert_eq!(
            read(&fake, Tool::WlPaste).unwrap(),
            Clip::Text("héllo".to_string())
        );
        let calls = fake.calls.borrow();
        assert_eq!(
            calls[1].1,
            ["--no-newline", "--type", "text/plain;charset=utf-8"]
        );
    }

    #[test]
    fn an_empty_clipboard_or_an_unusable_format_is_nothing() {
        let failed = Fake::new(Err(RunError::Failed), Ok(b""));
        assert_eq!(read(&failed, Tool::WlPaste).unwrap(), Clip::Nothing);
        let other = Fake::new(Ok("application/x-thing\n"), Ok(b"x"));
        assert_eq!(read(&other, Tool::WlPaste).unwrap(), Clip::Nothing);
        let empty = Fake::new(Ok("image/png\n"), Ok(b""));
        assert_eq!(read(&empty, Tool::WlPaste).unwrap(), Clip::Nothing);
    }

    #[test]
    fn a_missing_tool_names_the_tool() {
        let fake = Fake::new(Err(RunError::Missing), Ok(b""));
        assert_eq!(
            read(&fake, Tool::Xclip),
            Err(ClipboardError::ToolMissing(Tool::Xclip))
        );
        assert_eq!(Tool::WlPaste.package(), "wl-clipboard");
    }

    #[test]
    fn an_image_over_the_limit_is_refused() {
        let fake = Fake::new(Ok("image/png\n"), Err(RunError::TooLarge));
        assert_eq!(read(&fake, Tool::WlPaste), Err(ClipboardError::TooLarge));
    }

    #[test]
    fn a_failed_image_read_is_a_failure() {
        let fake = Fake::new(Ok("image/png\n"), Err(RunError::Failed));
        assert_eq!(read(&fake, Tool::WlPaste), Err(ClipboardError::Failed));
    }

    #[test]
    fn the_x11_command_lines() {
        let fake = Fake::new(Ok("image/png\n"), Ok(b"png"));
        read(&fake, Tool::Xclip).unwrap();
        let calls = fake.calls.borrow();
        assert_eq!(calls[0].0, "xclip");
        assert_eq!(
            calls[0].1,
            ["-selection", "clipboard", "-t", "TARGETS", "-o"]
        );
        assert_eq!(
            calls[1].1,
            ["-selection", "clipboard", "-t", "image/png", "-o"]
        );
    }

    #[test]
    fn the_session_picks_the_tool() {
        assert_eq!(
            session_tool(Some("wayland-0"), Some(":0")),
            Some(Tool::WlPaste)
        );
        assert_eq!(session_tool(Some(""), Some(":0")), Some(Tool::Xclip));
        assert_eq!(session_tool(None, None), None);
    }

    #[test]
    fn debug_prints_sizes_only() {
        let image = ClipboardImage {
            kind: ImageKind::Png,
            bytes: Arc::from(&b"SENTINEL-IMAGE"[..]),
        };
        let shown = format!(
            "{:?} {:?}",
            Clip::Image(image),
            Clip::Text("SENTINEL-TEXT".into())
        );
        assert!(!shown.contains("SENTINEL"));
        assert!(shown.contains("14"));
    }

    #[test]
    fn the_process_runner_reports_a_missing_program_and_the_limit() {
        let missing = Process::new().run("rockettui-no-such-program", &[], 10);
        assert_eq!(missing, Err(RunError::Missing));
        let big = Process::new().run("head", &["-c", "100", "/dev/zero"], 10);
        assert_eq!(big, Err(RunError::TooLarge));
        let ok = Process::new().run("echo", &["hi"], 10);
        assert_eq!(ok, Ok(b"hi\n".to_vec()));
        let failed = Process::new().run("false", &[], 10);
        assert_eq!(failed, Err(RunError::Failed));
        let slow = Process {
            timeout: Duration::from_millis(100),
        };
        assert_eq!(slow.run("sleep", &["10"], 10), Err(RunError::Failed));
    }
}
