//! What a locale changes in formatted numbers and money. `en` is complete; `de`, `fr`, `nl` and
//! `hi_IN` have their number and money conventions (other locales use English ones). Another
//! locale is a new entry in [`LocaleData::get`]. Dates are [`crate::format::date`]'s (every
//! language AlfaKit ships) and words are the translator's ([`crate::i18n`]).

/// A locale's number and money conventions.
pub struct LocaleData {
    /// The locale code.
    pub name: &'static str,
    /// The decimal separator.
    pub decimal: &'static str,
    /// The thousands separator.
    pub group: &'static str,
    /// The minus sign.
    pub minus: &'static str,
    /// Groups of 2 after the first 3 (`12,34,567`).
    pub indian_grouping: bool,
    /// The currency after the number (`1.234,50 €`).
    pub currency_suffix: bool,
    /// A no-break space between a leading symbol and the number (`€ 1.234,50`).
    pub currency_space: bool,
    /// Currency symbols that differ from the code.
    pub symbols: &'static [(&'static str, &'static str)],
    /// "and :count more" for limited lists, in English or German as in 0.2.0.
    #[deprecated(since = "0.2.1", note = "AlfaKit translates it with the request's translator (`tables.list.more`); this field is no longer read")]
    pub more: &'static str,
    /// The key column's default heading, as in 0.2.0.
    #[deprecated(since = "0.2.1", note = "AlfaKit translates it with the request's translator (`forms.key_value.key`); this field is no longer read")]
    pub key_label: &'static str,
    /// The value column's default heading, as in 0.2.0.
    #[deprecated(since = "0.2.1", note = "AlfaKit translates it with the request's translator (`forms.key_value.value`); this field is no longer read")]
    pub value_label: &'static str,
}

const EN_SYMBOLS: &[(&str, &str)] = &[
    ("USD", "$"),
    ("EUR", "€"),
    ("GBP", "£"),
    ("JPY", "¥"),
    ("INR", "₹"),
    ("CNY", "CN¥"),
    ("CAD", "CA$"),
    ("AUD", "A$"),
    ("ILS", "₪"),
    ("KRW", "₩"),
    ("MXN", "MX$"),
    ("NZD", "NZ$"),
    ("BRL", "R$"),
    ("HKD", "HK$"),
    ("TWD", "NT$"),
    ("VND", "₫"),
    ("XAF", "FCFA"),
    ("XOF", "F\u{202f}CFA"),
    ("PHP", "₱"),
];

#[allow(deprecated)] // The 0.2.0 fields stay filled for code that reads them.
const EN: LocaleData = LocaleData {
    name: "en",
    decimal: ".",
    group: ",",
    minus: "-",
    indian_grouping: false,
    currency_suffix: false,
    currency_space: false,
    symbols: EN_SYMBOLS,
    more: "and :count more",
    key_label: "Key",
    value_label: "Value",
};

#[allow(deprecated)] // The 0.2.0 fields stay filled for code that reads them.
const DE: LocaleData = LocaleData {
    name: "de",
    decimal: ",",
    group: ".",
    minus: "-",
    indian_grouping: false,
    currency_suffix: true,
    currency_space: true,
    symbols: &[("USD", "$"), ("EUR", "€"), ("GBP", "£"), ("JPY", "¥"), ("INR", "₹")],
    more: "und :count weitere",
    key_label: "Schlüssel",
    value_label: "Wert",
};

#[allow(deprecated)] // The 0.2.0 fields stay filled for code that reads them.
const FR: LocaleData = LocaleData {
    name: "fr",
    decimal: ",",
    group: "\u{202f}",
    minus: "-",
    indian_grouping: false,
    currency_suffix: true,
    currency_space: true,
    symbols: &[("USD", "$US"), ("EUR", "€"), ("GBP", "£GB"), ("INR", "₹")],
    more: "and :count more",
    key_label: "Key",
    value_label: "Value",
};

#[allow(deprecated)] // The 0.2.0 fields stay filled for code that reads them.
const NL: LocaleData = LocaleData {
    name: "nl",
    decimal: ",",
    group: ".",
    minus: "-",
    indian_grouping: false,
    currency_suffix: false,
    currency_space: true,
    symbols: &[("USD", "US$"), ("EUR", "€"), ("GBP", "£"), ("JPY", "JP¥"), ("INR", "₹")],
    more: "and :count more",
    key_label: "Key",
    value_label: "Value",
};

#[allow(deprecated)] // The 0.2.0 fields stay filled for code that reads them.
const HI_IN: LocaleData = LocaleData {
    name: "hi_IN",
    decimal: ".",
    group: ",",
    minus: "-",
    indian_grouping: true,
    currency_suffix: false,
    currency_space: false,
    symbols: &[("USD", "$"), ("EUR", "€"), ("GBP", "£"), ("JPY", "JP¥"), ("INR", "₹")],
    more: "and :count more",
    key_label: "Key",
    value_label: "Value",
};

impl LocaleData {
    /// The data of a locale (`de`, `de_DE`, `de-AT` → `de`); English when it is not known.
    pub fn get(locale: &str) -> &'static Self {
        let normalized = locale.replace('-', "_");
        let language = normalized.split('_').next().unwrap_or_default().to_lowercase();

        match (language.as_str(), normalized.as_str()) {
            (_, "hi_IN") | ("hi", _) => &HI_IN,
            ("de", _) => &DE,
            ("fr", _) => &FR,
            ("nl", _) => &NL,
            _ => &EN,
        }
    }

    /// The currency's symbol in this locale, or its code.
    pub fn currency_symbol(&self, currency: &str) -> String {
        self.symbols.iter().find(|(code, _)| *code == currency).map_or_else(|| currency.to_owned(), |(_, symbol)| (*symbol).to_owned())
    }
}
