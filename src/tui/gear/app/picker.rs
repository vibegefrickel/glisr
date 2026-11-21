//! The picker over the right pane: a filter line and the choices that match it. The item picker
//! of a list, the category picker of a row and the closet category pickers of the closet and of
//! the item form use it.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tuilibr::text_field::{TextField, line_edit_for_key};

use crate::{
    model::{CategoryId, ClosetCategoryId, ClosetPlace, ItemId, ListId, ListKind, RowId},
    tui::gear::{
        app::{
            App, Command, Overlay,
            edit::{Edit, row_place},
            form::{FormPurpose, ItemForm},
        },
        format::kind_glyph,
    },
};

/// The picker shows at most this many choices. The filter narrows a longer list.
pub(crate) const PICKER_ROWS: usize = 10;

/// What the picker picks, and what the choice then does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickerKind {
    /// `a` in a list: an item of the closet, or a new item, as a row of the list.
    AddRow {
        list: ListId,
        category: Option<CategoryId>,
    },
    /// `c` on a row: another category of the list.
    MoveRow {
        list: ListId,
        category: CategoryId,
        row: RowId,
    },
    /// `c` on an item of the closet: another closet category.
    MoveItem(ItemId),
    /// `c` on a closet category heading: the closet category that takes its items.
    MergeClosetCategory(ClosetCategoryId),
    /// `M` on an item: the item that takes its rows.
    MergeItem(ItemId),
    /// The closet category field of the item form, with a new closet category as the last
    /// choice.
    FormCategory,
    /// `i` on a list: the kind of the list.
    Kind(ListId),
}

/// One choice of the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pick {
    Item(ItemId),
    /// The last choice of the item picker: a new item with the typed name.
    NewItem(String),
    Category(CategoryId),
    ClosetCategory(ClosetCategoryId),
    /// The last choice of the form picker: a new closet category with the typed name.
    NewClosetCategory(String),
    Kind(ListKind),
}

/// A choice with its texts for the draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PickerChoice {
    pub(crate) label: String,
    /// The weight of an item, at the right edge. Empty for the other choices.
    pub(crate) detail: String,
    pub(crate) pick: Pick,
}

/// The open picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picker {
    pub(crate) kind: PickerKind,
    pub(crate) filter: TextField,
    /// The index of the selected choice.
    pub(crate) cursor: usize,
}

impl Picker {
    pub(crate) fn new(kind: PickerKind) -> Self {
        Self {
            kind,
            filter: TextField::default(),
            cursor: 0,
        }
    }

    /// The title of the box.
    pub(crate) const fn title(&self) -> &'static str {
        match self.kind {
            PickerKind::AddRow { .. } => "Add an item",
            PickerKind::MoveRow { .. } => "Move the row to",
            PickerKind::MoveItem(_) => "Move the item to",
            PickerKind::MergeClosetCategory(_) => "Merge the category into",
            PickerKind::MergeItem(_) => "Merge the item into",
            PickerKind::FormCategory => "Closet category",
            PickerKind::Kind(_) => "List kind",
        }
    }

    /// The first choice on the screen when `rows` choices fit, so that the cursor stays in the
    /// rows of the box. A short pane gives the box fewer than `PICKER_ROWS` rows.
    pub(crate) const fn scroll(&self, rows: usize) -> usize {
        self.cursor.saturating_sub(rows.saturating_sub(1))
    }
}

impl App {
    /// Opens a picker. The cursor starts on `selected` when it is one of the choices.
    pub(crate) fn open_picker(&mut self, kind: PickerKind, selected: Option<&Pick>) {
        self.overlay = Some(Overlay::Picker(self.picker_on(kind, selected)));
    }

    /// A new picker with the cursor on `selected`, else on the first choice.
    pub(super) fn picker_on(&self, kind: PickerKind, selected: Option<&Pick>) -> Picker {
        let mut picker = Picker::new(kind);
        picker.cursor = selected
            .and_then(|pick| {
                self.picker_choices(&picker)
                    .iter()
                    .position(|choice| choice.pick == *pick)
            })
            .unwrap_or(0);
        picker
    }

    /// The choices that match the filter of `picker`, without regard to case.
    pub(crate) fn picker_choices(&self, picker: &Picker) -> Vec<PickerChoice> {
        let filter = picker.filter.text().trim().to_lowercase();
        let matches = |text: &str| text.to_lowercase().contains(&filter);
        let mut choices: Vec<PickerChoice> = match picker.kind {
            PickerKind::AddRow { .. } | PickerKind::MergeItem(_) => self
                .library
                .items
                .iter()
                .filter(|item| PickerKind::MergeItem(item.id) != picker.kind)
                .filter(|item| matches(&item.name) || matches(&item.description))
                .map(|item| PickerChoice {
                    label: item.name.clone(),
                    detail: item.weight.to_string(),
                    pick: Pick::Item(item.id),
                })
                .collect(),
            PickerKind::MoveRow { list, .. } => self
                .library
                .list(list)
                .into_iter()
                .flat_map(|list| &list.categories)
                .filter(|category| matches(&category.name))
                .map(|category| plain(&category.name, Pick::Category(category.id)))
                .collect(),
            PickerKind::MoveItem(_)
            | PickerKind::MergeClosetCategory(_)
            | PickerKind::FormCategory => self
                .library
                .closet_categories
                .iter()
                .filter(|category| PickerKind::MergeClosetCategory(category.id) != picker.kind)
                .filter(|category| matches(&category.name))
                .map(|category| plain(&category.name, Pick::ClosetCategory(category.id)))
                .collect(),
            PickerKind::Kind(_) => ListKind::ALL
                .into_iter()
                .filter(|kind| matches(kind.name()))
                .map(|kind| plain(&kind_label(kind), Pick::Kind(kind)))
                .collect(),
        };
        choices.extend(self.new_choice(picker));
        choices
    }

