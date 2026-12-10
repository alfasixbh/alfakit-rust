//! Laravel's validation messages in the languages AlfaKit ships, from Laravel Lang
//! (laravel-lang/lang, MIT: `lang/validation/LICENSE`), converted by `lang/generate.php`. PHP
//! AlfaKit's messages come from the app's `lang/<locale>/validation.php`, which Laravel Lang
//! publishes; these are the same lines, keyed as Laravel's file is (`required`, `max.string`).
//! English is Laravel Rust's own messages.
//!
//! Laravel Rust's validator renders a failure's message as it fails and has no message hook,
//! but a [`Rule`] can carry its own template ([`Rule::message`]), which Laravel Rust fills in
//! with the field's label (`:attribute`) and the rule's values (`:max`). So each rule that has
//! no message of its own gets the language's line for its Laravel name before validation runs.

use std::collections::HashMap;
use std::sync::OnceLock;

use laravel::validation::Rule;

use crate::i18n::Translator;

/// Laravel Lang's lines, as (language code, JSON) pairs. English has none: Laravel Rust's.
const FILES: &[(&str, &str)] = &[
    ("ar", include_str!("../../lang/validation/ar.json")),
    ("de", include_str!("../../lang/validation/de.json")),
    ("es", include_str!("../../lang/validation/es.json")),
    ("fa", include_str!("../../lang/validation/fa.json")),
    ("fr", include_str!("../../lang/validation/fr.json")),
    ("it", include_str!("../../lang/validation/it.json")),
    ("ja", include_str!("../../lang/validation/ja.json")),
    ("nl", include_str!("../../lang/validation/nl.json")),
    ("pt_BR", include_str!("../../lang/validation/pt_BR.json")),
    ("ru", include_str!("../../lang/validation/ru.json")),
    ("tr", include_str!("../../lang/validation/tr.json")),
    ("zh_CN", include_str!("../../lang/validation/zh_CN.json")),
];

type Lines = HashMap<String, String>;

fn bundles() -> &'static HashMap<&'static str, Lines> {
    static PARSED: OnceLock<HashMap<&'static str, Lines>> = OnceLock::new();

    PARSED.get_or_init(|| FILES.iter().map(|(code, json)| (*code, serde_json::from_str::<Lines>(json).unwrap_or_default())).collect())
}

/// A language's lines: an exact match (`pt_BR`), else its language (`ar` for `ar_SA`).
fn lines(locale: &str) -> Option<&'static Lines> {
    let all = bundles();

    all.get(locale).or_else(|| all.get(locale.split('_').next().unwrap_or(locale)))
}

/// What a size rule (`min`, `max`, `between`, `size`, `gt`…) measures, which picks its line
/// (`max.string`, `max.numeric`): Laravel's `getAttributeType()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ValueKind {
    /// Characters of text (the default).
    #[default]
    String,
    /// A number: the field has a `numeric`, `integer` or `decimal` rule.
    Numeric,
    /// Items: the field has an `array` or `list` rule.
    Array,
    /// Kilobytes of an upload.
    File,
}

impl ValueKind {
    /// The suffix of Laravel's size lines (`max.numeric`).
    pub fn key(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Numeric => "numeric",
            Self::Array => "array",
            Self::File => "file",
        }
    }

    /// The kind a field's rules make its value, by their Laravel names (`numeric`,
    /// `max:120`), as Laravel decides it: numeric rules first, then `array` and `list`.
    pub fn of<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        let mut kind = Self::String;

        for name in names {
            match name.split(':').next().unwrap_or(name) {
                "numeric" | "integer" | "decimal" => return Self::Numeric,
                "array" | "list" => kind = Self::Array,
                _ => {}
            }
        }

        kind
    }
}

impl Translator {
    /// Laravel's message template for a failed rule in this language (`حقل :attribute
    /// مطلوب.` for `required` in Arabic), the line for the value's kind first
    /// (`max.string`), as Laravel looks it up. `None` when the language has no line (English
    /// among them): Laravel Rust's English message stands.
    pub fn validation_message(&self, rule: &str, kind: ValueKind) -> Option<&'static str> {
        let lines = lines(self.locale())?;

        if rule.is_empty() {
            return None;
        }

