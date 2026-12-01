//! The links of a message, and which of them may be opened.
//!
//! `of_message` finds the links the message draws as links, in order: it walks the lines the way the
//! layout does (`ui::blocks`), so the lines of a fenced block are skipped and a table's cells are
//! scanned one by one, and each line is scanned for `[text](url)`, `<url|text>` and bare `scheme://`
//! urls (`ui::markdown`). Text in a code span is never searched. A target that is the same as an
//! earlier one is listed once, with the first text.
//!
//! `allowed` is the one check of what may be opened: `http`, `https` and `mailto`, with nothing in the
//! url that could be invisible or hide where it goes. The picker, the context popup and the opener
//! all take only links that pass it, so they cannot disagree.
//!
//! The raw body is read, never a sanitized copy: sanitizing would drop a control character out of a
//! url and open another url than the one written. A url with one is refused instead.
//!
//! Pure: no IO. A url is never printed by this module.

use crate::ui::blocks::{self, Kind, TableLine};
use crate::ui::markdown;

/// The longest url that is opened, in bytes.
pub const MAX_URL_BYTES: usize = 2048;

/// A link of a message: the text it is drawn with and the url it goes to.
#[derive(Clone, PartialEq, Eq)]
pub struct Link {
    pub text: String,
    pub url: String,
}

/// Redacting `Debug`: the text and the url are message content, so nothing of them is printed.
impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Link {{ .. }}")
    }
}

/// True when `url` may be opened: an `http` or `https` url with a host, or a `mailto` address, the
/// scheme compared without regard to case; no space, control, invisible or direction-changing
/// character; at most `MAX_URL_BYTES` bytes.
pub fn allowed(url: &str) -> bool {
    if url.is_empty() || url.len() > MAX_URL_BYTES {
        return false;
    }
    // `sanitize` changes any character that could hide or spoof, and a space is not one it drops.
    if crate::ui::sanitize::sanitize(url) != url || url.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" => rest.strip_prefix("//").is_some_and(|after| {
            let host = after.split(['/', '?', '#']).next().unwrap_or_default();
            !host.is_empty()
        }),
        "mailto" => !rest.is_empty(),
        _ => false,
    }
}

/// Every link of `body`, in order and without a target twice, whether or not it may be opened.
pub fn found_in(body: &str) -> Vec<Link> {
    let mut out: Vec<Link> = Vec::new();
    let mut add = |text: &str, parsed: &markdown::Parsed| {
        for link in &parsed.links {
            let url = text[link.target.clone()].to_string();
            if !out.iter().any(|l| l.url == url) {
                out.push(Link {
                    text: parsed.drawn(text, &link.text),
                    url,
                });
            }
        }
    };
    for line in blocks::parse(body) {
        let content = &body[line.content.clone()];
        match &line.kind {
            Kind::Fence | Kind::Code | Kind::Rule => {}
            Kind::Table(TableLine::Delimiter(_)) => {}
            Kind::Table(_) => {
                for cell in blocks::cells(content).unwrap_or_default() {
                    add(&cell, &markdown::scan_line(&cell));
                }
            }
            _ => add(content, &markdown::scan_line(content)),
        }
    }
    out
}

