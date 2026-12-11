//! Pasting from the system clipboard (`paste_clipboard`, `<C-v>` in Insert mode and `p` in Normal
//! mode on the input bar): an image becomes a chip in the draft, text is pasted as any paste.
//!
//! The reducer only asks (`Effect::ReadClipboard`) and puts the answer (`Action::ClipboardRead`) in
//! the draft. Every status line is one fixed string; nothing that was on the clipboard is in one.

use crate::action::Action;
use crate::app::input_buf::ChipRefused;
use crate::app::{App, Focus, Mode, StatusMsg};
use crate::clipboard::{Clip, ClipboardError, ClipboardImage, MAX_IMAGE_BYTES};
use crate::effect::Effect;

/// Where a paste can land: the draft being typed, or the draft of the focused input bar in Normal
/// mode.
fn can_paste(app: &App) -> bool {
    match app.mode {
        Mode::Insert => true,
        Mode::Normal => app.focus == Focus::Input,
        Mode::Command => false,
    }
}

/// `paste_clipboard`: ask for the clipboard.
pub fn request(app: &mut App) {
    if can_paste(app) {
        app.effects.push(Effect::ReadClipboard);
    }
}

/// The clipboard was read.
pub fn on_read(app: &mut App, read: Result<Clip, ClipboardError>) {
    // The mode may have changed while the tool ran: the answer then has nowhere to go.
    if !can_paste(app) {
        return;
    }
    let insert = app.mode == Mode::Insert;
    match read {
        Ok(Clip::Image(image)) => add_image(app, image),
        // In Insert mode the fallback is an ordinary paste, so every box that takes a paste does.
        Ok(Clip::Text(text)) if insert => crate::app::update::update(app, Action::Paste(text)),
        Ok(Clip::Text(_) | Clip::Nothing) if !insert => info(app, "No image on the clipboard"),
        Ok(Clip::Text(_) | Clip::Nothing) => {}
        Err(error) => app.status_msg = Some(StatusMsg::Error(error_text(error))),
    }
}

fn add_image(app: &mut App, image: ClipboardImage) {
    if image.bytes.len() > MAX_IMAGE_BYTES {
        app.status_msg = Some(StatusMsg::Error(error_text(ClipboardError::TooLarge)));
        return;
    }
    // An edit saves text over a message, which cannot take a file.
    if app.editing.is_some() {
        app.status_msg = Some(StatusMsg::Error(
            "An edited message cannot hold an image".to_string(),
        ));
        return;
    }
    match app.input.insert_image(image) {
        Ok(n) => {
            app.settle_input();
            info(app, &format!("Added [Image #{n}]"));
        }
        Err(ChipRefused::TooMany) => {
            app.status_msg = Some(StatusMsg::Error(format!(
                "At most {} images in a message",
                crate::app::input_buf::MAX_CHIPS
            )));
        }
        Err(ChipRefused::Full) => {
            app.status_msg = Some(StatusMsg::Error("The draft is full".to_string()));
        }
    }
}

fn info(app: &mut App, text: &str) {
    app.status_msg = Some(StatusMsg::Info(text.to_string()));
}

