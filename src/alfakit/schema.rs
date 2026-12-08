//! What a resource declares: its form fields and table columns. Each one knows how to describe
//! itself in AlfaKit's schema contract (the JSON `@alfakit/react` renders) and how to read and
//! check its own value, so the handlers stay generic.

use serde_json::{Value, json};

/// The kind of value a field or column holds in the database.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Bool,
}

/// One form field.
#[derive(Clone, Debug)]
pub struct Field {
    pub name: &'static str,
    pub label: &'static str,
    pub required: bool,
    pub widget: Widget,
}

#[derive(Clone, Debug)]
pub enum Widget {
    TextInput { max_length: Option<usize> },
    Textarea,
    Select { options: Vec<(&'static str, &'static str)> },
    Toggle,
}

impl Field {
    pub fn text_input(name: &'static str, label: &'static str) -> Self {
        Self { name, label, required: false, widget: Widget::TextInput { max_length: None } }
    }

    pub fn textarea(name: &'static str, label: &'static str) -> Self {
        Self { name, label, required: false, widget: Widget::Textarea }
    }

    pub fn select(name: &'static str, label: &'static str, options: &[(&'static str, &'static str)]) -> Self {
        Self { name, label, required: false, widget: Widget::Select { options: options.to_vec() } }
    }

    pub fn toggle(name: &'static str, label: &'static str) -> Self {
        Self { name, label, required: false, widget: Widget::Toggle }
    }

    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn max_length(mut self, length: usize) -> Self {
        if let Widget::TextInput { max_length } = &mut self.widget {
            *max_length = Some(length);
        }
        self
    }

    pub fn kind(&self) -> Kind {
        match self.widget {
            Widget::Toggle => Kind::Bool,
            _ => Kind::Text,
        }
    }

    /// The field in the schema contract (`TextInput`, `Textarea`, `Select`, `Toggle`).
    pub fn to_schema(&self) -> Value {
        let mut schema = json!({
            "key": self.name,
            "name": self.name,
            "statePath": self.name,
            "label": self.label,
        });
        let object = schema.as_object_mut().expect("an object");

        match &self.widget {
            Widget::TextInput { max_length } => {
                object.insert("type".into(), json!("TextInput"));
                object.insert("inputType".into(), json!("text"));
                if let Some(length) = max_length {
                    object.insert("maxLength".into(), json!(length));
                }
            }
            Widget::Textarea => {
                object.insert("type".into(), json!("Textarea"));
            }
            Widget::Select { options } => {
                object.insert("type".into(), json!("Select"));
                object.insert(
                    "options".into(),
                    Value::Array(options.iter().map(|(value, label)| json!({ "value": value, "label": label })).collect()),
                );
                object.insert("selectablePlaceholder".into(), json!(true));
            }
            Widget::Toggle => {
                object.insert("type".into(), json!("Toggle"));
                object.insert("inline".into(), json!(true));
            }
        }

        if self.required {
            object.insert("required".into(), json!(true));
        }

        schema
    }

    /// The empty state of the field on a create form.
    pub fn default_state(&self) -> Value {
        match self.kind() {
            Kind::Bool => json!(false),
            Kind::Text => Value::Null,
        }
    }

    /// Reads the submitted value, checks it, and returns it as it is stored. The message is the
    /// first rule that fails, worded as Laravel words it.
    pub fn validate(&self, input: Option<&Value>) -> Result<Value, String> {
        let attribute = self.label.to_lowercase();

        match self.kind() {
            Kind::Bool => Ok(json!(matches!(input, Some(Value::Bool(true))))),
            Kind::Text => {
                let text = match input {
                    None | Some(Value::Null) => None,
                    Some(Value::String(text)) => Some(text.trim().to_owned()).filter(|text| !text.is_empty()),
                    Some(Value::Number(number)) => Some(number.to_string()),
                    Some(_) => return Err(format!("The {attribute} field must be a string.")),
                };

                let Some(text) = text else {
                    return if self.required {
                        Err(format!("The {attribute} field is required."))
                    } else {
                        Ok(Value::Null)
                    };
                };

                match &self.widget {
                    Widget::TextInput { max_length: Some(max) } if text.chars().count() > *max => {
                        Err(format!("The {attribute} field must not be greater than {max} characters."))
                    }
                    Widget::Select { options } if !options.iter().any(|(value, _)| *value == text) => {
                        Err(format!("The selected {attribute} is invalid."))
                    }
                    _ => Ok(json!(text)),
                }
            }
        }
    }
}

/// One table column.
#[derive(Clone, Debug)]
pub struct Column {
    pub name: &'static str,
    pub label: &'static str,
    pub sortable: bool,
    pub searchable: bool,
    pub kind: Kind,
}

impl Column {
    pub fn text(name: &'static str, label: &'static str) -> Self {
        Self { name, label, sortable: false, searchable: false, kind: Kind::Text }
    }

    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    pub fn to_schema(&self) -> Value {
        let mut schema = json!({ "type": "TextColumn", "name": self.name, "label": self.label });

        if self.sortable {
            schema["sortable"] = json!(true);
        }

        schema
    }
}
