//! The theme gallery (the `theme-gallery` spec): every theme the user can pick, by name.
//!
//! Three sources, in this order in the list:
//! - `rockettui`: the user's own `theme.toml` (or the built-in look when there is none),
//! - the built-in themes, embedded in the binary from `themes/*.toml`,
//! - the files of `themes/` in the config directory.
//!
//! Every theme is a `theme.toml`-format file parsed by `theme::parse`, so an element it does not
//! set keeps the built-in style. This module only builds values: it never writes, so `theme.toml`
//! and the files of `themes/` are never changed by anything here (the only write is the `theme` key
//! of `config.toml`, by `config::write`). A user file that is unreadable, badly named, clashes with
//! another theme or has an invalid value is skipped with a notice and does not stop the app.

use super::Theme;
use super::diag::Severity;
use super::theme;
use crate::ui::sanitize::sanitize_line;

/// The name of the theme that is `theme.toml`, and the default selection.
pub const DEFAULT_THEME: &str = "rockettui";

/// Names are stored in `config.toml`, so removing or renaming one is a breaking change.
pub const BUILTIN: &[(&str, &str)] = &[
    (
        "catppuccin-latte",
        include_str!("themes/catppuccin-latte.toml"),
    ),
    (
        "catppuccin-macchiato",
        include_str!("themes/catppuccin-macchiato.toml"),
    ),
    (
        "catppuccin-mocha",
        include_str!("themes/catppuccin-mocha.toml"),
    ),
    ("dracula", include_str!("themes/dracula.toml")),
    ("gruvbox-dark", include_str!("themes/gruvbox-dark.toml")),
    ("nord", include_str!("themes/nord.toml")),
    ("solarized-dark", include_str!("themes/solarized-dark.toml")),
    ("tokyo-night", include_str!("themes/tokyo-night.toml")),
];

/// The longest theme name.
pub const MAX_NAME: usize = 40;
/// How many files of `themes/` are looked at.
pub const MAX_USER_THEMES: usize = 64;
/// Longest user-written text echoed back in a notice.
const MAX_ECHO: usize = 32;

/// Where a theme comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// `theme.toml`.
    Rockettui,
    Builtin,
    /// A file of `themes/`.
    User,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub origin: Origin,
    pub theme: Theme,
}

/// A file of `themes/` as it was read: its name (the file name without `.toml`) and its text, or
/// why it could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserThemeSource {
    pub name: String,
    pub text: Result<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gallery {
    entries: Vec<Entry>,
    /// Why files of `themes/` were skipped, for the picker to show.
    pub notices: Vec<String>,
}

impl Default for Gallery {
    fn default() -> Self {
        Gallery::build(Theme::default(), &[])
    }
}

/// A valid theme name: 1 to 40 characters of `a-z`, `0-9` and `-`, not starting or ending with `-`.
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// User-written text made safe to show: one line, sanitized, shortened.
pub fn echo(text: &str) -> String {
    sanitize_line(&text.chars().take(MAX_ECHO).collect::<String>()).into_owned()
}

/// Parse theme text on its own. `Err` names the first error (a key and a message, never a line
/// of the file).
fn parse_theme(text: &str) -> Result<Theme, String> {
    let mut problems = Vec::new();
    let parsed = theme::parse(Some(text), &mut problems);
    match problems.iter().find(|p| p.severity == Severity::Error) {
        None => Ok(parsed),
        Some(p) => Err(match &p.key {
            Some(key) => format!("{}: {}", echo(key), echo(&p.message)),
            None => echo(&p.message),
        }),
    }
}