fn error_text(error: ClipboardError) -> String {
    match error {
        ClipboardError::ToolMissing(tool) => format!(
            "Cannot read the clipboard: install {} ({})",
            tool.package(),
            tool.program()
        ),
        ClipboardError::NoSession => {
            "Cannot read the clipboard: no display session found".to_string()
        }
        ClipboardError::TooLarge => format!(
            "Image is too large (over {} MiB)",
            MAX_IMAGE_BYTES / (1024 * 1024)
        ),
        ClipboardError::Failed => "Could not read the clipboard".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::update::update;
    use crate::app::{DraftKey, StatusMsg};
    use crate::clipboard::{ImageKind, Tool};
    use crate::data::RoomId;
    use crate::test_util::{app_80x24, press};

    fn general() -> RoomId {
        RoomId("general".to_string())
    }

    fn png(len: usize) -> ClipboardImage {
        ClipboardImage {
            kind: ImageKind::Png,
            bytes: std::sync::Arc::from(vec![7u8; len]),
        }
    }

    fn open_app() -> App {
        let mut app = app_80x24();
        app.open_room(general());
        app
    }

    fn reads(app: &App) -> usize {
        app.effects
            .iter()
            .filter(|e| matches!(e, Effect::ReadClipboard))
            .count()
    }

    fn read(app: &mut App, clip: Result<Clip, ClipboardError>) {
        update(app, Action::ClipboardRead(clip));
    }

    fn status(app: &App) -> String {
        match app.status_msg.as_ref().expect("a status") {
            StatusMsg::Info(t) | StatusMsg::Error(t) => t.clone(),
        }
    }

    #[test]
    fn ctrl_v_in_insert_mode_asks_for_the_clipboard() {
        let mut app = open_app();
        press(&mut app, "i<C-v>");
        assert_eq!(reads(&app), 1);
    }

    #[test]
    fn p_asks_in_normal_mode_on_the_input_bar_only() {
        let mut app = open_app();
        app.focus = Focus::Messages;
        press(&mut app, "p");
        assert_eq!(reads(&app), 0);
        app.focus = Focus::Input;
        press(&mut app, "p");
        assert_eq!(reads(&app), 1);
        // Command mode has no draft to paste into.
        press(&mut app, ":");
        let before = reads(&app);
        press(&mut app, "<C-v>");
        assert_eq!(reads(&app), before);
    }

    #[test]
    fn an_image_becomes_a_chip_at_the_cursor() {
        let mut app = open_app();
        press(&mut app, "ia");
        read(&mut app, Ok(Clip::Image(png(8))));
        read(&mut app, Ok(Clip::Image(png(8))));
        let chips: Vec<u32> = app
            .input
            .text()
            .chars()
            .filter_map(crate::app::input_buf::chip_number)
            .collect();
        assert_eq!(chips, [1, 2]);
        assert!(app.input.text().starts_with('a'));
        assert_eq!(app.mode, Mode::Insert);
        assert_eq!(status(&app), "Added [Image #2]");
    }

    #[test]
    fn in_normal_mode_p_adds_the_chip_and_stays_in_normal_mode() {
        let mut app = open_app();
        app.focus = Focus::Input;
        press(&mut app, "p");
        read(&mut app, Ok(Clip::Image(png(8))));
        assert_eq!(app.input.attachments().len(), 1);
        assert_eq!(app.mode, Mode::Normal);
    }

    #[test]
    fn text_is_pasted_in_insert_mode() {
        let mut app = open_app();
        press(&mut app, "i");
        read(&mut app, Ok(Clip::Text("a\nb".to_string())));
        assert_eq!(app.input.text(), "a\nb");
        assert!(app.input.attachments().is_empty());
    }

    #[test]
    fn no_image_in_normal_mode_says_so() {
        for clip in [Ok(Clip::Nothing), Ok(Clip::Text("x".to_string()))] {
            let mut app = open_app();
            app.focus = Focus::Input;
            read(&mut app, clip);
            assert_eq!(status(&app), "No image on the clipboard");
            assert!(app.input.is_empty());
        }
    }

    #[test]
    fn an_answer_that_arrives_after_leaving_the_bar_is_dropped() {
        let mut app = open_app();
        app.focus = Focus::Messages;
        read(&mut app, Ok(Clip::Image(png(8))));
        assert!(app.input.is_empty());
    }

    #[test]
    fn a_missing_tool_names_what_to_install() {
        let mut app = open_app();
        press(&mut app, "i");
        read(&mut app, Err(ClipboardError::ToolMissing(Tool::WlPaste)));
        assert!(status(&app).contains("wl-clipboard"));
        assert!(app.input.is_empty());
    }

    #[test]
    fn an_image_over_the_cap_adds_no_chip() {
        let mut app = open_app();
        press(&mut app, "i");
        read(&mut app, Err(ClipboardError::TooLarge));
        assert!(status(&app).contains("too large"));
        read(&mut app, Ok(Clip::Image(png(MAX_IMAGE_BYTES + 1))));
        assert!(status(&app).contains("too large"));
        assert!(app.input.is_empty());
    }

    #[test]
    fn a_sixth_image_is_refused() {
        let mut app = open_app();
        press(&mut app, "i");
        for _ in 0..6 {
            read(&mut app, Ok(Clip::Image(png(4))));
        }
        assert_eq!(app.input.attachments().len(), 5);
        assert!(status(&app).contains("At most 5"));
    }

    #[test]
    fn chips_live_with_the_draft_across_a_room_switch() {
        let mut app = open_app();
        press(&mut app, "i");
        read(&mut app, Ok(Clip::Image(png(4))));
        let other = app
            .rooms
            .iter()
            .map(|r| r.id.clone())
            .find(|id| *id != general())
            .expect("another room");
        app.open_room(other);
        assert!(app.input.attachments().is_empty());
        assert_eq!(
            app.drafts[&DraftKey::room(general())].attachments().len(),
            1
        );
        app.open_room(general());
        assert_eq!(app.input.attachments().len(), 1);
    }

    #[test]
    fn an_edit_takes_no_image() {
        let mut app = open_app();
        press(&mut app, "i");
        app.editing = Some(crate::app::edit::Editing::for_test(general()));
        read(&mut app, Ok(Clip::Image(png(4))));
        assert!(app.input.attachments().is_empty());
        assert!(status(&app).contains("edited message"));
    }
}
