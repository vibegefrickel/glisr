//! Edit tests: each key runs through the session into a store below a temporary directory.
//! Each test reads the app and the store. The helpers sit here, and each view has its own file.

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

use super::library;
use crate::{
    config::Config,
    model::{Category, ClosetCategory, ClosetPlace, Item, ItemDraft, Library, List, Row, RowPlace},
    store::Store,
    tui::{
        command::Command,
        gear::app::{App, ContentLine, Overlay, Pane, Selection},
        session::{command::CommandTab, gear::Session},
    },
};

mod buffer;
mod build;
mod closet;
mod dialogs;
mod links;
mod list;
mod lists;
mod moves;
mod routes;

/// A session over a store in a temporary directory. The directory goes away with the value.
pub(crate) struct Fixture {
    dir: tempfile::TempDir,
    pub(crate) store: Store,
    pub(crate) session: Session,
}

impl Fixture {
    /// The store holds the invented library of the app tests. The ids are new.
    pub(crate) fn new() -> Self {
        let fixture = Self::empty();
        seed(&fixture.store, &library());
        fixture.reopened()
    }

    /// An empty store.
    pub(crate) fn empty() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("glisr.sqlite3")).unwrap();
        let sheets = dir.path().join("sheets");
        let session = Session::new(
            &Config::default(),
            store.load().unwrap(),
            store.clone(),
            sheets,
        );
        Self {
            dir,
            store,
            session,
        }
    }

    /// A new session on the data of the store.
    fn reopened(self) -> Self {
        let session = Session::new(
            &Config::default(),
            self.store.load().unwrap(),
            self.store.clone(),
            self.dir.path().join("sheets"),
        );
        Self { session, ..self }
    }

    pub(crate) const fn app(&self) -> &App {
        &self.session.app
    }

    pub(crate) const fn app_mut(&mut self) -> &mut App {
        &mut self.session.app
    }

    /// The library as the store holds it now.
    pub(crate) fn stored(&self) -> Library {
        self.store.load().unwrap()
    }

    /// One key without a modifier.
    pub(crate) fn press(&mut self, code: KeyCode) {
        self.key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    /// `Ctrl` and a letter.
    pub(crate) fn control(&mut self, character: char) {
        self.key(KeyEvent::new(
            KeyCode::Char(character),
            KeyModifiers::CONTROL,
        ));
    }

    pub(crate) fn key(&mut self, key: KeyEvent) {
        let flow = self.session.on_input(&Event::Key(key));
        assert!(flow.is_continue(), "no key of an edit test quits");
    }

    /// A command of the tab without arguments, as `:merge`.
    pub(crate) fn command(&mut self, command: Command) {
        self.session.tab_command(command, "");
    }

    /// Each character as one key. A tab is the Tab key.
    pub(crate) fn keys(&mut self, text: &str) {
        for character in text.chars() {
            let code = match character {
                '\t' => KeyCode::Tab,
                '\n' => KeyCode::Enter,
                _ => KeyCode::Char(character),
            };
            self.press(code);
        }
    }

    /// Selects the entry of the left pane and focuses the right pane.
    pub(crate) fn open(&mut self, selection: Selection) {
        self.app_mut().select(selection);
        self.app_mut().pane = Pane::Content;
    }

    /// Opens the list with `name` in the right pane.
    pub(crate) fn open_list(&mut self, name: &str) {
        let id = self.list(name).id;
        self.open(Selection::List(id));
    }

    /// Puts the cursor of the right pane on `line`.
    pub(crate) fn cursor_on(&mut self, line: ContentLine) {
        let index = self
            .app()
            .content_lines()
            .iter()
            .position(|other| *other == line)
            .unwrap_or_else(|| panic!("{line:?} is not a line"));
        self.app_mut().select_line(index);
    }

    /// The line under the cursor of the right pane.
    pub(crate) fn line(&self) -> Option<ContentLine> {
        self.app().content_line()
    }

    pub(crate) fn list(&self, name: &str) -> &List {
        list_named(&self.app().library, name)
    }

    pub(crate) fn item(&self, name: &str) -> &Item {
        item_named(&self.app().library, name)
    }

    pub(crate) fn closet_category(&self, name: &str) -> &ClosetCategory {
        closet_category_named(&self.app().library, name)
    }

    /// The category with `name` of the list with `list`.
    pub(crate) fn category(&self, list: &str, name: &str) -> &Category {
        category_named(self.list(list), name)
    }

    /// The row of the item with `item` in a category of a list.
    pub(crate) fn row(&self, list: &str, category: &str, item: &str) -> &Row {
        let item = self.item(item).id;
        self.category(list, category)
            .rows
            .iter()
            .find(|row| row.item == item)
            .unwrap()
    }

    /// Makes sure that the app holds the library of the store. Makes sure that every `position`
    /// in the store counts from 0 without a gap inside its parent.
    pub(crate) fn assert_dense(&self) {
        let stored = self.stored();
        assert_eq!(stored, self.app().library);
        let connection = rusqlite::Connection::open(self.dir.path().join("glisr.sqlite3")).unwrap();
        for (table, parent) in [
            ("closet_categories", None),
            ("items", Some("closet_category_id")),
            ("lists", None),
            ("categories", Some("list_id")),
            ("rows", Some("category_id")),
            ("list_links", Some("list_id")),
        ] {
            let sibling = parent.map_or_else(
                || "1 = 1".to_owned(),
                |column| format!("other.{column} = this.{column}"),
            );
            let gaps: i64 = connection
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM {table} AS this
                         WHERE this.position != (
                             SELECT COUNT(*) FROM {table} AS other
                             WHERE {sibling}
                               AND (other.position, other.id) < (this.position, this.id)
                         )"
                    ),
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(gaps, 0, "the positions of {table} have a gap");
        }
    }

    /// The error of the message row.
    pub(crate) fn error(&self) -> Option<&str> {
        self.app().status.error.as_deref()
    }

    /// The text of the open prompt.
    pub(crate) fn prompt_text(&self) -> Option<&str> {
        match &self.app().overlay {
            Some(Overlay::Prompt(prompt)) => Some(prompt.field.text()),
            _ => None,
        }
    }

    /// `true` while no dialog is open.
    pub(crate) fn closed(&self) -> bool {
        !matches!(
            self.app().overlay,
            Some(Overlay::Prompt(_) | Overlay::Picker(_) | Overlay::Form(_) | Overlay::Question(_))
        )
    }
}

