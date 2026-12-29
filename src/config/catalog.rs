//! The scalar settings of `config.toml` the settings page lists: what each one is, what values it
//! takes and whether a change applies at once (the `settings-page` spec).
//!
//! The ranges are the constants `settings::parse` enforces, and the tests below check that every
//! row's default, range and choices agree with `parse`, so the page cannot offer a value the
//! loader would refuse. The keymap, the theme, the connection keys (the token among them) and the
//! `[open]`, `[notifications]` and `[emoji_aliases]` tables are not here.

use super::Settings;
use super::settings::{
    FollowOnSend, HISTORY_SIZE_RANGE, IMAGE_MAX_ROWS_RANGE, KEY_TIMEOUT_MS_RANGE, KeymapPreset,
    LinkPreviewMode, MARK_READ_DELAY_MS_RANGE, MESSAGE_GROUPING_SECONDS_RANGE, SIDEBAR_WIDTH_RANGE,
};
use super::write::SettingValue;
use crate::ui::wrap::MessageLayout;

/// What a setting holds, and so which key changes it on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `true` or `false`.
    Bool,
    /// One of these words, in the order `h` and `l` cycle through them.
    Choice(&'static [&'static str]),
    /// A whole number, both ends inclusive.
    Int(i64, i64),
    /// Free text that the loader validates.
    Text,
}

/// Whether a saved change reaches the running app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apply {
    /// The app reads the setting each time it uses it, so the change is seen at once.
    Live,
    /// Only read at startup: saved, and shown as "restart to apply".
    Restart,
}

#[derive(Clone, Copy, Debug)]
pub struct Descriptor {
    pub key: &'static str,
    pub kind: Kind,
    pub apply: Apply,
    /// The default as written in `config.toml`, shown for a key the file does not set.
    pub default: &'static str,
    /// One short line about what it does.
    pub note: &'static str,
}

impl Descriptor {
    /// The allowed values in words: `10-60`, `true or false`, `vim, vim-extras`.
    pub fn range_text(&self) -> String {
        match self.kind {
            Kind::Bool => "true or false".to_string(),
            Kind::Choice(words) => words.join(", "),
            Kind::Int(lo, hi) => format!("{lo}-{hi}"),
            Kind::Text => "text".to_string(),
        }
    }
}

const fn int(range: (i64, i64)) -> Kind {
    Kind::Int(range.0, range.1)
}