        lines.get(&format!("{rule}.{}", kind.key())).or_else(|| lines.get(rule)).map(String::as_str)
    }

    /// Whether validation messages are translated into this language (not English).
    pub fn translates_validation(&self) -> bool {
        lines(self.locale()).is_some()
    }
}

/// The rule with the language's line for `name` (its Laravel name, such as `max` or `in`) as
/// its message, unless it has a message of its own or the language has no line. Without a
/// name, a Laravel Rust rule is named by its kind (its `Debug` text); AlfaKit's own rules have to
/// be named.
pub fn translate(translator: &Translator, rule: Rule, name: Option<&str>, kind: ValueKind) -> Rule {
    if !translator.translates_validation() {
        return rule;
    }

    let debug = format!("{rule:?}");

    if !debug.ends_with(", message: None }") {
        return rule;
    }

    let (name, kind) = match (name, rule_name(&debug)) {
        (Some(name), Some((_, fixed))) => (name.to_owned(), fixed.unwrap_or(kind)),
        (Some(name), None) => (name.to_owned(), kind),
        (None, Some((name, fixed))) => (name, fixed.unwrap_or(kind)),
        (None, None) => return rule,
    };

    match translator.validation_message(&name, kind) {
        Some(line) => rule.message(line),
        None => rule,
    }
}

/// Translates rules that have no Laravel names (built-in Laravel Rust rules), measuring
/// values of the kind their own names give.
pub fn translate_all(translator: &Translator, rules: Vec<Rule>) -> Vec<Rule> {
    if !translator.translates_validation() {
        return rules;
    }

    let names: Vec<String> = rules.iter().filter_map(|rule| rule_name(&format!("{rule:?}")).map(|(name, _)| name)).collect();
    let kind = ValueKind::of(names.iter().map(String::as_str));

    rules.into_iter().map(|rule| translate(translator, rule, None, kind)).collect()
}

/// The Laravel name of a Laravel Rust rule, read from its `Debug` text (`Rule { kind:
/// MaxLength(120), message: None }` is `max`), and the kind of value it always measures
/// (`min_value` is numeric). Laravel Rust's rule kinds are private; `Debug` is the only way
/// to tell them apart, and `tests::names_every_rule_alfakit_builds` pins it. `None` for
/// AlfaKit's own rules (`Custom`) and rules without a Laravel line.
pub(crate) fn rule_name(debug: &str) -> Option<(String, Option<ValueKind>)> {
    let mut rest = debug.strip_prefix("Rule { kind: ")?;

    loop {
        let variant: String = rest.chars().take_while(char::is_ascii_alphanumeric).collect();

        let named = |name: &str| Some((name.to_owned(), None));
        let sized = |name: &str, kind: ValueKind| Some((name.to_owned(), Some(kind)));

        return match variant.as_str() {
            // The rule a field's type implies (`uuid` for a `Uuid` field): the inner rule.
            "FromType" => {
                rest = rest.get(variant.len() + 1..)?;
                continue;
            }
            "Bail" | "Custom" | "Password" | "StrongPassword" | "AllowedKeys" | "RequiredKeys" | "AfterToday" | "TodayOrAfter" | "BeforeToday" | "TodayOrBefore" => None,
            "StringType" => named("string"),
            "MinLength" => named("min"),
            "MaxLength" => named("max"),
            "MinValue" => sized("min", ValueKind::Numeric),
            "MaxValue" => sized("max", ValueKind::Numeric),
            "Between" => sized("between", ValueKind::Numeric),
            "MinItems" => sized("min", ValueKind::Array),
            "MaxItems" => sized("max", ValueKind::Array),
            "MinKilobytes" => sized("min", ValueKind::File),
            "MaxKilobytes" => sized("max", ValueKind::File),
            "UrlSchemes" => named("url"),
            "OneOf" => named("in"),
            "NotOneOf" => named("not_in"),
            "DateTime" => named("date"),
            "DecimalBetween" => named("decimal"),
            "Database" => {
                let inner = rest.get(variant.len() + 1..)?;

                if inner.starts_with("Unique") {
                    named("unique")
                } else if inner.starts_with("Exists") {
                    named("exists")
                } else {
                    None
                }
            }
            "" => None,
            other => named(&snake(other)),
        };
    }
}

