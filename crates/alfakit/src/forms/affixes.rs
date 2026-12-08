//! Text or icons before and after an input (`prefix`, `suffix`, `prefixIcon`, …), shared by
//! the text-like fields (the PHP package's `HasAffixes`).

use serde_json::{Map, Value, json};

/// A field's affixes.
#[derive(Clone, Default)]
pub struct Affixes {
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    pub prefix_icon: Option<String>,
    pub suffix_icon: Option<String>,
    pub prefix_icon_color: Option<String>,
    pub suffix_icon_color: Option<String>,
}

impl Affixes {
    /// The affix keys, in PHP's order (`null`s are dropped by `FieldBase::to_schema`).
    pub fn extend(&self, props: &mut Map<String, Value>) {
        props.insert("prefix".into(), json!(self.prefix));
        props.insert("suffix".into(), json!(self.suffix));
        props.insert("prefixIcon".into(), json!(self.prefix_icon.as_deref().map(crate::icons::resolve)));
        props.insert("suffixIcon".into(), json!(self.suffix_icon.as_deref().map(crate::icons::resolve)));
        props.insert("prefixIconColor".into(), json!(self.prefix_icon_color));
        props.insert("suffixIconColor".into(), json!(self.suffix_icon_color));
    }
}

/// `prefix()`, `suffix()`, `prefix_icon()`… on a struct with an `affixes: Affixes`.
#[macro_export]
macro_rules! affix_methods {
    ($type:ty) => {
        impl $type {
            /// Text before the input.
            #[must_use]
            pub fn prefix(mut self, text: impl Into<String>) -> Self {
                self.affixes.prefix = Some(text.into());
                self
            }

            /// Text after the input.
            #[must_use]
            pub fn suffix(mut self, text: impl Into<String>) -> Self {
                self.affixes.suffix = Some(text.into());
                self
            }

            /// An icon before the input (Lucide or `heroicon-o-*` name).
            #[must_use]
            pub fn prefix_icon(mut self, icon: impl Into<String>) -> Self {
                self.affixes.prefix_icon = Some(icon.into());
                self
            }

            /// An icon after the input.
            #[must_use]
            pub fn suffix_icon(mut self, icon: impl Into<String>) -> Self {
                self.affixes.suffix_icon = Some(icon.into());
                self
            }

            /// Sets `prefix_icon_color` (prefix icon color).
            #[must_use]
            pub fn prefix_icon_color(mut self, color: impl Into<String>) -> Self {
                self.affixes.prefix_icon_color = Some(color.into());
                self
            }

            /// Sets `suffix_icon_color` (suffix icon color).
            #[must_use]
            pub fn suffix_icon_color(mut self, color: impl Into<String>) -> Self {
                self.affixes.suffix_icon_color = Some(color.into());
                self
            }
        }
    };
}
