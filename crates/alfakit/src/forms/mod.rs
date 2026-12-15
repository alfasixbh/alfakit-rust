//! Forms: fields in a layout, filled from a record and saved back through a data source.
//!
//! Each field type mirrors one class of the PHP package's `Forms/Components` and sends the same
//! JSON (`tests/fixtures/forms`). The form state is a JSON object nested by state path.

mod affixes;
mod attachments;
pub(crate) mod base;
mod choices;
mod collections;
pub mod dates;
pub mod editors;
pub mod file_upload;
mod hidden;
mod icon_picker;
mod lucide;
pub mod options;
mod pickers;
mod repeater;
pub mod rules;
mod scalars;
mod select;
mod slider;
pub mod state;
mod text;
mod toggle;
mod translatable;

pub use affixes::Affixes;
pub use base::{ExtraRule, FieldBase, Flag, SlotItem, StateCallback, breakpoints, columns, label_from_name, number, unique_rule, unique_rule_name};
pub use choices::{CheckboxList, Radio, ToggleButtons};
pub use collections::{KeyValue, TagsInput};
pub use editors::{MarkdownEditor, RichEditor, ToolbarButtonGroup, ToolbarItem};
pub use file_upload::FileUpload;
pub use hidden::Hidden;
pub use icon_picker::IconPicker;
pub use options::{OptionEntry, Options, OptionsQuery, OptionsSearch};
pub use pickers::{DatePicker, DateTimePicker, TimePicker};
pub use repeater::{Block, Builder, ItemLabel, Repeater, TableColumn};
pub use scalars::{CodeEditor, ColorPicker, MoneyInput, OneTimeCodeInput, currency_decimals};
pub use select::Select;
pub use slider::{Flags, PipsMode, Slider};
pub use state::StateUpdate;
pub use text::{TextInput, Textarea};
pub use toggle::{Checkbox, Toggle};
pub use translatable::Translatable;

use serde_json::{Map, Value, json};

use crate::component::{self, Component, Field};
use crate::scope::Scope;
use crate::source::DataSource;

/// A form: its components and how many grid columns they share.
#[derive(Default)]
pub struct Form {
    pub components: Vec<Box<dyn Component>>,
    pub columns: Option<Value>,
}

impl Form {
    /// Creates it with the defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `schema` (schema).
    #[must_use]
    pub fn schema(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.components = components;
        self
    }

    /// `2`, or columns per breakpoint (`json!({"default": 1, "lg": 2})`).
    #[must_use]
    pub fn columns(mut self, columns: impl Into<Value>) -> Self {
        self.columns = Some(columns.into());
        self
    }

    /// The form's visible fields.
    pub fn fields(&self, scope: &Scope) -> Vec<&dyn Field> {
        component::fields(&self.components, scope)
    }

    /// The visible fields with their absolute state paths (`meta.seo` inside a layout
    /// component with `statePath('meta')`).
    pub fn fields_at(&self, scope: &Scope) -> Vec<(String, &dyn Field)> {
        component::fields_at(&self.components, scope)
    }

    /// The field whose state path is `path`, or that holds it (a repeater for `items.0.name`).
    pub fn field_at(&self, path: &str, scope: &Scope) -> Option<&dyn Field> {
        let fields = self.fields_at(scope);

        fields.iter().find(|(at, _)| at == path).or_else(|| fields.iter().filter(|(at, _)| path.starts_with(&format!("{at}."))).max_by_key(|(at, _)| at.len())).map(|(_, field)| *field)
    }

    /// Loads the options of relationship fields (`Select::relationship`) from the data source.
    pub async fn load_options(&self, source: &dyn DataSource, scope: &Scope) -> laravel::Result<()> {
        for field in component::fields(&self.components, scope) {
            let mut stack = vec![field];

            while let Some(field) = stack.pop() {
                if let Some(relation) = field.options_relationship() {
                    let options = source.options(relation, None, 1000).await?;
                    field.options_loaded(options);
                }

                stack.extend(field.nested_fields());
            }

            field.load(scope.clone()).await?;
        }

        Ok(())
    }

    /// The state of a new record: each field's default.
    pub fn default_state(&self, scope: &Scope) -> Map<String, Value> {
        let mut state = Map::new();

        for (path, field) in self.fields_at(scope) {
            state::set_path(&mut state, &path, field.default_state(scope));
        }

        state
    }

    /// The state of a record's form.
    pub fn state_of(&self, record: &crate::record::Record, scope: &Scope) -> Map<String, Value> {
        let mut state = Map::new();

        for (path, field) in self.fields_at(scope) {
            let value = match path.strip_suffix(field.state_path()).and_then(|prefix| prefix.strip_suffix('.')) {
                // Nested under a layout's `statePath()`: the field reads the attribute's object.
                Some(prefix) => field.hydrate_in(&nested_record(record, prefix), scope),
                None => field.hydrate_in(record, scope),
            };
            state::set_path(&mut state, &path, value);
        }

        state
    }

    /// The server's own state for the scope: the record's, or the defaults.
    pub fn server_state(&self, scope: &Scope) -> Map<String, Value> {
        match &scope.record {
            Some(record) => self.state_of(record, scope),
            None => self.default_state(scope),
        }
    }