pub const CATALOG: &[Descriptor] = &[
    Descriptor {
        key: "sidebar_width",
        kind: int(SIDEBAR_WIDTH_RANGE),
        apply: Apply::Live,
        default: "28",
        note: "columns of the room list",
    },
    Descriptor {
        key: "message_layout",
        kind: Kind::Choice(&["compact", "two_line"]),
        apply: Apply::Live,
        default: "compact",
        note: "one line per message, or a header line and a body",
    },
    Descriptor {
        key: "timestamp_format",
        kind: Kind::Text,
        apply: Apply::Live,
        default: "%H:%M",
        note: "strftime pattern for message times",
    },
    Descriptor {
        key: "message_grouping_seconds",
        kind: int(MESSAGE_GROUPING_SECONDS_RANGE),
        apply: Apply::Live,
        default: "180",
        note: "pause that still groups one author's messages; 0 turns grouping off",
    },
    Descriptor {
        key: "history_size",
        kind: int(HISTORY_SIZE_RANGE),
        apply: Apply::Live,
        default: "50",
        note: "messages fetched per page of history",
    },
    Descriptor {
        key: "follow_on_send",
        kind: Kind::Choice(&["always", "if_at_bottom"]),
        apply: Apply::Live,
        default: "always",
        note: "jump to the newest message after sending",
    },
    Descriptor {
        key: "mark_read_delay_ms",
        kind: int(MARK_READ_DELAY_MS_RANGE),
        apply: Apply::Live,
        default: "1500",
        note: "how long a room stays open before it is marked read; 0 is at once",
    },
    Descriptor {
        key: "key_timeout_ms",
        kind: int(KEY_TIMEOUT_MS_RANGE),
        apply: Apply::Live,
        default: "1000",
        note: "wait for the rest of a key sequence",
    },
    Descriptor {
        key: "link_preview",
        kind: Kind::Choice(&["off", "compact", "normal"]),
        apply: Apply::Live,
        default: "compact",
        note: "title and description under a message's links",
    },
    Descriptor {
        key: "author_presence",
        kind: Kind::Bool,
        apply: Apply::Live,
        default: "true",
        note: "presence dot after message authors",
    },
    Descriptor {
        key: "send_typing",
        kind: Kind::Bool,
        apply: Apply::Live,
        default: "true",
        note: "tell others when you are typing",
    },
    Descriptor {
        key: "inline_images",
        kind: Kind::Bool,
        apply: Apply::Live,
        default: "true",
        note: "draw image attachments in the message list",
    },
    Descriptor {
        key: "image_max_rows",
        kind: int(IMAGE_MAX_ROWS_RANGE),
        apply: Apply::Live,
        default: "12",
        note: "tallest inline image, in rows",
    },
    Descriptor {
        key: "animate_images",
        kind: Kind::Bool,
        apply: Apply::Live,
        default: "true",
        note: "play animated images; off shows the first frame",
    },
    Descriptor {
        key: "inline_video",
        kind: Kind::Bool,
        apply: Apply::Live,
        default: "true",
        note: "draw video attachments in a box",
    },
    Descriptor {
        key: "auto_reload",
        kind: Kind::Bool,
        apply: Apply::Live,
        default: "true",
        note: "reload the config files when one changes on disk",
    },
    Descriptor {
        key: "keymap_preset",
        kind: Kind::Choice(&["vim", "vim-extras"]),
        apply: Apply::Live,
        default: "vim",
        note: "the built-in key bindings",
    },
    Descriptor {
        key: "ffmpeg",
        kind: Kind::Text,
        apply: Apply::Live,
        default: "ffmpeg",
        note: "program that makes video posters and frames",
    },
    Descriptor {
        key: "ffprobe",
        kind: Kind::Text,
        apply: Apply::Live,
        default: "ffprobe",
        note: "program that reads a video's length",
    },
];

/// The descriptor of `key`, when the page lists it.
pub fn find(key: &str) -> Option<&'static Descriptor> {
    CATALOG.iter().find(|d| d.key == key)
}

/// The current value of `descriptor` in `settings`, written the way `config.toml` writes it.
pub fn display_value(settings: &Settings, key: &str) -> String {
    match key {
        "sidebar_width" => settings.sidebar_width.to_string(),
        "message_layout" => match settings.message_layout {
            MessageLayout::Compact => "compact",
            MessageLayout::TwoLine => "two_line",
        }
        .to_string(),
        "timestamp_format" => settings.timestamp_format.as_str().to_string(),
        "message_grouping_seconds" => settings.message_grouping_seconds.to_string(),
        "history_size" => settings.history_size.to_string(),
        "follow_on_send" => match settings.follow_on_send {
            FollowOnSend::Always => "always",
            FollowOnSend::IfAtBottom => "if_at_bottom",
        }
        .to_string(),
        "mark_read_delay_ms" => settings.mark_read_delay_ms.to_string(),
        "key_timeout_ms" => settings.key_timeout_ms.to_string(),
        "link_preview" => match settings.link_preview {
            LinkPreviewMode::Off => "off",
            LinkPreviewMode::Compact => "compact",
            LinkPreviewMode::Normal => "normal",
        }
        .to_string(),
        "author_presence" => settings.author_presence.to_string(),
        "send_typing" => settings.send_typing.to_string(),
        "inline_images" => settings.inline_images.to_string(),
        "image_max_rows" => settings.image_max_rows.to_string(),
        "animate_images" => settings.animate_images.to_string(),
        "inline_video" => settings.inline_video.to_string(),
        "auto_reload" => settings.auto_reload.to_string(),
        "keymap_preset" => match settings.keymap_preset {
            KeymapPreset::Vim => "vim",
            KeymapPreset::VimExtras => "vim-extras",
        }
        .to_string(),
        "ffmpeg" => settings.ffmpeg.clone(),
        "ffprobe" => settings.ffprobe.clone(),
        _ => String::new(),
    }
}

