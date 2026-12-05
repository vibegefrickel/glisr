//! The details of a list: `Tab` toggles them, and `a` `e` `x` `J` `K` edit the links.

use crossterm::event::KeyCode;

use super::Fixture;
use crate::{
    model::Link,
    tui::gear::app::{
        ContentLine, ListView, Overlay, Pane, RowOrder, Selection, dialog::PromptKind,
    },
};

const LIST: &str = "Bavarian Forest";

/// The fixture with `Bavarian Forest` open in the details and the links of `links`, as
/// (label, URL).
fn details(links: &[(&str, &str)]) -> Fixture {
    let fixture = Fixture::new();
    let id = fixture.list(LIST).id;
    for (label, url) in links {
        fixture.store.add_link(id, label, url).unwrap();
    }
    let mut fixture = fixture.reopened();
    fixture.open_list(LIST);
    fixture.press(KeyCode::Tab);
    fixture
}

fn links(fixture: &Fixture) -> Vec<(String, String)> {
    fixture
        .list(LIST)
        .links
        .iter()
        .map(|link| (link.label.clone(), link.url.clone()))
        .collect()
}

fn link(fixture: &Fixture, index: usize) -> Link {
    fixture.list(LIST).links[index].clone()
}

#[test]
fn tab_toggles_the_rows_and_the_details_of_a_list_in_the_right_pane() {
    let mut fixture = details(&[]);
    assert_eq!(fixture.app().list_view, ListView::Details);
    assert_eq!(fixture.app().pane, Pane::Content);
    assert_eq!(
        fixture.app().content_lines(),
        [
            ContentLine::Note(0),
            ContentLine::Blank,
            ContentLine::Links,
            ContentLine::Blank,
            ContentLine::Routes
        ]
    );
    assert_eq!(fixture.line(), Some(ContentLine::Links));
    fixture.press(KeyCode::Tab);
    assert_eq!(fixture.app().list_view, ListView::Rows);
    assert!(matches!(fixture.line(), Some(ContentLine::Category(_))));
}

#[test]
fn tab_moves_the_focus_in_the_left_pane_and_on_the_closet() {
    let mut fixture = Fixture::new();
    let id = fixture.list(LIST).id;
    fixture.app_mut().select(Selection::List(id));
    fixture.press(KeyCode::Tab);
    assert_eq!(fixture.app().pane, Pane::Content);
    assert_eq!(fixture.app().list_view, ListView::Rows);
    fixture.open(Selection::Closet);
    fixture.press(KeyCode::Tab);
    assert_eq!(fixture.app().pane, Pane::Lists);
    assert_eq!(fixture.app().list_view, ListView::Rows);
}

#[test]
fn the_details_stay_when_the_left_pane_selects_another_list() {
    let mut fixture = details(&[]);
    let first = fixture.app().selection();
    fixture.press(KeyCode::Char('h'));
    fixture.press(KeyCode::Char('j'));
    assert_ne!(fixture.app().selection(), first);
    assert!(fixture.app().shows_details());
}

#[test]
fn a_adds_a_link_with_a_label_and_one_without() {
    let mut fixture = details(&[]);
    fixture.press(KeyCode::Char('a'));
    assert!(matches!(
        &fixture.app().overlay,
        Some(Overlay::Prompt(prompt)) if matches!(prompt.kind, PromptKind::NewLink(_))
    ));
    fixture.keys("Route on the ridge https://example.org/route\n");
    fixture.press(KeyCode::Char('a'));
    fixture.keys("https://routeplanner.example/map\n");
    assert_eq!(
        links(&fixture),
        [
            (
                "Route on the ridge".to_owned(),
                "https://example.org/route".to_owned()
            ),
            (String::new(), "https://routeplanner.example/map".to_owned()),
        ]
    );
    let second = link(&fixture, 1);
    assert_eq!(fixture.line(), Some(ContentLine::Link(second.id)));
    assert_eq!(second.shown_label(), "routeplanner.example");
    fixture.assert_dense();
}

#[test]
fn a_link_needs_exactly_one_web_url() {
    let mut fixture = details(&[]);
    for typed in [
        "just a label\n",
        "Passwords file:///etc/passwd\n",
        "two https://a.example https://b.example\n",
        "https://\n",
    ] {
        fixture.press(KeyCode::Char('a'));
        fixture.keys(typed);
        assert!(fixture.error().is_some(), "{typed:?}");
        assert_eq!(fixture.prompt_text(), Some(typed.trim_end()));
        fixture.press(KeyCode::Esc);
        assert!(fixture.closed());
    }
    assert!(links(&fixture).is_empty());
    assert!(
        fixture
            .stored()
            .lists
            .iter()
            .all(|list| list.links.is_empty())
    );
}