pub(crate) fn list_named<'library>(library: &'library Library, name: &str) -> &'library List {
    library.lists.iter().find(|list| list.name == name).unwrap()
}

pub(crate) fn item_named<'library>(library: &'library Library, name: &str) -> &'library Item {
    library.items.iter().find(|item| item.name == name).unwrap()
}

pub(crate) fn closet_category_named<'library>(
    library: &'library Library,
    name: &str,
) -> &'library ClosetCategory {
    library
        .closet_categories
        .iter()
        .find(|category| category.name == name)
        .unwrap()
}

pub(crate) fn category_named<'list>(list: &'list List, name: &str) -> &'list Category {
    list.categories
        .iter()
        .find(|category| category.name == name)
        .unwrap()
}

/// Writes `library` into the empty `store` through the edits of the store.
fn seed(store: &Store, library: &Library) {
    let mut closet = std::collections::HashMap::new();
    for category in &library.closet_categories {
        closet.insert(
            category.id,
            store.add_closet_category(&category.name).unwrap(),
        );
    }
    let mut items = std::collections::HashMap::new();
    for item in &library.items {
        let draft = ItemDraft {
            name: item.name.clone(),
            description: item.description.clone(),
            weight: item.weight,
            closet_category: ClosetPlace::Existing(closet[&item.closet_category]),
        };
        let (id, _) = store.add_item_from(&draft, None).unwrap();
        items.insert(item.id, id);
    }
    for list in &library.lists {
        let id = store.add_list(&list.name).unwrap();
        store.describe_list(id, &list.description).unwrap();
        store.star_list(id, list.starred).unwrap();
        for category in &list.categories {
            let category_id = store.add_category(id, &category.name).unwrap();
            for row in &category.rows {
                let (_, row_id) = store
                    .add_row_in(&RowPlace::Category(category_id), items[&row.item])
                    .unwrap();
                store.set_qty(row_id, row.qty).unwrap();
                store.set_flags(row_id, row.flags).unwrap();
            }
        }
        for link in &list.links {
            store.add_link(id, &link.label, &link.url).unwrap();
        }
    }
}

#[test]
fn the_seeded_store_holds_the_fixture() {
    let fixture = Fixture::new();
    let stored = fixture.stored();
    assert_eq!(stored, fixture.app().library);
    assert_eq!(stored.items.len(), 8);
    assert_eq!(stored.lists.len(), 3);
    let ridge = list_named(&stored, "Bavarian Forest");
    assert_eq!(ridge.categories.len(), 3);
}
