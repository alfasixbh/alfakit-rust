//! What a locale changes in formatted numbers, money and dates. `en` is complete; `de`, `fr`,
//! `nl` and `hi_IN` have their number and money conventions (dates fall back to English).
//! Another locale is a new entry in [`LocaleData::get`].

/// A locale's number, money and date conventions.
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
    /// "and :count more" for limited lists.
    pub more: &'static str,
    /// The key column's default heading (`forms.key_value.key`).
    pub key_label: &'static str,
    /// The value column's default heading.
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
