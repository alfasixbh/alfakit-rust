//! Form state: a JSON object nested by state path (`author.name` lives at
//! `{"author": {"name": …}}`), and the `$get` / `$set` access `afterStateUpdated` callbacks get.

use serde_json::{Map, Value};

use crate::scope::Scope;

/// The value at a dotted path (`items.0.name`).
pub fn get_path<'a>(state: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let mut parts = path.split('.');
    let mut current = state.get(parts.next()?)?;

    for part in parts {
        current = match current {
            Value::Object(object) => object.get(part)?,
            Value::Array(items) => items.get(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }

    Some(current)
}

/// Sets the value at a dotted path, creating objects on the way (lists stay lists).
pub fn set_path(state: &mut Map<String, Value>, path: &str, value: Value) {
    set_path_in_lists(state, path, value);
}

/// Sets a value at a path inside any JSON value (lists are indexed by position).
pub fn set_in(target: &mut Value, path: &str, value: Value) {
    let mut current = target;

    for part in path.split('.') {
        current = match current {
            Value::Array(items) => match part.parse::<usize>().ok().filter(|index| *index < items.len()) {
                Some(index) => &mut items[index],
                None => return,
            },
            other => {
                if !other.is_object() {
                    *other = Value::Object(Map::new());
                }

                other.as_object_mut().expect("an object").entry(part.to_owned()).or_insert(Value::Null)
            }
        };
    }

    *current = value;
}

/// Removes the value at a dotted path.
pub fn forget_path(state: &mut Map<String, Value>, path: &str) {
    match path.rsplit_once('.') {
        None => {
            state.remove(path);
        }
        Some((parent, last)) => {
            let mut root = Value::Object(std::mem::take(state));

            if let Some(Value::Object(object)) = pointer_mut(&mut root, parent) {
                object.remove(last);
            }

            if let Value::Object(object) = root {
                *state = object;
            }
        }
    }
}

fn pointer_mut<'a>(value: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    let mut current = value;

    for part in path.split('.') {
        current = match current {
            Value::Object(object) => object.get_mut(part)?,
            Value::Array(items) => items.get_mut(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }

    Some(current)
}

/// What an `afterStateUpdated` callback works with: the field's new and old value, `$get` and
/// `$set` on the form state (paths relative to the field's container, like PHP's `Get`/`Set`),
/// and the scope (operation, record, user).
pub struct StateUpdate<'a> {
    /// The whole form state, changed in place by [`StateUpdate::set`].
    pub state: &'a mut Map<String, Value>,
    /// The scope the form was built for.
    pub scope: &'a Scope,
    /// The updated field's absolute state path.
    pub path: String,
    /// The value before the change (what the browser last received).
    pub old: Value,
    /// The path of the field's container (`""` at the top, `items.0` in a repeater item).
    pub container: String,
}

impl<'a> StateUpdate<'a> {
    /// Creates it with the defaults.
    pub fn new(state: &'a mut Map<String, Value>, scope: &'a Scope, path: impl Into<String>, old: Value) -> Self {
        let path = path.into();
        let container = path.rsplit_once('.').map(|(parent, _)| parent.to_owned()).unwrap_or_default();

        Self { state, scope, path, old, container }
    }

    fn absolute(&self, path: &str) -> String {
        if let Some(absolute) = path.strip_prefix('/') {
            return absolute.to_owned();
        }

        if self.container.is_empty() { path.to_owned() } else { format!("{}.{path}", self.container) }
    }

    /// The field's new value (`$state`).
    pub fn value(&self) -> Value {
        get_path(self.state, &self.path).cloned().unwrap_or(Value::Null)
    }

    /// `$get('slug')`: a value next to the field (`/` makes the path absolute).
    pub fn get(&self, path: &str) -> Value {
        get_path(self.state, &self.absolute(path)).cloned().unwrap_or(Value::Null)
    }

    /// `$set('slug', …)`: changes a value next to the field (`/` makes the path absolute).
    pub fn set(&mut self, path: &str, value: impl Into<Value>) {
        let path = self.absolute(path);

        set_path_in_lists(self.state, &path, value.into());
    }
}

/// Like [`set_path`], but keeps lists as lists (sets `items.0.name` inside a list).
pub fn set_path_in_lists(state: &mut Map<String, Value>, path: &str, value: Value) {
    let (first, rest) = path.split_once('.').map_or((path, None), |(first, rest)| (first, Some(rest)));

    match rest {
        None => {
            state.insert(first.to_owned(), value);
        }
        Some(rest) => {
            let entry = state.entry(first.to_owned()).or_insert_with(|| Value::Object(Map::new()));

            set_in(entry, rest, value);
        }
    }
}