    /// The last choice of the item picker and of the form picker: a new item or a new closet
    /// category with the typed name. A closet category with the same name exists already, so
    /// the form picker offers none then.
    fn new_choice(&self, picker: &Picker) -> Option<PickerChoice> {
        let name = picker.filter.text().trim();
        if name.is_empty() {
            return None;
        }
        match picker.kind {
            PickerKind::AddRow { .. } => Some(plain(
                &format!("New item \"{name}\""),
                Pick::NewItem(name.to_owned()),
            )),
            PickerKind::FormCategory => match self.closet_place(name) {
                ClosetPlace::Existing(_) => None,
                ClosetPlace::New(name) => Some(plain(
                    &format!("New closet category \"{name}\""),
                    Pick::NewClosetCategory(name),
                )),
            },
            PickerKind::MoveRow { .. }
            | PickerKind::MoveItem(_)
            | PickerKind::MergeClosetCategory(_)
            | PickerKind::MergeItem(_)
            | PickerKind::Kind(_) => None,
        }
    }

    /// `↓` `↑` move, Enter takes, Esc closes, and the other keys edit the filter.
    pub(super) fn picker_key(&mut self, picker: Picker, key: &KeyEvent) -> Option<Command> {
        match self.picker_step(picker, key) {
            PickerStep::Open(picker) => {
                self.overlay = Some(Overlay::Picker(picker));
                None
            }
            PickerStep::Taken(kind, pick) => self.take(kind, pick),
            PickerStep::Closed => None,
        }
    }

    /// What `key` does to the picker. The item form uses it for its own picker. Every letter
    /// goes into the filter, so a name with `j` or `k` can be typed. `Ctrl-j` `Ctrl-k` and
    /// `Ctrl-n` `Ctrl-p` move as `↓` `↑`, as in fzf.
    pub(super) fn picker_step(&self, mut picker: Picker, key: &KeyEvent) -> PickerStep {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => return PickerStep::Closed,
            KeyCode::Enter => {
                let choice = self.picker_choices(&picker).into_iter().nth(picker.cursor);
                return choice.map_or(PickerStep::Closed, |choice| {
                    PickerStep::Taken(picker.kind, choice.pick)
                });
            }
            KeyCode::Char('j' | 'n') if control => picker.cursor = self.next_choice(&picker),
            KeyCode::Down => picker.cursor = self.next_choice(&picker),
            KeyCode::Char('k' | 'p') if control => picker.cursor = picker.cursor.saturating_sub(1),
            KeyCode::Up => picker.cursor = picker.cursor.saturating_sub(1),
            _ => {
                if line_edit_for_key(key).is_some_and(|edit| picker.filter.edit_text(edit)) {
                    picker.cursor = 0;
                }
            }
        }
        PickerStep::Open(picker)
    }

    /// The index after the cursor of `picker`. The last choice keeps the cursor.
    fn next_choice(&self, picker: &Picker) -> usize {
        let last = self.picker_choices(picker).len().saturating_sub(1);
        (picker.cursor + 1).min(last)
    }

    /// The edit or the form of a taken choice.
    fn take(&mut self, kind: PickerKind, pick: Pick) -> Option<Command> {
        let edit = match (kind, pick) {
            (PickerKind::AddRow { list, category }, Pick::Item(item)) => {
                let list = self.library.list(list)?;
                let closet = self.library.item(item)?.closet_category;
                let name = self.closet_place_name(&ClosetPlace::Existing(closet));
                Edit::AddRow(row_place(list, category, &name), item)
            }
            (PickerKind::AddRow { list, category }, Pick::NewItem(name)) => {
                let closet_category = self.form_place(category);
                let form = ItemForm::new(FormPurpose::NewRow { list, category }, closet_category)
                    .named(&name);
                self.overlay = Some(Overlay::Form(form));
                return None;
            }
            (PickerKind::MoveRow { category, row, .. }, Pick::Category(to)) if to != category => {
                Edit::MoveRow(row, to)
            }
            (PickerKind::MoveItem(item), Pick::ClosetCategory(to)) => Edit::MoveItem(item, to),
            (PickerKind::MergeClosetCategory(from), Pick::ClosetCategory(into)) => {
                Edit::MergeClosetCategory(from, into)
            }
            (PickerKind::MergeItem(from), Pick::Item(into)) => Edit::MergeItem(from, into),
            (PickerKind::Kind(list), Pick::Kind(kind)) => Edit::SetListKind(list, kind),
            _ => return None,
        };
        Some(Command::Edit(edit))
    }
}

/// What a key does to the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PickerStep {
    /// The picker stays open, with a new cursor or filter.
    Open(Picker),
    /// Enter took a choice.
    Taken(PickerKind, Pick),
    /// Esc, or Enter without a choice.
    Closed,
}

/// A choice without a detail.
fn plain(label: &str, pick: Pick) -> PickerChoice {
    PickerChoice {
        label: label.to_owned(),
        detail: String::new(),
        pick,
    }
}

/// The glyph of a kind in its slot of 2 cells, then the name.
fn kind_label(kind: ListKind) -> String {
    format!("{} {}", kind_glyph(kind), kind.name())
}
