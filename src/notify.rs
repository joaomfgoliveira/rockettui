//! Showing a desktop notification: a small trait and the `notify-send` backend. The text is only
//! passed to the program as arguments, never through a shell, and no error carries it.

/// Why a notification could not be shown. No payload: nothing of the text can end up in an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotifyError {
    /// The program is not installed or could not be started.
    Missing,
    /// The program ran and failed.
    Failed,
}

/// Something that can show one notification. Blocking: call it off the async threads.
pub trait Notifier {
    fn show(&self, title: &str, body: &str) -> Result<(), NotifyError>;
}

/// The program `notify-send` (libnotify).
pub struct NotifySend;

impl Notifier for NotifySend {
    fn show(&self, title: &str, body: &str) -> Result<(), NotifyError> {
        use std::process::{Command, Stdio};
        // `--` ends the options, so a text that starts with `-` is data, not a flag.
        let status = Command::new("notify-send")
            .args(["--app-name=rockettui", "--"])
            .arg(title)
            .arg(body)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| NotifyError::Missing)?;
        if status.success() {
            Ok(())
        } else {
            Err(NotifyError::Failed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Fake {
        shown: RefCell<Vec<(String, String)>>,
        result: Result<(), NotifyError>,
    }

    impl Notifier for Fake {
        fn show(&self, title: &str, body: &str) -> Result<(), NotifyError> {
            self.shown
                .borrow_mut()
                .push((title.to_string(), body.to_string()));
            self.result
        }
    }

    #[test]
    fn a_notifier_receives_the_title_and_body_as_data() {
        let fake = Fake {
            shown: RefCell::new(Vec::new()),
            result: Err(NotifyError::Missing),
        };
        let out = super::super::effect::show_with(&fake, "-t", "--urgency=critical");
        assert_eq!(out, Err(NotifyError::Missing));
        assert_eq!(
            fake.shown.borrow().as_slice(),
            [("-t".to_string(), "--urgency=critical".to_string())]
        );
    }

    #[test]
    fn the_error_has_no_text_to_leak() {
        assert_eq!(format!("{:?}", NotifyError::Failed), "Failed");
    }
}
