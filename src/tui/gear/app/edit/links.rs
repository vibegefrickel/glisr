//! The edits in the details of a list: the links. `a` adds a link, `e` edits it, `x` removes it
//! and `J` `K` move it.

use crate::{
    model::{Link, ListId},
    tui::gear::{
        app::{App, Command, ContentLine, dialog::PromptKind, edit::Edit},
        keys::Action,
    },
};

/// The schemes of a URL that Enter can open. A link to a file or an app never opens.
const WEB_SCHEMES: [&str; 2] = ["https://", "http://"];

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
fn prompt_text(link: &Link) -> String {
    if link.label.is_empty() {
        link.url.clone()
    } else {
        format!("{} {}", link.label, link.url)
    }
}

impl App {
    /// The keys of the right pane while it shows the details of a list.
    pub(super) fn details_edit(&mut self, list: ListId, action: Action) -> Option<Command> {
        match action {
            Action::Add => self.prompt(PromptKind::NewLink(list), ""),
            Action::Kind => self.pick_kind(list),
            Action::Edit => {
                let link = self.cursor_link()?;
                let (id, text) = (link.id, prompt_text(link));
                self.prompt(PromptKind::EditLink(id), &text);
            }
            Action::Remove => {
                let link = self.cursor_link()?;
                let (id, label) = (link.id, link.shown_label().to_owned());
                self.ask(format!("remove the link {label}"), Edit::RemoveLink(id));
            }
            Action::MoveDown | Action::MoveUp => return self.move_link(action == Action::MoveDown),
            _ => {}
        }
        None
    }

    /// The link under the cursor of the details.
    pub(crate) fn cursor_link(&self) -> Option<&Link> {
        let Some(ContentLine::Link(id)) = self.content_line() else {
            return None;
        };
        self.selected_list()?
            .links
            .iter()
            .find(|link| link.id == id)
    }

    /// `J` and `K` move the link one step. At the end, the link stays.
    fn move_link(&self, down: bool) -> Option<Command> {
        let link = self.cursor_link()?;
        let count = self.selected_list()?.links.len();
        let position = if down {
            Some(link.position + 1)
                .filter(|&next| usize::try_from(next).is_ok_and(|next| next < count))?
        } else {
            link.position.checked_sub(1)?
        };
        Some(Command::Edit(Edit::ReorderLink(link.id, position)))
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
}