/// A template with `:attribute`, `:Attribute` and `:ATTRIBUTE` replaced, as Laravel fills them,
/// for messages AlfaKit writes itself.
pub fn fill_attribute(template: &str, attribute: &str) -> String {
    let mut chars = attribute.chars();
    let capital = chars.next().map(|first| first.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default();

    template.replace(":ATTRIBUTE", &attribute.to_uppercase()).replace(":Attribute", &capital).replace(":attribute", attribute)
}

/// `MacAddress` → `mac_address`, `Ipv4` → `ipv4`.
fn snake(variant: &str) -> String {
    let mut out = String::with_capacity(variant.len() + 4);

    for (index, character) in variant.chars().enumerate() {
        if character.is_ascii_uppercase() {
            if index > 0 {
                out.push('_');
            }
            out.push(character.to_ascii_lowercase());
        } else {
            out.push(character);
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(rule: &Rule) -> Option<String> {
        rule_name(&format!("{rule:?}")).map(|(name, _)| name)
    }

    /// Every Laravel Rust rule AlfaKit builds or its docs show, named as Laravel names it. A
    /// Laravel Rust release that changes `Rule`'s `Debug` fails here.
    #[test]
    fn names_every_rule_alfakit_builds() {
        let cases: Vec<(Rule, &str)> = vec![
            (Rule::required(), "required"),
            (Rule::string(), "string"),
            (Rule::email(), "email"),
            (Rule::max_length(5), "max"),
            (Rule::min_length(5), "min"),
            (Rule::max_value(5), "max"),
            (Rule::min_value(5), "min"),
            (Rule::max_items(5), "max"),
            (Rule::min_items(5), "min"),
            (Rule::between(1, 5), "between"),
            (Rule::one_of(["a"]), "in"),
            (Rule::not_one_of(["a"]), "not_in"),
            (Rule::confirmed(), "confirmed"),
            (Rule::accepted(), "accepted"),
            (Rule::declined(), "declined"),
            (Rule::digits(4), "digits"),
            (Rule::decimal_between(0, 2), "decimal"),
            (Rule::hex_color(), "hex_color"),
            (Rule::url(["https"]), "url"),
            (Rule::regex("^a$").unwrap(), "regex"),
            (Rule::alpha_dash(), "alpha_dash"),
            (Rule::mac_address(), "mac_address"),
            (Rule::ipv4(), "ipv4"),
            (Rule::uuid(None), "uuid"),
            (Rule::date(), "date"),
            (Rule::after_or_equal("start"), "after_or_equal"),
            (Rule::required_with(["a"]), "required_with"),
        ];

        for (rule, expected) in cases {
            assert_eq!(name(&rule).as_deref(), Some(expected), "{rule:?}");
        }

        assert_eq!(name(&Rule::bail()), None);
        assert_eq!(name(&Rule::custom(crate::forms::rules::Numeric)), None);
        assert_eq!(rule_name(&format!("{:?}", Rule::max_items(3))).and_then(|(_, kind)| kind), Some(ValueKind::Array));
        assert_eq!(rule_name(&format!("{:?}", Rule::max_value(3))).and_then(|(_, kind)| kind), Some(ValueKind::Numeric));
    }

    #[test]
    fn a_rule_with_its_own_message_keeps_it() {
        let ar = Translator::new("ar");
        let rule = translate(&ar, Rule::required().message("Fill in :attribute."), None, ValueKind::String);

        assert!(format!("{rule:?}").contains("Fill in :attribute."));
    }

    #[test]
    fn kinds_follow_laravel() {
        assert_eq!(ValueKind::of(["string", "max:5"]), ValueKind::String);
        assert_eq!(ValueKind::of(["array", "max:5"]), ValueKind::Array);
        assert_eq!(ValueKind::of(["integer", "max:5"]), ValueKind::Numeric);
        assert_eq!(ValueKind::of(["numeric", "array"]), ValueKind::Numeric);
        assert_eq!(ValueKind::of(["decimal:0,2"]), ValueKind::Numeric);
    }

    #[test]
    fn snake_names() {
        assert_eq!(snake("MacAddress"), "mac_address");
        assert_eq!(snake("Ipv4"), "ipv4");
        assert_eq!(snake("Base64"), "base64");
        assert_eq!(snake("RequiredWithoutAll"), "required_without_all");
    }
}