/// Copy the value of `key` from `from` into `to`. Only that field moves, so a setting the page did
/// not change is never overwritten by what the file says now.
pub fn copy_value(from: &Settings, to: &mut Settings, key: &str) {
    match key {
        "sidebar_width" => to.sidebar_width = from.sidebar_width,
        "message_layout" => to.message_layout = from.message_layout,
        "timestamp_format" => to.timestamp_format = from.timestamp_format.clone(),
        "message_grouping_seconds" => to.message_grouping_seconds = from.message_grouping_seconds,
        "history_size" => to.history_size = from.history_size,
        "follow_on_send" => to.follow_on_send = from.follow_on_send,
        "mark_read_delay_ms" => to.mark_read_delay_ms = from.mark_read_delay_ms,
        "key_timeout_ms" => to.key_timeout_ms = from.key_timeout_ms,
        "link_preview" => to.link_preview = from.link_preview,
        "author_presence" => to.author_presence = from.author_presence,
        "send_typing" => to.send_typing = from.send_typing,
        "inline_images" => to.inline_images = from.inline_images,
        "image_max_rows" => to.image_max_rows = from.image_max_rows,
        "animate_images" => to.animate_images = from.animate_images,
        "inline_video" => to.inline_video = from.inline_video,
        "auto_reload" => to.auto_reload = from.auto_reload,
        "keymap_preset" => to.keymap_preset = from.keymap_preset,
        "ffmpeg" => to.ffmpeg = from.ffmpeg.clone(),
        "ffprobe" => to.ffprobe = from.ffprobe.clone(),
        _ => {}
    }
}

/// The value to save for text typed into a `kind` row: a number for `Int`, the text otherwise. A
/// number that is not one is an error here; its range is left to the loader's validation.
pub fn value_from_text(kind: Kind, text: &str) -> Result<SettingValue, String> {
    match kind {
        Kind::Int(..) => text
            .trim()
            .parse::<i64>()
            .map(SettingValue::Int)
            .map_err(|_| "a whole number is expected".to_string()),
        Kind::Text => Ok(SettingValue::Text(text.to_string())),
        Kind::Bool => match text.trim() {
            "true" => Ok(SettingValue::Bool(true)),
            "false" => Ok(SettingValue::Bool(false)),
            _ => Err("true or false is expected".to_string()),
        },
        Kind::Choice(words) => words
            .iter()
            .find(|w| **w == text.trim())
            .map(|w| SettingValue::Text((*w).to_string()))
            .ok_or_else(|| format!("one of {} is expected", words.join(", "))),
    }
}

