//! The item form: the name, the description, the weight and the closet category of an item.
//! Tab and Shift-Tab move between the fields. Enter on the closet category opens the picker, and
//! its choice saves the form. Ctrl-S saves from every field. Esc closes the form.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tuilibr::text_field::{Edit as TextEdit, TextField, line_edit_for_key};

use crate::{
    model::{CategoryId, ClosetPlace, Grams, Item, ItemDraft, ItemId, ListId},
    tui::gear::app::{
        App, Command, Overlay,
        edit::{Edit, FALLBACK_CATEGORY, row_place},
        picker::{Pick, Picker, PickerKind, PickerStep},
    },
};

/// What the form saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FormPurpose {
    /// `a` in the closet: a new item.
    NewItem,
    /// The last choice of the item picker: a new item and its row in the list.
    NewRow {
        list: ListId,
        category: Option<CategoryId>,
    },
    /// `e`: the item with this id.
    Change(ItemId),
}

/// The four fields in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FormField {
    Name,
    Description,
    Weight,
    ClosetCategory,
}

impl FormField {
    pub(crate) const ALL: [Self; 4] = [
        Self::Name,
        Self::Description,
        Self::Weight,
        Self::ClosetCategory,
    ];

    /// The label in front of the field.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Description => "description",
            Self::Weight => "weight (g)",
            Self::ClosetCategory => "category",
        }
    }

    /// The field after this one for Tab, from the last back to the first.
    const fn next(self) -> Self {
        match self {
            Self::Name => Self::Description,
            Self::Description => Self::Weight,
            Self::Weight => Self::ClosetCategory,
            Self::ClosetCategory => Self::Name,
        }
    }

    /// The field before this one for Shift-Tab.
    const fn previous(self) -> Self {
        match self {
            Self::Name => Self::ClosetCategory,
            Self::Description => Self::Name,
            Self::Weight => Self::Description,
            Self::ClosetCategory => Self::Weight,
        }
    }
}

/// The open item form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemForm {
    pub(crate) purpose: FormPurpose,
    pub(crate) name: TextField,
    pub(crate) description: TextField,
    /// Digits only.
    pub(crate) weight: TextField,
    pub(crate) closet_category: ClosetPlace,
    /// The field with the focus.
    pub(crate) field: FormField,
    /// The picker of the closet category field, while it is open.
    pub(crate) picker: Option<Picker>,
}

impl ItemForm {
    /// An empty form with a closet category.
    pub(crate) fn new(purpose: FormPurpose, closet_category: ClosetPlace) -> Self {
        Self {
            purpose,
            name: TextField::default(),
            description: TextField::default(),
            weight: TextField::default(),
            closet_category,
            field: FormField::Name,
            picker: None,
        }
    }

    /// The form with `name` in the name field, for the new item of the item picker.
    pub(crate) fn named(mut self, name: &str) -> Self {
        self.name = TextField::from(name);
        self
    }

    /// The form of an item that exists.
    fn of_item(item: &Item) -> Self {
        Self {
            name: TextField::from(item.name.as_str()),
            description: TextField::from(item.description.as_str()),
            weight: TextField::from(item.weight.value().to_string().as_str()),
            ..Self::new(
                FormPurpose::Change(item.id),
                ClosetPlace::Existing(item.closet_category),
            )
        }
    }

    /// The title of the box.
    pub(crate) const fn title(&self) -> &'static str {
        match self.purpose {
            FormPurpose::NewItem | FormPurpose::NewRow { .. } => "New item",
            FormPurpose::Change(_) => "Edit item",
        }
    }

    /// The text field of `field`. The closet category has none.
    pub(crate) const fn text_field(&self, field: FormField) -> Option<&TextField> {
        match field {
            FormField::Name => Some(&self.name),
            FormField::Description => Some(&self.description),
            FormField::Weight => Some(&self.weight),
            FormField::ClosetCategory => None,
        }
    }

    /// The text field with the focus.
    pub(super) const fn focused_field(&mut self) -> Option<&mut TextField> {
        match self.field {
            FormField::Name => Some(&mut self.name),
            FormField::Description => Some(&mut self.description),
            FormField::Weight => Some(&mut self.weight),
            FormField::ClosetCategory => None,
        }
    }

    /// The fields after the check: a name and a weight are needed.
    fn draft(&self) -> Result<ItemDraft, &'static str> {
        let name = self.name.text().trim();
        if name.is_empty() {
            return Err("the name is empty");
        }
        let weight = self.weight.text();
        if weight.is_empty() {
            return Err("the weight is empty");
        }
        let weight = weight
            .parse::<u32>()
            .map_err(|_overflow| "the weight is too large")?;
        Ok(ItemDraft {
            name: name.to_owned(),
            description: self.description.text().trim().to_owned(),
            weight: Grams::new(weight),
            closet_category: self.closet_category.clone(),
        })
    }
}

