//! The web links of the Gear tab and the Routes tab: the parse of the link prompt, the check of
//! a web URL and the open of a URL in the browser with the macOS command `open`.

use std::{
    io,
    process::{self, Stdio},
};

use crate::model::Link;

/// The schemes of a URL that Enter can open. A link to a file or an app never opens.
const WEB_SCHEMES: [&str; 2] = ["https://", "http://"];

/// Opens a URL. The sessions keep a function of this type, so a test opens no browser.
pub(crate) type OpenUrl = fn(&str) -> io::Result<()>;

/// The label and the URL of a link, as the prompt reads them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkDraft {
    pub(crate) label: String,
    pub(crate) url: String,
}

impl LinkDraft {
    /// Reads `label URL` or `URL label`. The word with `http://` or `https://` is the URL, and
    /// the other words are the label. An empty label is valid, the view then shows the host.
    pub(crate) fn parse(text: &str) -> Result<Self, &'static str> {
        let (urls, words): (Vec<&str>, Vec<&str>) =
            text.split_whitespace().partition(|word| is_web_url(word));
        match urls.as_slice() {
            [url] => Ok(Self {
                label: words.join(" "),
                url: (*url).to_owned(),
            }),
            [] => Err("the link needs a URL with https:// or http://"),
            _ => Err("the link has more than one URL"),
        }
    }
}

/// `true` for a URL that starts with a web scheme and has more after it.
pub(crate) fn is_web_url(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    WEB_SCHEMES
        .iter()
        .any(|scheme| lower.starts_with(scheme) && lower.len() > scheme.len())
}

/// The text of the prompt that edits `link`: the label, then the URL.
pub(crate) fn prompt_text(link: &Link) -> String {
    if link.label.is_empty() {
        link.url.clone()
    } else {
        format!("{} {}", link.label, link.url)
    }
}

/// Opens the web URL `url` with `open_url`. The result is the notice of the message row, or the
/// error. Only a URL with a web scheme opens.
pub(crate) fn open(open_url: OpenUrl, url: &str) -> Result<String, String> {
    let result = if is_web_url(url) {
        open_url(url)
    } else {
        Err(io::Error::other(
            "only a URL with https:// or http:// opens",
        ))
    };
    match result {
        Ok(()) => Ok(format!("opened {url}")),
        Err(error) => {
            tracing::warn!("open {url} failed: {error}");
            Err(format!("cannot open {url}: {error}"))
        }
    }
}

/// Opens `url` with the macOS command `open`, so the default browser shows it. The TUI owns the
/// terminal, so `open` gets no standard streams.
pub(crate) fn open_in_browser(url: &str) -> io::Result<()> {
    run_opener("open", url)
}

/// Runs `program` with `url` and no standard streams, so a test can use a harmless program.
fn run_opener(program: &str, url: &str) -> io::Result<()> {
    let status = process::Command::new(program)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("open ended with {status}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_with_a_web_scheme_is_the_url_and_the_rest_is_the_label() {
        let draft = |label: &str, url: &str| {
            Ok(LinkDraft {
                label: label.to_owned(),
                url: url.to_owned(),
            })
        };
        assert_eq!(
            LinkDraft::parse("  Route   day 1 https://example.org/a  "),
            draft("Route day 1", "https://example.org/a")
        );
        assert_eq!(
            LinkDraft::parse("HTTP://example.org Map"),
            draft("Map", "HTTP://example.org")
        );
        assert_eq!(
            LinkDraft::parse("http://example.org"),
            draft("", "http://example.org")
        );
        LinkDraft::parse("").unwrap_err();
        LinkDraft::parse("example.org").unwrap_err();
        LinkDraft::parse("https:// x").unwrap_err();
        LinkDraft::parse("a https://a.example b https://b.example").unwrap_err();
    }

    #[test]
    fn only_http_and_https_are_web_urls() {
        assert!(is_web_url("https://example.org"));
        assert!(is_web_url("Http://example.org"));
        assert!(!is_web_url("https://"));
        assert!(!is_web_url("file:///etc/passwd"));
        assert!(!is_web_url("javascript:alert(1)"));
        assert!(!is_web_url("ftp://example.org"));
    }

    #[test]
    fn the_prompt_text_has_the_label_before_the_url() {
        let mut link = Link {
            id: crate::model::LinkId(1),
            label: "Route".to_owned(),
            url: "https://example.org".to_owned(),
            position: 0,
        };
        assert_eq!(prompt_text(&link), "Route https://example.org");
        link.label.clear();
        assert_eq!(prompt_text(&link), "https://example.org");
    }

    #[test]
    fn open_gives_the_notice_or_the_error_and_opens_only_a_web_url() {
        assert_eq!(
            open(|_| Ok(()), "https://example.org"),
            Ok("opened https://example.org".to_owned())
        );
        let failed = open(
            |_| Err(io::Error::other("no browser")),
            "https://example.org",
        );
        assert_eq!(
            failed,
            Err("cannot open https://example.org: no browser".to_owned())
        );
        let refused = open(|_| panic!("never opens"), "file:///etc/passwd").unwrap_err();
        assert!(refused.contains("only a URL with https://"), "{refused}");
    }

    #[test]
    fn the_opener_is_ok_when_the_program_succeeds_and_an_error_when_it_fails() {
        run_opener("true", "https://example.org").unwrap();
        let failed = run_opener("false", "https://example.org").unwrap_err();
        assert!(failed.to_string().contains("open ended with"), "{failed}");
        run_opener("glisr-no-such-program", "https://example.org").unwrap_err();
    }
}
