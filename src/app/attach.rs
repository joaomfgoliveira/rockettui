//! Attaching files from disk to the draft (`file-attach`): the state the picker keeps and the one
//! way a checked file becomes a chip.
//!
//! This reads the filesystem (a stat, a directory listing) on the reducer thread: it is local and
//! small. It never reads the environment (`home` and the start directory are set once at startup)
//! and never logs or prints a path or a file's contents.

use crate::app::input_buf::ChipRefused;
use crate::app::{App, StatusMsg};
use crate::attach::FileRef;
use std::path::PathBuf;

/// What the app keeps for attaching files. In memory only.
#[derive(Debug, Default)]
pub struct AttachState {
    /// The home directory `~` stands for.
    pub home: Option<PathBuf>,
    /// The directory the app was started in, where the picker first opens.
    pub start_dir: Option<PathBuf>,
    /// The directory the picker was last closed in, in this session.
    pub last_dir: Option<PathBuf>,
    /// The system's file chooser is on screen, so a second one is not started.
    pub chooser_open: bool,
    /// The open file picker (`app::file_picker`).
    pub picker: Option<crate::app::file_picker::Picker>,
}

/// Put a checked file in the draft as a chip at the cursor.
pub fn add_file(app: &mut App, file: FileRef) -> Result<(), String> {
    // An edit saves text over a message, which cannot take a file.
    if app.editing.is_some() {
        return Err("An edited message cannot hold a file".to_string());
    }
    let name = file.name().to_string();
    match app.input.insert_file(file) {
        Ok(_) => {
            app.settle_input();
            app.status_msg = Some(StatusMsg::Info(format!("Attached {name}")));
            Ok(())
        }
        Err(ChipRefused::TooMany) => Err(format!(
            "At most {} attachments in a message",
            crate::app::input_buf::MAX_CHIPS
        )),
        Err(ChipRefused::Full) => Err("The draft is full".to_string()),
    }
}