/// The edit of a key in a text field. The weight takes digits only. glisr reads no paste, so
/// a key types one character at a time.
fn field_edit(field: FormField, key: &KeyEvent) -> Option<TextEdit> {
    let edit = line_edit_for_key(key)?;
    let allowed = match edit {
        TextEdit::Insert(character) => field != FormField::Weight || character.is_ascii_digit(),
        _ => true,
    };
    allowed.then_some(edit)
}

impl App {
    /// `a` in the closet. The item goes into the closet category of the cursor.
    pub(crate) fn open_new_item_form(&mut self, closet_category: Option<ClosetPlace>) {
        let place = closet_category.unwrap_or_else(|| self.closet_place(FALLBACK_CATEGORY));
        self.overlay = Some(Overlay::Form(ItemForm::new(FormPurpose::NewItem, place)));
    }

    /// `e` on an item or a row.
    pub(crate) fn open_item_form(&mut self, item: ItemId) {
        if let Some(item) = self.library.item(item) {
            self.overlay = Some(Overlay::Form(ItemForm::of_item(item)));
        }
    }

    /// The closet category of a new item from a list: an existing one with the name of the
    /// category of the cursor, else `Miscellaneous`. A list category names a place or a
    /// function, so it never becomes a new closet category.
    pub(crate) fn form_place(&self, category: Option<CategoryId>) -> ClosetPlace {
        category
            .and_then(|category| self.category_name(category))
            .map(|name| self.closet_place(name))
            .filter(|place| matches!(place, ClosetPlace::Existing(_)))
            .unwrap_or_else(|| self.closet_place(FALLBACK_CATEGORY))
    }

    /// The name of a category of the selected list.
    fn category_name(&self, id: CategoryId) -> Option<&str> {
        self.selected_list()?
            .categories
            .iter()
            .find(|category| category.id == id)
            .map(|category| category.name.as_str())
    }

    /// A key of the form, or of its picker while the picker is open.
    pub(super) fn form_key(&mut self, mut form: ItemForm, key: &KeyEvent) -> Option<Command> {
        if let Some(picker) = form.picker.take() {
            return self.form_picker_key(form, picker, key);
        }
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => return None,
            KeyCode::Char('s') if control => return self.save(form),
            KeyCode::Enter if form.field == FormField::ClosetCategory => {
                form.picker = Some(self.form_picker(&form));
            }
            KeyCode::Tab | KeyCode::Enter => form.field = form.field.next(),
            KeyCode::BackTab => form.field = form.field.previous(),
            _ => {
                let field = form.field;
                if let (Some(text), Some(edit)) = (form.focused_field(), field_edit(field, key)) {
                    text.edit_text(edit);
                }
            }
        }
        self.overlay = Some(Overlay::Form(form));
        None
    }

    /// The picker of the closet category field, with the cursor on the current choice.
    fn form_picker(&self, form: &ItemForm) -> Picker {
        let current = match form.closet_category {
            ClosetPlace::Existing(id) => Some(Pick::ClosetCategory(id)),
            ClosetPlace::New(_) => None,
        };
        self.picker_on(PickerKind::FormCategory, current.as_ref())
    }

    /// A key of the picker of the form. A choice sets the closet category and saves the form,
    /// because the closet category is the last field.
    fn form_picker_key(
        &mut self,
        mut form: ItemForm,
        picker: Picker,
        key: &KeyEvent,
    ) -> Option<Command> {
        match self.picker_step(picker, key) {
            PickerStep::Open(picker) => form.picker = Some(picker),
            PickerStep::Taken(_, Pick::ClosetCategory(id)) => {
                form.closet_category = ClosetPlace::Existing(id);
                return self.save(form);
            }
            PickerStep::Taken(_, Pick::NewClosetCategory(name)) => {
                form.closet_category = ClosetPlace::New(name);
                return self.save(form);
            }
            PickerStep::Taken(..) | PickerStep::Closed => {}
        }
        self.overlay = Some(Overlay::Form(form));
        None
    }

    /// Ctrl-S or a choice of the picker. An empty name or weight keeps the form open with an
    /// error in the message row.
    fn save(&mut self, form: ItemForm) -> Option<Command> {
        let draft = match form.draft() {
            Ok(draft) => draft,
            Err(error) => {
                self.status.error = Some(error.to_owned());
                self.overlay = Some(Overlay::Form(form));
                return None;
            }
        };
        let edit = match form.purpose {
            FormPurpose::NewItem => Edit::AddItem(draft, None),
            FormPurpose::NewRow { list, category } => {
                let list = self.library.list(list)?;
                let name = self.closet_place_name(&draft.closet_category);
                let place = row_place(list, category, &name);
                Edit::AddItem(draft, Some(place))
            }
            FormPurpose::Change(id) => Edit::UpdateItem(id, draft),
        };
        Some(Command::Edit(edit))
    }
}
