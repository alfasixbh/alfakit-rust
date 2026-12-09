//! The formatting helpers against the PHP package's (`tests/fixtures/state/formatting.json`):
//! ICU numbers and money (en, de, fr, hi_IN), minor units, URL and HTML sanitising, CSS
//! colours, labels and Carbon formats. Locales not in the table (ar, ja, pt_BR), file sizes,
//! currency names and Markdown are not ported.

mod common;

use alfakit::format::{LocaleData, date, number};
use alfakit::html;
use alfakit::infolists::sanitize_css_color;
use common::cases;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde_json::{Value, json};

const NUMBERS: [f64; 5] = [0.0, 1234.5, -1234.5, 0.005, 1_234_567.891];

#[test]
fn formatting_matches_php() {
    let mut checked = 0;
    let mut failures = Vec::new();

    for (name, case) in cases("state/formatting.json") {
        let expected = &case["json"];
        let localized = ["en", "de", "fr", "hi_IN"].iter().find(|locale| name.ends_with(&format!("_{locale}")) && !name.contains("app_locale"));
        let actual: Option<Value> = if let Some(locale) = localized {
            let data = LocaleData::get(locale);
            let prefix = name.trim_end_matches(&format!("_{locale}"));

            match prefix {
                "number_format_default" => Some(json!(NUMBERS.map(|number| number::format_number(number, None, None, data)))),
                "number_format_precision_2" => Some(json!(NUMBERS.map(|number| number::format_number(number, Some(2), None, data)))),
                "number_format_max_precision_1" => Some(json!(NUMBERS.map(|number| number::format_number(number, None, Some(1), data)))),
                currency if currency.starts_with("currency_format_") => {
                    let code = &currency["currency_format_".len()..];
                    Some(json!(NUMBERS.map(|number| number::format_currency(number, code, None, data))))
                }
                _ => None,
            }
        } else {
            match name.as_str() {
                "currency_format_minor_units" => Some(json!([
                    number::format_currency(number::from_minor_units(123_456, "USD").parse().unwrap_or(0.0), "USD", None, LocaleData::get("en")),
                    number::format_currency(number::from_minor_units(123_456, "JPY").parse().unwrap_or(0.0), "JPY", None, LocaleData::get("en")),
                    number::format_currency(number::from_minor_units(123_456, "BHD").parse().unwrap_or(0.0), "BHD", None, LocaleData::get("en")),
                    number::format_currency(number::from_minor_units(-5, "USD").parse().unwrap_or(0.0), "USD", None, LocaleData::get("en")),
                    number::format_currency(number::from_minor_units(0, "USD").parse().unwrap_or(0.0), "USD", None, LocaleData::get("en")),
                ])),
                "currency_decimals" => Some(json!({
                    "USD": number::currency_decimals("USD"), "JPY": number::currency_decimals("JPY"), "BHD": number::currency_decimals("BHD"),
                    "KWD": number::currency_decimals("KWD"), "CLP": number::currency_decimals("CLP"), "ISK": number::currency_decimals("ISK"),
                    "XXX": number::currency_decimals("XXX"), "ZZZ": number::currency_decimals("ZZZ"),
                    "usd": number::currency_decimals(&number::normalize_currency("usd").unwrap_or_default()),
                })),
                "currency_from_minor_units" => {
                    let inputs: Vec<(i64, &str)> = vec![(123_456, "USD"), (5, "USD"), (-5, "USD"), (-123_456, "BHD"), (7, "BHD"), (1234, "JPY"), (0, "USD")];
                    Some(json!(inputs.iter().map(|(amount, currency)| number::from_minor_units(*amount, currency)).collect::<Vec<_>>()))
                }
                "url_sanitize" => {
                    let inputs = [
                        "https://e.com",
                        "http://e.com",
                        "/rel",
                        "rel/path",
                        "#frag",
                        "?q=1",
                        "mailto:a@b.c",
                        "tel:+1",
                        "ftp://e.com",
                        "javascript:alert(1)",
                        "JaVaScRiPt:x",
                        " java\tscript:x",
                        "\u{200b}javascript:x",
                        "javascript&colon;x",
                        "javascript&amp;colon;x",
                        "//e.com",
                        "/\\e.com",
                        "data:text/html,x",
                        "vbscript:x",
                        "",
                        "   ",
                        "a:b/c",
                        "https:",
                        "x?y:z",
                    ];
                    Some(json!(inputs.map(html::sanitize_url)))
                }
                "html_sanitize" => Some(json!([
                    html::sanitize(r#"<p onclick="x()">Hi <script>alert(1)</script><a href="javascript:alert(1)">j</a> <a href="https://e.com" target="_blank">e</a></p>"#),
                    html::sanitize(r#"<img src="https://e.com/a.png" onerror="x()"><img src="data:image/png;base64,AAAA"><iframe src="https://e.com"></iframe>"#),
                    html::sanitize(r#"<span style="color:red;background:url(x)">s</span><mark>m</mark><table><tr><td colspan="2">t</td></tr></table>"#),
                    html::sanitize(r#"<h1 class="x" id="y">h</h1><ul><li>a</li></ul><pre><code class="language-php">x</code></pre>"#),
                    html::sanitize(""),
                ])),
                "css_color_sanitize" => {
                    let inputs = json!([
                        "#abc",
                        "#abcd",
                        "#aabbcc",
                        "#aabbccdd",
                        "#abcde",
                        "rgb(1,2,3)",
                        "rgba(1, 2, 3, 0.5)",
                        "rgb(1 2 3 / 50%)",
                        "hsl(120deg 50% 50%)",
                        "hwb(1 2% 3%)",
                        "lab(50% 40 59.5)",
                        "oklch(0.7 0.1 none)",
                        "color(srgb 1 0 0)",
                        "red",
                        "transparent",
                        "currentColor",
                        "a",
                        "verylongcolornamethatexceeds",
                        "rgb(calc(1),2,3)",
                        "rgb(1,2,3);x",
                        "var(--a)",
                        12,
                        null,
                        " blue "
                    ]);
                    Some(json!(inputs.as_array().into_iter().flatten().map(sanitize_css_color).collect::<Vec<_>>()))
                }
                "labels_from_name" => {
                    let names = [
                        "name",
                        "first_name",
                        "firstName",
                        "author.name",
                        "author.title",
                        "category_id",
                        "author_uuid",
                        "userId",
                        "api_key",
                        "html_url",
                        "meta.seo_title",
                        "iban",
                        "is_vat_registered",
                        "created_at",
                        "kebab-case-name",
                        "a__b",
                        "_id",
                        "address.street.line_1",
                        "x.label",
                    ];
                    Some(json!(names.map(|name| alfakit::support::label_from_name(name, true))))
                }
                "labels_from_name_form_field" => Some(json!(["author.name", "meta.seo_title", "items.0.price"].map(|name| alfakit::support::label_from_name(name, false)))),
                "carbon_formats_used_by_entries" => {
                    let now: Timestamp = "2026-12-08T12:00:00Z".parse().unwrap_or(Timestamp::UNIX_EPOCH);
                    date::parse("2026-03-02 22:30:00", &TimeZone::UTC, now).map(|parsed| {
                        let shown = parsed.with_time_zone(TimeZone::get("Asia/Dubai").unwrap_or(TimeZone::UTC));
                        let mut expected = expected.clone();
                        expected["M j, Y"] = json!(date::php_format(&shown, "M j, Y"));
                        expected["M j, Y H:i"] = json!(date::php_format(&shown, "M j, Y H:i"));
                        expected["H:i"] = json!(date::php_format(&shown, "H:i"));
                        expected["L"] = json!(date::iso_format(&shown, "L"));
                        expected["LLL"] = json!(date::iso_format(&shown, "LLL"));
                        expected["LT"] = json!(date::iso_format(&shown, "LT"));
                        expected["diff"] = json!(date::diff_for_humans(&shown, now));
                        expected["string"] = json!(date::php_format(&shown, "Y-m-d H:i:s"));
                        expected
                    })
                }
                _ => None,
            }
        };

        let Some(actual) = actual else { continue };
        checked += 1;

        if &actual != expected {
            failures.push(format!("{name}:\n expected {expected}\n   actual {actual}"));
        }
    }

    assert!(checked >= 30, "only {checked} cases checked");
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