/// The links of `body` that may be opened, in order.
pub fn of_message(body: &str) -> Vec<Link> {
    found_in(body)
        .into_iter()
        .filter(|link| allowed(&link.url))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(body: &str) -> Vec<String> {
        of_message(body).into_iter().map(|l| l.url).collect()
    }

    #[test]
    fn the_schemes_that_open_are_http_https_and_mailto() {
        for url in [
            "http://example.com",
            "https://example.com/a?b=c#d",
            "HTTPS://EXAMPLE.COM",
            "mailto:a@example.com",
            "https://user@example.com:8080/x",
        ] {
            assert!(allowed(url), "{url}");
        }
        for url in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "ftp://example.com",
            "data:text/html,x",
            "tel:+351912345678",
            "example.com",
            "https:example.com",
            "https://",
            "https:///path",
            "mailto:",
            "",
        ] {
            assert!(!allowed(url), "{url:?}");
        }
    }

    #[test]
    fn a_url_that_could_hide_where_it_goes_is_refused() {
        for url in [
            "https://exa mple.com",
            "https://example.com/\u{1b}[2J",
            "https://example.com/a\nb",
            "https://example.com/a\tb",
            "https://example.com/\u{202e}moc.elpmaxe",
            "https://example.com/\u{200b}",
            "https://example.com/\u{2066}",
            "https://example.com/\u{10eeee}",
        ] {
            assert!(!allowed(url), "{url:?}");
        }
    }

    #[test]
    fn a_url_over_the_limit_is_refused() {
        let long = format!("https://example.com/{}", "a".repeat(MAX_URL_BYTES));
        assert!(!allowed(&long));
        let fits = format!("https://example.com/{}", "a".repeat(MAX_URL_BYTES - 20));
        assert_eq!(fits.len(), MAX_URL_BYTES);
        assert!(allowed(&fits));
    }

    #[test]
    fn a_message_has_its_markdown_links_and_bare_urls_in_order() {
        let links = of_message("see [docs](https://example.com/d) and https://example.org/x");
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].text, "docs");
        assert_eq!(links[0].url, "https://example.com/d");
        assert_eq!(links[1].text, "https://example.org/x");
        assert_eq!(links[1].url, "https://example.org/x");
    }

    #[test]
    fn links_in_lists_quotes_headings_and_table_cells_are_links() {
        let body = "- item [a](https://a.example)\n> quote https://b.example\n# head [c](https://c.example)\n| h | k |\n|---|---|\n| [d](https://d.example) | x |";
        assert_eq!(
            urls(body),
            vec![
                "https://a.example",
                "https://b.example",
                "https://c.example",
                "https://d.example"
            ]
        );
    }

    #[test]
    fn a_header_cell_is_searched_and_the_delimiter_row_is_not() {
        let body = "| [h](https://h.example) |\n|---|\n| 1 |";
        assert_eq!(urls(body), vec!["https://h.example"]);
    }

    #[test]
    fn code_is_not_searched() {
        assert!(urls("`https://a.example` and `[x](https://b.example)`").is_empty());
        assert!(urls("```\nhttps://a.example\n[x](https://b.example)\n```").is_empty());
        // Text outside the code is.
        assert_eq!(
            urls("```\nhttps://a.example\n```\nhttps://c.example"),
            vec!["https://c.example"]
        );
        // A fence never closed is plain text, so its lines are searched.
        assert_eq!(urls("```\nhttps://a.example"), vec!["https://a.example"]);
    }

    #[test]
    fn the_same_target_is_listed_once_with_the_first_text() {
        let links =
            of_message("[one](https://a.example) [two](https://a.example) https://a.example");
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].text, "one");
    }

    #[test]
    fn a_link_that_may_not_open_is_not_in_the_list_but_is_found() {
        let body = "[x](javascript:alert(1)) [y](file:///etc/passwd) [z](https://ok.example)";
        assert_eq!(urls(body), vec!["https://ok.example"]);
        // `found_in` still sees the refused ones, so a notice can say none can be opened.
        assert_eq!(found_in(body).len(), 3);
        assert!(of_message("[x](javascript:alert(1))").is_empty());
        assert_eq!(found_in("[x](javascript:alert(1))").len(), 1);
    }

    #[test]
    fn the_text_that_hides_the_target_is_kept_beside_it() {
        let links = of_message("[github.com](https://evil.example/login)");
        assert_eq!(links[0].text, "github.com");
        assert_eq!(links[0].url, "https://evil.example/login");
    }

    #[test]
    fn a_link_with_a_control_character_in_it_is_refused_not_cleaned() {
        // A sanitized copy would open `https://example.com/x`: the raw url is refused instead.
        assert!(of_message("see https://example.com/\u{1b}x ok").is_empty());
        assert_eq!(found_in("see https://example.com/\u{1b}x ok").len(), 1);
    }

    #[test]
    fn a_message_without_links_has_none_and_debug_prints_no_text() {
        assert!(of_message("plain words and file.txt").is_empty());
        assert!(found_in("").is_empty());
        let link = Link {
            text: "SENTINEL-TEXT".to_string(),
            url: "https://SENTINEL-URL.example".to_string(),
        };
        let shown = format!("{link:?} {:?}", vec![link.clone()]);
        assert!(!shown.contains("SENTINEL"), "{shown}");
    }
}