    /// The state the browser sent, limited to the visible fields' paths, with read-only and
    /// disabled fields reset to the server's value.
    pub fn client_state(&self, data: &Map<String, Value>, scope: &Scope) -> Map<String, Value> {
        let server = self.server_state(scope);
        let mut state = Map::new();

        for (path, field) in self.fields_at(scope) {
            let value = if field.is_read_only(scope) || field.is_disabled(scope) { state::get_path(&server, &path) } else { state::get_path(data, &path) };

            state::set_path(&mut state, &path, value.cloned().unwrap_or(Value::Null));
        }

        state
    }

    /// The form block of a page (`FormBlock` in the schema contract).
    pub fn block(&self, scope: &Scope, operation: &str, state: Map<String, Value>, actions: Vec<Value>) -> Value {
        json!({
            "type": "Form",
            "key": "form",
            "component": "form",
            "operation": operation,
            "components": component::schemas(&self.components, scope),
            "state": state,
            "columns": base::columns(self.columns.clone()),
            "actions": actions,
        })
    }

    /// [`block`](Self::block) of a page whose form is a wizard (`wizard: true`): the renderers
    /// show its buttons on the wizard's last step only. See `Resource::has_wizard`.
    pub fn wizard_block(&self, scope: &Scope, operation: &str, state: Map<String, Value>, actions: Vec<Value>, wizard: bool) -> Value {
        let mut block = self.block(scope, operation, state, actions);

        if wizard {
            block["wizard"] = Value::Bool(true);
        }

        block
    }

    /// The payload of a refresh (`FormPayload`): components and state for the scope.
    pub fn payload(&self, scope: &Scope) -> Value {
        json!({
            "components": component::schemas(&self.components, scope),
            "state": self.visible_state(&scope.state, scope),
            "columns": base::columns(self.columns.clone()),
        })
    }

    /// The state without the values of hidden fields (they never reach the browser).
    pub fn visible_state(&self, state: &Map<String, Value>, scope: &Scope) -> Map<String, Value> {
        let mut visible = Map::new();

        for (path, _) in self.fields_at(scope) {
            state::set_path(&mut visible, &path, state::get_path(state, &path).cloned().unwrap_or(Value::Null));
        }

        visible
    }

    /// The validation rules of every visible, enabled field, keyed by state path.
    pub fn rules(&self, scope: &Scope) -> Vec<(String, crate::validation::FieldRules)> {
        self.fields_at(scope).into_iter().filter(|(_, field)| !field.is_disabled(scope)).map(|(path, field)| (path, field.rules(scope))).collect()
    }

    /// The values a save receives: each enabled field's dehydrated value, nested by path.
    pub fn dehydrated(&self, data: &Map<String, Value>, scope: &Scope) -> Map<String, Value> {
        let mut values = Map::new();

        for (path, field) in self.fields_at(scope) {
            if field.is_disabled(scope) {
                continue;
            }

            let value = state::get_path(data, &path).cloned().unwrap_or(Value::Null);

            if let Some(value) = field.dehydrate(value, scope) {
                state::set_path(&mut values, &path, value);
            }
        }

        values
    }

    /// Validates submitted data with every visible field's rules and returns what is saved.
    pub async fn validated(&self, data: &Map<String, Value>, scope: &Scope) -> laravel::Result<Result<Map<String, Value>, Map<String, Value>>> {
        let mut data = self.client_state(data, scope);

        if let Err(errors) = crate::validation::validate_in(&scope.translator, &data, self.rules(scope)).await? {
            return Ok(Err(errors));
        }

        // Editors' images are stored from the content as sent, before it is sanitised (which
        // drops `tmp:` sources).
        for (path, field) in self.fields_at(scope) {
            if field.is_disabled(scope) {
                continue;
            }

            if let Some(value) = state::get_path(&data, &path).cloned() {
                let stored = field.store_attachments(value, scope.clone()).await?;
                state::set_path(&mut data, &path, stored);
            }
        }

        let mut values = self.dehydrated(&data, scope);

        for (path, field) in self.fields_at(scope) {
            if let Some(value) = state::get_path(&values, &path).cloned() {
                match field.save(value, scope.clone()).await? {
                    Some(value) => state::set_path(&mut values, &path, value),
                    None => state::forget_path(&mut values, &path),
                }
            }
        }

        Ok(Ok(values))
    }
}

/// The object at `prefix` of a record (a JSON column may hold it as text) as a record of its
/// own, for fields nested under a layout component's `statePath()`.
fn nested_record(record: &crate::record::Record, prefix: &str) -> crate::record::Record {
    let attributes = match record.get(prefix) {
        Some(Value::Object(object)) => object.clone(),
        Some(Value::String(text)) => serde_json::from_str::<Map<String, Value>>(text).unwrap_or_default(),
        _ => Map::new(),
    };

    crate::record::Record::new(record.key.clone(), attributes)
}

/// Boxes a component for a schema list: `vec![boxed(TextInput::make("title")), …]`, or use
/// the [`schema!`](crate::schema) macro.
pub fn boxed(component: impl Component) -> Box<dyn Component> {
    Box::new(component)
}

/// `schema![TextInput::make("title"), Textarea::make("body")]`
#[macro_export]
macro_rules! schema {
    ($($component:expr),* $(,)?) => {
        vec![$(Box::new($component) as Box<dyn $crate::Component>),*]
    };
}