#[test]
fn e_edits_the_link_under_the_cursor() {
    let mut fixture = details(&[
        ("Route", "https://example.org/route"),
        ("", "https://example.org/map"),
    ]);
    let first = link(&fixture, 0);
    fixture.cursor_on(ContentLine::Link(first.id));
    fixture.press(KeyCode::Char('e'));
    let Some(Overlay::Prompt(prompt)) = &fixture.app().overlay else {
        panic!("no prompt");
    };
    assert_eq!(prompt.field.text(), "Route https://example.org/route");
    fixture.keys("/day-2\n");
    assert_eq!(
        links(&fixture)[0],
        (
            "Route".to_owned(),
            "https://example.org/route/day-2".to_owned()
        )
    );
    assert_eq!(fixture.line(), Some(ContentLine::Link(first.id)));
    let second = link(&fixture, 1);
    fixture.cursor_on(ContentLine::Link(second.id));
    fixture.press(KeyCode::Char('e'));
    let Some(Overlay::Prompt(prompt)) = &fixture.app().overlay else {
        panic!("no prompt");
    };
    assert_eq!(
        prompt.field.text(),
        "https://example.org/map",
        "no label, no space"
    );
    fixture.press(KeyCode::Esc);
    fixture.cursor_on(ContentLine::Links);
    fixture.press(KeyCode::Char('e'));
    assert!(fixture.closed(), "the heading has no link to edit");
}

#[test]
fn x_asks_and_y_removes_the_link() {
    let mut fixture = details(&[
        ("Route", "https://example.org/route"),
        ("Hut", "https://example.org/hut"),
    ]);
    let first = link(&fixture, 0);
    fixture.cursor_on(ContentLine::Link(first.id));
    fixture.press(KeyCode::Char('x'));
    let Some(Overlay::Question(question)) = &fixture.app().overlay else {
        panic!("no question");
    };
    assert_eq!(question.text, "remove the link Route");
    fixture.press(KeyCode::Char('y'));
    assert_eq!(
        links(&fixture),
        [("Hut".to_owned(), "https://example.org/hut".to_owned())]
    );
    let hut = link(&fixture, 0);
    assert_eq!(fixture.line(), Some(ContentLine::Link(hut.id)));
    fixture.assert_dense();
}

#[test]
fn j_and_k_move_the_link_and_stop_at_the_ends_also_in_a_sorted_view() {
    let mut fixture = details(&[
        ("a", "https://example.org/a"),
        ("b", "https://example.org/b"),
    ]);
    fixture.app_mut().order = RowOrder::Name;
    let first = link(&fixture, 0);
    fixture.cursor_on(ContentLine::Link(first.id));
    fixture.press(KeyCode::Char('K'));
    assert_eq!(links(&fixture)[0].0, "a", "the first link stays first");
    fixture.press(KeyCode::Char('J'));
    assert_eq!(links(&fixture)[1].0, "a");
    assert_eq!(fixture.line(), Some(ContentLine::Link(first.id)));
    fixture.press(KeyCode::Char('J'));
    assert_eq!(links(&fixture)[1].0, "a", "the last link stays last");
    fixture.press(KeyCode::Char('K'));
    assert_eq!(links(&fixture)[0].0, "a");
    assert!(fixture.error().is_none());
    assert!(
        fixture.app().status.text.is_empty(),
        "{}",
        fixture.app().status.text
    );
    fixture.assert_dense();
}

#[test]
fn j_and_k_walk_over_the_links_and_the_details_have_no_filter() {
    let mut fixture = details(&[
        ("a", "https://example.org/a"),
        ("b", "https://example.org/b"),
    ]);
    let (first, second) = (link(&fixture, 0), link(&fixture, 1));
    // A pane of 20 rows shows the whole note, so `j` moves the cursor and scrolls nothing.
    fixture.app_mut().content_rows = 20;
    fixture.press(KeyCode::Char('j'));
    assert_eq!(fixture.line(), Some(ContentLine::Link(first.id)));
    fixture.press(KeyCode::Char('j'));
    assert_eq!(fixture.line(), Some(ContentLine::Link(second.id)));
    // The heading of the adventures comes after the links, and it is the last line.
    fixture.press(KeyCode::Char('j'));
    fixture.press(KeyCode::Char('j'));
    assert_eq!(fixture.line(), Some(ContentLine::Routes));
    fixture.press(KeyCode::Char('k'));
    fixture.press(KeyCode::Char('k'));
    fixture.press(KeyCode::Char('k'));
    assert_eq!(fixture.line(), Some(ContentLine::Links));
    fixture.press(KeyCode::Char('/'));
    assert!(fixture.app().overlay.is_none());
    assert!(fixture.app().status.text.contains("no filter"));
}