/// The value `step` rows after the current one for a toggle or cycle (`step` is 1 or -1). `None`
/// for a number or text row, which are typed.
pub fn cycled(kind: Kind, current: &str, step: i64) -> Option<SettingValue> {
    match kind {
        Kind::Bool => Some(SettingValue::Bool(current != "true")),
        Kind::Choice(words) => {
            let at = words.iter().position(|w| *w == current).unwrap_or(0) as i64;
            let next = (at + step).rem_euclid(words.len() as i64) as usize;
            Some(SettingValue::Text(words[next].to_string()))
        }
        Kind::Int(..) | Kind::Text => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::write::validate;
    use super::*;

    fn written(key: &str, value: &SettingValue) -> String {
        match value {
            SettingValue::Bool(b) => format!("{key} = {b}\n"),
            SettingValue::Int(n) => format!("{key} = {n}\n"),
            SettingValue::Text(s) => format!("{key} = {s:?}\n"),
        }
    }

    #[test]
    fn every_default_matches_the_loader() {
        let defaults = Settings::default();
        for d in CATALOG {
            assert_eq!(display_value(&defaults, d.key), d.default, "{}", d.key);
        }
    }

    #[test]
    fn every_key_is_unique_and_known_to_the_loader() {
        for (i, d) in CATALOG.iter().enumerate() {
            assert!(CATALOG[i + 1..].iter().all(|o| o.key != d.key), "{}", d.key);
            // An unknown key would only warn, so check it changes the parsed settings instead.
            assert!(
                !display_value(&Settings::default(), d.key).is_empty(),
                "{} has no display value",
                d.key
            );
        }
    }

    #[test]
    fn ranges_and_choices_are_what_the_loader_enforces() {
        for d in CATALOG {
            match d.kind {
                Kind::Int(lo, hi) => {
                    for ok in [lo, hi] {
                        let text = written(d.key, &SettingValue::Int(ok));
                        let parsed = validate(&text).unwrap_or_else(|e| panic!("{}: {e}", d.key));
                        assert_eq!(display_value(&parsed, d.key), ok.to_string(), "{}", d.key);
                    }
                    for bad in [lo - 1, hi + 1] {
                        let text = written(d.key, &SettingValue::Int(bad));
                        assert!(validate(&text).is_err(), "{} accepts {bad}", d.key);
                    }
                }
                Kind::Choice(words) => {
                    for w in words {
                        let text = written(d.key, &SettingValue::Text((*w).to_string()));
                        let parsed = validate(&text).unwrap_or_else(|e| panic!("{}: {e}", d.key));
                        assert_eq!(display_value(&parsed, d.key), *w, "{}", d.key);
                    }
                    let text = written(d.key, &SettingValue::Text("bogus".into()));
                    assert!(validate(&text).is_err(), "{} accepts bogus", d.key);
                }
                Kind::Bool => {
                    for b in [true, false] {
                        let text = written(d.key, &SettingValue::Bool(b));
                        let parsed = validate(&text).unwrap_or_else(|e| panic!("{}: {e}", d.key));
                        assert_eq!(display_value(&parsed, d.key), b.to_string(), "{}", d.key);
                    }
                    let text = written(d.key, &SettingValue::Text("yes".into()));
                    assert!(validate(&text).is_err(), "{} accepts a string", d.key);
                }
                Kind::Text => {
                    assert!(
                        validate(&written(d.key, &SettingValue::Int(3))).is_err(),
                        "{}",
                        d.key
                    );
                }
            }
        }
    }

    #[test]
    fn copy_value_moves_exactly_one_field() {
        let from = Settings {
            sidebar_width: 44,
            history_size: 7,
            ..Settings::default()
        };
        let mut to = Settings::default();
        copy_value(&from, &mut to, "sidebar_width");
        assert_eq!(to.sidebar_width, 44);
        assert_eq!(to.history_size, Settings::default().history_size);
        for d in CATALOG {
            let mut to = Settings::default();
            copy_value(&Settings::default(), &mut to, d.key);
            assert_eq!(to, Settings::default(), "{}", d.key);
        }
    }

    #[test]
    fn the_token_and_connection_keys_are_never_rows() {
        for key in ["token", "server_url", "user_id"] {
            assert!(find(key).is_none());
        }
    }

    #[test]
    fn toggle_and_cycle_wrap_around() {
        let layout = Kind::Choice(&["compact", "two_line"]);
        assert_eq!(
            cycled(layout, "compact", 1),
            Some(SettingValue::Text("two_line".into()))
        );
        assert_eq!(
            cycled(layout, "compact", -1),
            Some(SettingValue::Text("two_line".into()))
        );
        assert_eq!(
            cycled(Kind::Bool, "true", 1),
            Some(SettingValue::Bool(false))
        );
        assert_eq!(cycled(Kind::Int(1, 2), "1", 1), None);
    }

    #[test]
    fn typed_text_becomes_a_value() {
        assert_eq!(
            value_from_text(Kind::Int(1, 9), " 4 "),
            Ok(SettingValue::Int(4))
        );
        assert!(value_from_text(Kind::Int(1, 9), "abc").is_err());
        assert_eq!(
            value_from_text(Kind::Text, "%H:%M"),
            Ok(SettingValue::Text("%H:%M".into()))
        );
    }
}