impl Gallery {
    /// The gallery of `rockettui` (already parsed from `theme.toml`) and the files of `themes/`.
    pub fn build(rockettui: Theme, user: &[UserThemeSource]) -> Gallery {
        let mut entries = vec![Entry {
            name: DEFAULT_THEME.to_string(),
            origin: Origin::Rockettui,
            theme: rockettui,
        }];
        // A built-in that does not parse is a bug the unit test catches; skip it rather than panic.
        for (name, text) in BUILTIN {
            if let Ok(theme) = parse_theme(text) {
                entries.push(Entry {
                    name: (*name).to_string(),
                    origin: Origin::Builtin,
                    theme,
                });
            }
        }
        let mut notices = Vec::new();
        let mut files: Vec<&UserThemeSource> = user.iter().collect();
        files.sort_by(|a, b| a.name.cmp(&b.name));
        for file in files {
            let shown = echo(&file.name);
            if !is_valid_name(&file.name) {
                notices.push(format!(
                    "themes/{shown}.toml skipped: use lowercase letters, digits and -"
                ));
                continue;
            }
            if entries.iter().any(|e| e.name == file.name) {
                notices.push(format!(
                    "themes/{shown}.toml skipped: the name is already taken"
                ));
                continue;
            }
            let text = match &file.text {
                Ok(text) => text,
                Err(why) => {
                    notices.push(format!("themes/{shown}.toml skipped: {}", echo(why)));
                    continue;
                }
            };
            match parse_theme(text) {
                Ok(theme) => entries.push(Entry {
                    name: file.name.clone(),
                    origin: Origin::User,
                    theme,
                }),
                Err(why) => notices.push(format!("themes/{shown}.toml skipped: {why}")),
            }
        }
        Gallery { entries, notices }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name)
    }

    /// The names in list order.
    pub fn names(&self) -> Vec<&str> {
        self.entries.iter().map(|e| e.name.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::diag::{ConfigFile, Problem};
    use ratatui::style::Style;

    fn user(name: &str, text: &str) -> UserThemeSource {
        UserThemeSource {
            name: name.to_string(),
            text: Ok(text.to_string()),
        }
    }

    #[test]
    fn every_builtin_parses_with_no_problem_and_the_names_are_valid_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for (name, text) in BUILTIN {
            assert!(is_valid_name(name), "{name}");
            assert!(seen.insert(*name), "duplicate {name}");
            assert_ne!(*name, DEFAULT_THEME);
            let mut problems: Vec<Problem> = Vec::new();
            theme::parse(Some(text), &mut problems);
            assert!(problems.is_empty(), "{name}: {problems:?}");
        }
        let gallery = Gallery::default();
        assert_eq!(gallery.len(), BUILTIN.len() + 1, "none was skipped");
    }

    #[test]
    fn the_builtin_names_are_the_ones_users_store() {
        // Names are written to config.toml: removing or renaming one is a breaking change.
        let names: Vec<&str> = BUILTIN.iter().map(|(n, _)| *n).collect();
        for kept in [
            "catppuccin-macchiato",
            "catppuccin-mocha",
            "catppuccin-latte",
            "nord",
            "gruvbox-dark",
            "solarized-dark",
            "dracula",
            "tokyo-night",
        ] {
            assert!(names.contains(&kept), "{kept}");
        }
    }

    #[test]
    fn rockettui_comes_first_then_builtins_then_user_files_each_in_name_order() {
        let gallery = Gallery::build(
            Theme::default(),
            &[
                user("zeta", "[status.error]\nfg = \"red\"\n"),
                user("my-dark", ""),
            ],
        );
        let names = gallery.names();
        assert_eq!(names[0], "rockettui");
        let builtins: Vec<&str> = BUILTIN.iter().map(|(n, _)| *n).collect();
        assert_eq!(&names[1..=builtins.len()], builtins.as_slice());
        assert_eq!(&names[builtins.len() + 1..], ["my-dark", "zeta"]);
        assert_eq!(gallery.get("zeta").unwrap().origin, Origin::User);
        assert_eq!(gallery.get("nord").unwrap().origin, Origin::Builtin);
        assert_eq!(gallery.get("rockettui").unwrap().origin, Origin::Rockettui);
        assert!(gallery.notices.is_empty());
    }

    #[test]
    fn a_broken_user_file_is_skipped_with_a_notice_and_the_rest_still_work() {
        let gallery = Gallery::build(
            Theme::default(),
            &[
                user("broken", "[status.error]\nfg = \"not-a-colour\"\n"),
                user("fine", "[status.error]\nfg = \"red\"\n"),
            ],
        );
        assert!(gallery.get("broken").is_none());
        assert!(gallery.get("fine").is_some());
        assert_eq!(gallery.notices.len(), 1);
        assert!(
            gallery.notices[0].contains("broken"),
            "{:?}",
            gallery.notices
        );
        assert!(
            gallery.notices[0].contains("status.error"),
            "names the key: {:?}",
            gallery.notices
        );
        assert!(
            !gallery.notices[0].contains("not-a-colour"),
            "never echoes the value"
        );
    }

    #[test]
    fn a_file_cannot_shadow_a_builtin_or_rockettui() {
        let own = Theme {
            status_error: Style::default().fg(ratatui::style::Color::Magenta),
            ..Theme::default()
        };
        let gallery = Gallery::build(
            own.clone(),
            &[
                user("nord", "[status.error]\nfg = \"green\"\n"),
                user("rockettui", "[status.error]\nfg = \"green\"\n"),
            ],
        );
        assert_eq!(gallery.notices.len(), 2, "{:?}", gallery.notices);
        assert!(gallery.notices.iter().all(|n| n.contains("already taken")));
        assert_eq!(gallery.get("rockettui").unwrap().theme, own);
        assert_eq!(gallery.get("nord").unwrap().origin, Origin::Builtin);
        assert_eq!(gallery.names().iter().filter(|n| **n == "nord").count(), 1);
    }

    #[test]
    fn bad_names_and_unreadable_files_are_skipped_and_never_echoed_raw() {
        let gallery = Gallery::build(
            Theme::default(),
            &[
                user("My Theme", ""),
                user("-x", ""),
                user("a\u{1b}[31mb", ""),
                UserThemeSource {
                    name: "locked".into(),
                    text: Err("not valid UTF-8".into()),
                },
            ],
        );
        assert_eq!(gallery.len(), BUILTIN.len() + 1);
        assert_eq!(gallery.notices.len(), 4);
        assert!(gallery.notices.iter().all(|n| !n.contains('\u{1b}')));
        assert!(
            gallery
                .notices
                .iter()
                .any(|n| n.contains("not valid UTF-8"))
        );
    }

    #[test]
    fn a_user_file_unsets_to_the_builtin_defaults() {
        let gallery = Gallery::build(Theme::default(), &[user("tiny", "")]);
        assert_eq!(gallery.get("tiny").unwrap().theme, Theme::default());
    }

    #[test]
    fn the_name_rules() {
        for ok in ["a", "nord", "my-dark-2", "x1"] {
            assert!(is_valid_name(ok), "{ok}");
        }
        for bad in ["", "-a", "a-", "A", "a b", "a_b", "a.b", &"x".repeat(41)] {
            assert!(!is_valid_name(bad), "{bad}");
        }
    }

    /// A theme from the gallery replaces the base look: elements it sets differ from the defaults
    /// and `theme.toml` (the `rockettui` entry) is not mixed into the others.
    #[test]
    fn theme_toml_applies_only_to_rockettui() {
        let mut problems = Vec::new();
        let rockettui = theme::parse(Some("[status.error]\nfg = \"magenta\"\n"), &mut problems);
        assert!(problems.is_empty());
        let gallery = Gallery::build(rockettui, &[]);
        let magenta = Some(ratatui::style::Color::Magenta);
        assert_eq!(
            gallery.get("rockettui").unwrap().theme.status_error.fg,
            magenta
        );
        let nord = &gallery.get("nord").unwrap().theme;
        assert_ne!(nord.status_error.fg, magenta);
        assert_eq!(
            nord.status_error.fg,
            Some(ratatui::style::Color::Rgb(0xbf, 0x61, 0x6a))
        );
        let _ = ConfigFile::Theme;
    }

    /// The readability requirement: in every built-in the cursor rows, the borders, the unread and
    /// mention markers, errors and the search match differ from ordinary text, and the author
    /// palette is the theme's own.
    #[test]
    fn every_builtin_keeps_the_important_elements_distinguishable() {
        let body = Style::default();
        let default = Theme::default();
        for (name, _) in BUILTIN {
            let gallery = Gallery::default();
            let t = &gallery.get(name).unwrap().theme;
            for (what, style) in [
                ("messages.cursor", t.messages_cursor),
                ("messages.cursor_unfocused", t.messages_cursor_unfocused),
                ("sidebar.cursor", t.sidebar_cursor),
                ("sidebar.unread", t.sidebar_unread),
                ("sidebar.mention", t.sidebar_mention),
                ("status.error", t.status_error),
                ("search.match", t.search_match),
                ("border.focused", t.border_focused),
                ("border.unfocused", t.border_unfocused),
                ("theme_picker.selected", t.theme_picker_selected),
                ("messages.unread_divider", t.messages_unread_divider),
            ] {
                assert_ne!(style, body, "{name}: {what} looks like body text");
            }
            assert_ne!(
                t.messages_cursor, t.messages_cursor_unfocused,
                "{name}: focused and unfocused cursor rows differ"
            );
            assert_ne!(t.border_focused, t.border_unfocused, "{name}");
            assert_ne!(
                t.search_match, t.messages_cursor,
                "{name}: a match on the cursor row stands out"
            );
            assert_ne!(
                t.author_palette, default.author_palette,
                "{name} has its own author palette"
            );
            assert!(!t.author_palette.is_empty(), "{name}");
        }
    }

    /// Switching themes never writes a theme file: `theme.toml` and `themes/` are byte-identical
    /// after loading the gallery and saving the `theme` key.
    #[test]
    fn choosing_a_theme_leaves_theme_toml_and_themes_untouched() {
        use crate::config::write::{SettingValue, save_setting};
        use crate::test_util::temp_config_dir;
        let theme_toml = "# mine\n[status.error]\nfg = \"magenta\"\n";
        let own = "[status.error]\nfg = \"green\"\n";
        let dir = temp_config_dir(
            "gallery-untouched",
            &[
                ("theme.toml", theme_toml),
                (
                    "config.toml",
                    "server_url = \"https://chat.example.org\"\nuser_id = \"u1\"\ntoken = \"SECRET\"\n",
                ),
            ],
        );
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        std::fs::write(dir.join("themes/own.toml"), own).unwrap();
        let before = |p: &str| std::fs::read(dir.join(p)).unwrap();
        let (a, b) = (before("theme.toml"), before("themes/own.toml"));
        let mtime = |p: &str| std::fs::metadata(dir.join(p)).unwrap().modified().unwrap();
        let (ma, mb) = (mtime("theme.toml"), mtime("themes/own.toml"));

        let config = crate::config::load_from_dir(&dir).unwrap();
        assert!(config.gallery.get("own").is_some());
        for name in ["nord", "own", "rockettui"] {
            save_setting(&dir, "theme", &SettingValue::Text(name.to_string())).unwrap();
            let again = crate::config::load_from_dir(&dir).unwrap();
            assert_eq!(again.settings.theme, name);
        }
        assert_eq!(before("theme.toml"), a);
        assert_eq!(before("themes/own.toml"), b);
        assert_eq!(mtime("theme.toml"), ma);
        assert_eq!(mtime("themes/own.toml"), mb);
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["config.toml", "theme.toml", "themes"],
            "no stray file"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
