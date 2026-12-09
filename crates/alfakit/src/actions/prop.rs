//! Settings that are a value, or computed per record (a table row's action) from the
//! [`ActionContext`].

use std::sync::Arc;

use super::ActionContext;

/// A setting: a value, or a callback on the action's context.
pub enum Prop<T> {
    /// A value.
    Value(T),
    /// Computed from the context.
    Using(Arc<dyn Fn(&ActionContext) -> T + Send + Sync>),
}

impl<T: Clone> Prop<T> {
    /// The value for a context.
    pub fn get(&self, context: &ActionContext) -> T {
        match self {
            Self::Value(value) => value.clone(),
            Self::Using(callback) => callback(context),
        }
    }
}

impl<T: Clone> Clone for Prop<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Value(value) => Self::Value(value.clone()),
            Self::Using(callback) => Self::Using(callback.clone()),
        }
    }
}

impl From<bool> for Prop<bool> {
    fn from(value: bool) -> Self {
        Self::Value(value)
    }
}

impl<F: Fn(&ActionContext) -> bool + Send + Sync + 'static> From<F> for Prop<bool> {
    fn from(callback: F) -> Self {
        Self::Using(Arc::new(callback))
    }
}

impl From<&str> for Prop<String> {
    fn from(value: &str) -> Self {
        Self::Value(value.to_owned())
    }
}

impl From<String> for Prop<String> {
    fn from(value: String) -> Self {
        Self::Value(value)
    }
}

impl<F: Fn(&ActionContext) -> String + Send + Sync + 'static> From<F> for Prop<String> {
    fn from(callback: F) -> Self {
        Self::Using(Arc::new(callback))
    }
}

impl From<&str> for Prop<Option<String>> {
    fn from(value: &str) -> Self {
        Self::Value(Some(value.to_owned()))
    }
}

impl From<String> for Prop<Option<String>> {
    fn from(value: String) -> Self {
        Self::Value(Some(value))
    }
}

impl From<Option<String>> for Prop<Option<String>> {
    fn from(value: Option<String>) -> Self {
        Self::Value(value)
    }
}

impl<F: Fn(&ActionContext) -> Option<String> + Send + Sync + 'static> From<F> for Prop<Option<String>> {
    fn from(callback: F) -> Self {
        Self::Using(Arc::new(callback))
    }
}
