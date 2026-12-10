//! Infolist entries against the PHP package's golden JSON (`tests/fixtures/infolists`). Every
//! case is either built here or listed in `SKIPPED` with the reason.
#![recursion_limit = "256"]

mod common;

use std::collections::BTreeMap;

use alfakit::actions::Action;
use alfakit::component::{self, Component};
use alfakit::format::Formatting;
use alfakit::html::HtmlString;
use alfakit::i18n::Translator;
use alfakit::infolists::*;
use alfakit::{Operation, Record, Scope, schema};
use common::{assert_schema, cases, scope};
use serde_json::{Value, json};

type Build = fn() -> (Scope, Vec<Box<dyn Component>>);

/// Order 1 of the infolist fixtures (`generate.php` seed) as a data source loads it: stored
/// values (no Eloquent casts) and the relationships the entries use.
fn order() -> Record {
    let Value::Object(attributes) = json!({
        "id": 1,
        "customer_id": 1,
        "category_id": 1,
        "number": "ORD-0001",
        "title": "The quick brown fox jumps over the lazy dog",
        "notes": "**Bold** note with <script>alert(1)</script> and <a href=\"javascript:alert(1)\" onclick=\"x()\">link</a>\n\n- one\n- two",
        "status": "review",
        "priority": 3,
        "size": "ExtraLarge",
        "is_paid": true,
        "total_cents": 123456,
        "amount": "1234.50",
        "currency": "EUR",
        "ratio": 0.4567,
        "ordered_on": "2026-03-01",
        "shipped_at": "2026-03-02 22:30:00",
        "paid_at": "2026-12-08 11:15:00",
        "cutoff": "17:45:00",
        "meta": { "color": "red", "size": "XL", "nested": { "a": 1 } },
        "tags_list": ["alpha", "beta", "gamma", "delta", "epsilon"],
        "images": ["orders/a.png", "orders/b.jpg", "https://cdn.example.com/c.webp"],
        "options": { "gift": true, "wrap": "blue" },
        "payload": { "id": 7, "path": "/a/b", "name": "Zoë", "list": [1, 2.5, null] },
        "color": "#ff8800",
        "website": "https://example.com/a?b=1",
        "secret": "do-not-leak",
        "created_at": "2026-12-08 12:00:00",
        "updated_at": "2026-12-08 12:00:00",
        "customer": { "id": 1, "name": "Ada Lovelace", "profile": { "bio": "Analyst", "twitter": "@ada" } },
        "category": { "id": 1, "name": "Books" },
        "tags": [{ "id": 1, "name": "php", "color": "info" }, { "id": 2, "name": "rust", "color": "gray" }, { "id": 3, "name": "go", "color": "gray" }],
        "items": [
            { "id": 1, "order_id": 1, "name": "Book", "price_cents": 1999, "qty": 2, "sort": 1, "order": { "number": "ORD-0001" } },
            { "id": 2, "order_id": 1, "name": "Pen", "price_cents": 250, "qty": 10, "sort": 2, "order": { "number": "ORD-0001" } },
        ],
    }) else {
        unreachable!()
    };

    Record::new(json!(1), attributes)
}

/// Order 2: empty.
fn empty_order() -> Record {
    let Value::Object(attributes) = json!({
        "id": 2, "number": "ORD-0002", "title": null, "is_paid": false, "meta": null, "tags_list": null, "images": null, "color": null,
        "payload": null, "shipped_at": null, "customer_id": null, "customer": null, "tags": [], "items": [],
    }) else {
        unreachable!()
    };

    Record::new(json!(2), attributes)
}

fn formatting(locale: &str) -> Formatting {
    Formatting { locale: locale.into(), currency: "USD".into(), timezone: "Asia/Dubai".into(), app_timezone: "UTC".into(), now: "2026-12-08T12:00:00Z".parse().ok() }
}

fn view(record: Record, components: Vec<Box<dyn Component>>) -> (Scope, Vec<Box<dyn Component>>) {
    (scope(Operation::View).with_record(record).with_formatting(formatting("en")), components)
}

fn full(components: Vec<Box<dyn Component>>) -> (Scope, Vec<Box<dyn Component>>) {
    view(order(), components)
}

fn empty(components: Vec<Box<dyn Component>>) -> (Scope, Vec<Box<dyn Component>>) {
    view(empty_order(), components)
}

fn in_locale(locale: &str, components: Vec<Box<dyn Component>>) -> (Scope, Vec<Box<dyn Component>>) {
    (scope(Operation::View).with_record(order()).with_formatting(formatting(locale)).with_translator(Translator::new(locale)), components)
}

fn raw_state(state: Value, components: Vec<Box<dyn Component>>) -> (Scope, Vec<Box<dyn Component>>) {
    let Value::Object(state) = state else { unreachable!() };

    (scope(Operation::View).with_state(state).with_formatting(formatting("en")), components)
}

fn status() -> Vec<EnumCase> {
    vec![
        EnumCase::new("draft", "Draft copy").color("gray").icon("pencil"),
        EnumCase::new("review", "In review").color("warning").icon("eye"),
        EnumCase::new("published", "Live").color("success").icon("circle-check"),
    ]
}

fn text(item: &Item<'_>) -> String {
    item.state.as_str().map(str::to_owned).unwrap_or_else(|| item.state.to_string())
}

fn record_text(item: &Item<'_>, path: &str) -> String {
    item.record.and_then(|record| record.text(path)).unwrap_or_default()
}

const SKIPPED: &[(&str, &str)] = &[
    ("entry/label_translated", "translateLabel(): translation files are not ported"),
    ("icon-entry/state_icon_alias_resolved", "Icons::register(): registered icon aliases are global state; not ported"),
    ("entry/hint_icon_alias", "Icons::register(): registered icon aliases are global state; not ported"),
    ("text-entry/limit_closure", "limit() from a closure: compute the limit in the builder"),
    ("text-entry/date_cast_raw_carbon", "Eloquent `date` cast: Rust shows the stored value (`2026-03-01`)"),
    ("text-entry/money_locale_ar", "Arabic money formatting (RLM marks, US$) is not in the locale table"),
    ("text-entry/money_invalid_currency_throws", "PHP throws on an invalid currency; Rust leaves the value unformatted"),
    ("text-entry/counts", "relationship aggregates: the data source loads `tags_count` as an attribute"),
    ("text-entry/counts_constrained", "relationship aggregates are the data source's"),
    ("text-entry/exists", "relationship aggregates are the data source's"),
    ("text-entry/sum", "relationship aggregates are the data source's"),
    ("text-entry/avg", "relationship aggregates are the data source's"),
    ("text-entry/max_money", "relationship aggregates are the data source's"),
    ("text-entry/min", "relationship aggregates are the data source's"),
    ("image-entry/check_file_existence_falls_back", "checkFileExistence() needs the filesystem; use image_url_using()"),
    ("image-entry/private_disk_temporary_url", "signed temporary URLs: use image_url_using()"),
    ("image-entry/visibility_private_on_public_disk", "disk visibility: use image_url_using()"),
    ("image-entry/visibility_public_on_private_disk", "disk visibility: use image_url_using()"),
    ("view-entry/view_and_data", "Eloquent serialisation of related models (timestamps); Rust passes the data source's values through"),
    ("view-entry/model_collection_state", "Eloquent serialisation of related models (pivot, timestamps)"),
    ("view-entry/carbon_state", "Carbon serialisation; Rust passes the stored value through"),
    ("repeatable-entry/typed_item_closure_throws_template_pass", "a PHP type error; Rust closures are typed at compile time"),
];

fn builders() -> BTreeMap<&'static str, Build> {
    let mut cases: BTreeMap<&'static str, Build> = BTreeMap::new();

    // ------------------------------------------------ entry
    cases.insert("entry/minimal_text_entry", || full(schema![TextEntry::make("number")]));
    cases.insert("entry/label_from_relationship_path", || full(schema![TextEntry::make("customer.name")]));
    cases.insert("entry/label_from_nested_relationship", || full(schema![TextEntry::make("customer.profile.bio")]));
    cases.insert("entry/label_strips_id_suffix", || full(schema![TextEntry::make("category_id")]));
    cases.insert("entry/label_acronyms", || full(schema![TextEntry::make("website_url").state("x")]));
    cases.insert("entry/label_camel_case", || full(schema![TextEntry::make("createdAt").state("x")]));
    cases.insert("entry/label_explicit", || full(schema![TextEntry::make("number").label("Order #")]));
    cases.insert("entry/label_closure_record", || full(schema![TextEntry::make("number").label(format!("No. {}", order().key_string()))]));
    cases.insert("entry/label_hidden", || full(schema![TextEntry::make("number").hidden_label()]));
    cases.insert("entry/state_missing_attribute", || full(schema![TextEntry::make("does_not_exist")]));
    cases.insert("entry/state_constant", || full(schema![TextEntry::make("anything").state("Fixed value")]));
    cases.insert("entry/state_closure_record", || {
        full(schema![TextEntry::make("computed").state_using(|scope| {
            let record = scope.record.as_ref();
            let items = record.and_then(|record| record.get("items")).and_then(Value::as_array).map_or(0, Vec::len);
            json!(format!("{}/{items}", record.and_then(|record| record.text("number")).unwrap_or_default()))
        })])
    });
    cases.insert("entry/getStateUsing_closure", || {
        full(schema![TextEntry::make("computed").state_using(|scope| json!(scope.record.as_ref().and_then(|record| record.text("number")).unwrap_or_default().to_uppercase()))])
    });
    cases.insert("entry/default_applies_on_null", || empty(schema![TextEntry::make("title").default("Untitled")]));
    cases.insert("entry/default_ignored_when_filled", || full(schema![TextEntry::make("number").default("Untitled")]));
    cases.insert("entry/default_on_empty_array", || empty(schema![TextEntry::make("tags_list").default(json!(["none"]))]));
    cases.insert("entry/raw_state_injection", || full(schema![TextEntry::make("status").enum_cases(status()).format_state_using(|item| format!("{} / {}", text(item), text(item)))]));
    cases.insert("entry/placeholder_on_null", || empty(schema![TextEntry::make("title").placeholder("—")]));
    cases.insert("entry/placeholder_when_filled", || full(schema![TextEntry::make("number").placeholder("—")]));
    cases.insert("entry/url_string", || full(schema![TextEntry::make("number").url("https://example.com/orders/1")]));
    cases.insert("entry/url_closure_new_tab", || full(schema![TextEntry::make("number").url(Dynamic::using(|item| Some(format!("/admin/orders/{}", record_text(item, "id"))))).open_url_in_new_tab()]));
    cases.insert("entry/url_open_in_new_tab_method", || full(schema![TextEntry::make("number").url("/x").open_url_in_new_tab()]));
    cases.insert("entry/url_javascript_dropped", || full(schema![TextEntry::make("number").url("javascript:alert(1)")]));
    cases.insert("entry/url_entity_encoded_javascript_dropped", || full(schema![TextEntry::make("number").url("java&#x09;script&colon;alert(1)")]));
    cases.insert("entry/url_protocol_relative", || full(schema![TextEntry::make("number").url("//cdn.example.com/x")]));
    cases.insert("entry/url_mailto", || full(schema![TextEntry::make("number").url("mailto:a@example.com")]));
    cases.insert("entry/url_data_dropped", || full(schema![TextEntry::make("number").url("data:text/html,<b>x</b>")]));
    cases.insert("entry/url_blank_is_null", || full(schema![TextEntry::make("number").url("   ")]));
    cases.insert("entry/tooltip", || full(schema![TextEntry::make("number").tooltip("Order number")]));
    cases.insert("entry/helper_text_string_is_escaped", || full(schema![TextEntry::make("number").helper_text("Use <b>this</b> & that")]));
    cases.insert("entry/helper_text_htmlable", || full(schema![TextEntry::make("number").helper_text(HtmlString::new("<b>bold</b>"))]));
    cases.insert("entry/hint_and_icon_and_color", || full(schema![TextEntry::make("number").hint("Hint text").hint_icon("info").hint_color("warning")]));
    cases.insert("entry/inline_label", || full(schema![TextEntry::make("number").inline_label(Some(true))]));
    cases.insert("entry/schema_inline_label", || full(schema![TextEntry::make("number").inline_label(None)]));
    cases.insert("entry/extra_entry_wrapper_attributes", || {
        full(schema![TextEntry::make("number").extra_entry_wrapper_attributes(json!({ "class": "a", "data-x": "1" }), false).extra_entry_wrapper_attributes(json!({ "class": "b" }), true)])
    });
    cases.insert("entry/extra_attributes", || full(schema![TextEntry::make("number").extra_attributes(json!({ "class": "font-bold", "data-test": "n" }))]));
    cases.insert("entry/alignment_enum", || full(schema![TextEntry::make("number").alignment("center")]));
    cases.insert("entry/alignment_left_maps_to_start", || full(schema![TextEntry::make("number").alignment("left")]));
    cases.insert("entry/alignment_right_maps_to_end", || full(schema![TextEntry::make("number").alignment("right")]));
    cases.insert("entry/align_end", || full(schema![TextEntry::make("number").align_end()]));
    cases.insert("entry/align_justify_false", || full(schema![TextEntry::make("number")]));
    cases.insert("entry/column_span_int", || full(schema![TextEntry::make("number").column_span(2)]));
    cases.insert("entry/column_span_full", || full(schema![TextEntry::make("number").column_span_full()]));
    cases.insert("entry/column_span_responsive", || {
        full(schema![TextEntry::make("number").column_span(json!({ "default": 1, "md": 2, "xl": "full" })).column_start(json!({ "md": 2 })).column_order(json!({ "default": 2 }))])
    });
    cases.insert("entry/id_key_meta", || full(schema![TextEntry::make("number").id("order-number").key("k1").meta(json!({ "x": 1 }))]));
    cases.insert("entry/disabled", || full(schema![TextEntry::make("number").disabled()]));
    cases.insert("entry/hidden_entry_is_left_out", || full(schema![TextEntry::make("number").hidden(), TextEntry::make("title")]));
    cases.insert("entry/visible_closure_on_record", || {
        let paid = |scope: &Scope| scope.record.as_ref().and_then(|record| record.get("is_paid")).and_then(Value::as_bool).unwrap_or(false);
        full(schema![TextEntry::make("number").visible_when(paid), TextEntry::make("title").visible_when(move |scope| !paid(scope))])
    });
    cases.insert("entry/hidden_on_view_operation", || full(schema![TextEntry::make("number").hidden_on([Operation::View]), TextEntry::make("title")]));
    cases.insert("entry/slots_text_and_action", || {
        full(schema![TextEntry::make("number").above_label("Above").after_label(Action::make("copy").label("Copy")).slot("belowContent", HtmlString::new("<i>below</i>"), Some("end"))])
    });
    cases.insert("entry/hint_action", || full(schema![TextEntry::make("number").hint_action(Action::make("refresh").icon("refresh-cw"))]));
    cases.insert("entry/expose_context", || full(schema![TextEntry::make("number").expose_context(&["number", "customer.name"], Some(json!({ "x": 1 })))]));
    cases.insert("entry/type_override", || full(schema![TextEntry::make("number").type_name("MyEntry")]));
    cases.insert("entry/no_record_reads_raw_state", || raw_state(json!({ "name": "From state" }), schema![TextEntry::make("name")]));
    cases.insert("entry/no_record_nested_raw_state", || raw_state(json!({ "a": { "b": "deep" } }), schema![TextEntry::make("a.b")]));
    cases.insert("entry/hidden_attribute_still_readable", || full(schema![TextEntry::make("secret")]));

    // ------------------------------------------------ text-entry: text
    cases.insert("text-entry/plain", || full(schema![TextEntry::make("title")]));
    cases.insert("text-entry/limit", || full(schema![TextEntry::make("title").limit(10)]));
    cases.insert("text-entry/limit_custom_end", || full(schema![TextEntry::make("title").limit(10).limit_end("...")]));
    cases.insert("text-entry/limit_longer_than_state", || full(schema![TextEntry::make("number").limit(50)]));
    cases.insert("text-entry/limit_multibyte", || full(schema![TextEntry::make("x").state("Zoë – naïve café ☕ déjà vu").limit(8)]));
    cases.insert("text-entry/words", || full(schema![TextEntry::make("title").words(3)]));
    cases.insert("text-entry/words_custom_end", || full(schema![TextEntry::make("title").words(3).limit_end(" [more]")]));
    cases.insert("text-entry/prefix_suffix", || full(schema![TextEntry::make("number").prefix("#").suffix(" (EUR)")]));
    cases.insert("text-entry/prefix_closure_state", || full(schema![TextEntry::make("number").prefix(Dynamic::using(|item| Some(format!("{}:", text(item).len()))))]));
    cases.insert("text-entry/format_state_using", || full(schema![TextEntry::make("number").format_state_using(|item| text(item).to_lowercase())]));
    cases.insert("text-entry/format_state_using_record", || full(schema![TextEntry::make("number").format_state_using(|item| format!("{} for {}", text(item), record_text(item, "customer.name")))]));
    cases.insert("text-entry/format_state_using_returns_null", || full(schema![TextEntry::make("number").format_state_using(|_| Value::Null).placeholder("n/a")]));
    cases.insert("text-entry/integer_state_becomes_string", || full(schema![TextEntry::make("total_cents")]));
    cases.insert("text-entry/float_state_becomes_string", || full(schema![TextEntry::make("ratio")]));
    cases.insert("text-entry/decimal_cast_state", || full(schema![TextEntry::make("amount")]));
    cases.insert("text-entry/bool_true_state_plain", || full(schema![TextEntry::make("is_paid")]));
    cases.insert("text-entry/bool_false_state_plain", || empty(schema![TextEntry::make("is_paid")]));
    cases.insert("text-entry/empty_string_state_is_null", || full(schema![TextEntry::make("x").state("").placeholder("—")]));
    cases.insert("text-entry/zero_state_kept", || full(schema![TextEntry::make("x").state(0)]));
    cases.insert("text-entry/placeholder", || empty(schema![TextEntry::make("title").placeholder("No title")]));

    // ------------------------------------------------ text-entry: dates
    cases.insert("text-entry/datetime_cast_raw_carbon", || full(schema![TextEntry::make("shipped_at")]));
    cases.insert("text-entry/immutable_datetime_raw", || full(schema![TextEntry::make("paid_at")]));
    cases.insert("text-entry/created_at_raw", || full(schema![TextEntry::make("created_at")]));
    cases.insert("text-entry/date_default_format", || full(schema![TextEntry::make("shipped_at").date(None)]));
    cases.insert("text-entry/date_on_date_cast_shifts_to_panel_tz", || full(schema![TextEntry::make("ordered_on").date(None)]));
    cases.insert("text-entry/date_custom_format", || full(schema![TextEntry::make("shipped_at").date(Some("Y-m-d"))]));
    cases.insert("text-entry/date_explicit_timezone", || full(schema![TextEntry::make("shipped_at").date(Some("Y-m-d H:i T")).timezone("America/New_York")]));
    cases.insert("text-entry/datetime_default", || full(schema![TextEntry::make("shipped_at").date_time(None)]));
    cases.insert("text-entry/datetime_custom", || full(schema![TextEntry::make("shipped_at").date_time(Some("d/m/Y H:i:s"))]));
    cases.insert("text-entry/datetime_then_timezone", || full(schema![TextEntry::make("shipped_at").date_time(None).timezone("Asia/Tokyo")]));
    cases.insert("text-entry/timezone_closure", || full(schema![TextEntry::make("shipped_at").date_time(None).timezone("UTC")]));
    cases.insert("text-entry/time_default", || full(schema![TextEntry::make("shipped_at").time(None)]));
    cases.insert("text-entry/time_on_time_string", || full(schema![TextEntry::make("cutoff").time(None)]));
    cases.insert("text-entry/date_on_plain_string", || full(schema![TextEntry::make("x").state("2026-01-15 08:00:00").date_time(None)]));
    cases.insert("text-entry/date_on_unix_int", || full(schema![TextEntry::make("x").state(1_767_225_600).date_time(None)]));
    cases.insert("text-entry/date_on_unparsable_string_unchanged", || full(schema![TextEntry::make("title").date(None)]));
    cases.insert("text-entry/date_on_null_placeholder", || empty(schema![TextEntry::make("shipped_at").date(None).placeholder("Not shipped")]));
    cases.insert("text-entry/since_minutes", || full(schema![TextEntry::make("paid_at").since()]));
    cases.insert("text-entry/since_months", || full(schema![TextEntry::make("shipped_at").since()]));
    cases.insert("text-entry/since_future", || full(schema![TextEntry::make("x").state("2027-01-01 00:00:00").since()]));
    cases.insert("text-entry/iso_date_default", || full(schema![TextEntry::make("shipped_at").iso_date(None)]));
    cases.insert("text-entry/iso_datetime_default", || full(schema![TextEntry::make("shipped_at").iso_date_time(None)]));
    cases.insert("text-entry/iso_time_default", || full(schema![TextEntry::make("shipped_at").iso_time(None)]));
    cases.insert("text-entry/iso_custom", || full(schema![TextEntry::make("shipped_at").iso_date(Some("dddd D MMMM YYYY"))]));
    cases.insert("text-entry/date_tooltip", || full(schema![TextEntry::make("shipped_at").since().date_tooltip(None)]));
    cases.insert("text-entry/datetime_tooltip_custom", || full(schema![TextEntry::make("shipped_at").since().date_time_tooltip(Some("Y-m-d H:i"))]));
    cases.insert("text-entry/time_tooltip", || full(schema![TextEntry::make("shipped_at").date(None).time_tooltip(None)]));
    cases.insert("text-entry/iso_datetime_tooltip", || full(schema![TextEntry::make("shipped_at").date(None).iso_date_time_tooltip(None)]));
    cases.insert("text-entry/since_locale_fr", || in_locale("fr", schema![TextEntry::make("shipped_at").since()]));
    cases.insert("text-entry/iso_datetime_locale_de", || in_locale("de", schema![TextEntry::make("shipped_at").iso_date_time(None)]));
    cases.insert("text-entry/iso_datetime_locale_ar", || in_locale("ar", schema![TextEntry::make("shipped_at").iso_date_time(None)]));
    cases.insert("text-entry/datetime_translated_locale_de", || in_locale("de", schema![TextEntry::make("shipped_at").date_time(Some("l j F Y H:i"))]));
    cases.insert("text-entry/datetime_translated_locale_ar", || in_locale("ar", schema![TextEntry::make("shipped_at").date_time(None)]));
    cases.insert("text-entry/since_tooltip", || full(schema![TextEntry::make("shipped_at").date_time(None).since_tooltip()]));
    cases.insert("text-entry/tooltip_wins_over_date_tooltip", || full(schema![TextEntry::make("shipped_at").date(None).date_tooltip(None).tooltip("Explicit")]));
    cases.insert("text-entry/date_tooltip_on_null", || empty(schema![TextEntry::make("shipped_at").date_tooltip(None)]));

    // ------------------------------------------------ text-entry: money and numbers
    cases.insert("text-entry/money_panel_currency", || full(schema![TextEntry::make("amount").money(None)]));
    cases.insert("text-entry/money_eur", || full(schema![TextEntry::make("amount").money(Some("EUR"))]));
    cases.insert("text-entry/money_lowercase_code", || full(schema![TextEntry::make("amount").money(Some("eur"))]));
    cases.insert("text-entry/money_jpy_rounds", || full(schema![TextEntry::make("amount").money(Some("JPY"))]));
    cases.insert("text-entry/money_bhd_three_decimals", || full(schema![TextEntry::make("amount").money(Some("BHD"))]));
    cases.insert("text-entry/money_divide_by", || full(schema![TextEntry::make("total_cents").money(Some("USD")).divide_by(100.0)]));
    cases.insert("text-entry/money_minor_units_usd", || full(schema![TextEntry::make("total_cents").money(Some("USD")).in_minor_units()]));
    cases.insert("text-entry/money_minor_units_jpy", || full(schema![TextEntry::make("total_cents").money(Some("JPY")).in_minor_units()]));
    cases.insert("text-entry/money_minor_units_bhd", || full(schema![TextEntry::make("total_cents").money(Some("BHD")).in_minor_units()]));
    cases.insert("text-entry/money_locale_de", || full(schema![TextEntry::make("amount").money(Some("EUR")).locale("de")]));
    cases.insert("text-entry/money_locale_fr", || full(schema![TextEntry::make("amount").money(Some("EUR")).locale("fr")]));
    cases.insert("text-entry/money_locale_hi_in", || full(schema![TextEntry::make("x").state(12_345_678.9).money(Some("INR")).locale("hi_IN")]));
    cases.insert("text-entry/money_app_locale_de", || in_locale("de", schema![TextEntry::make("amount").money(Some("USD"))]));
    cases.insert("text-entry/money_decimal_places_zero", || full(schema![TextEntry::make("amount").money(Some("USD")).money_decimal_places(0)]));
    cases.insert("text-entry/money_decimal_places_three", || full(schema![TextEntry::make("amount").money(Some("USD")).money_decimal_places(3)]));
    cases.insert("text-entry/money_filament_positional_int_decimals", || full(schema![TextEntry::make("total_cents").money(Some("USD")).divide_by(100.0).money_decimal_places(0)]));
    cases.insert("text-entry/money_minor_units_with_decimal_places", || full(schema![TextEntry::make("total_cents").money(Some("USD")).in_minor_units().money_decimal_places(0)]));
    cases.insert("text-entry/money_currency_closure_record", || {
        let currency = order().text("currency");
        let _ = currency;
        full(schema![TextEntry::make("amount").money(order().text("currency").as_deref())])
    });
    cases.insert("text-entry/money_negative", || full(schema![TextEntry::make("x").state(-1234.5).money(Some("USD"))]));
    cases.insert("text-entry/money_negative_rounds_to_zero", || full(schema![TextEntry::make("x").state(-0.001).money(Some("USD"))]));
    cases.insert("text-entry/money_numeric_string", || full(schema![TextEntry::make("x").state("99.999").money(Some("USD"))]));
    cases.insert("text-entry/money_non_numeric_unchanged", || full(schema![TextEntry::make("number").money(Some("USD"))]));
    cases.insert("text-entry/money_locale_closure_nl", || full(schema![TextEntry::make("amount").money(Some("EUR")).locale("nl")]));
    cases.insert("text-entry/numeric_default", || full(schema![TextEntry::make("ratio").numeric(None)]));
    cases.insert("text-entry/numeric_large_default", || full(schema![TextEntry::make("x").state(1_234_567.891).numeric(None)]));
    cases.insert("text-entry/numeric_two_places", || full(schema![TextEntry::make("x").state(1_234_567.891).numeric(Some(2))]));
    cases.insert("text-entry/numeric_zero_places", || full(schema![TextEntry::make("x").state(1_234_567.5).numeric(Some(0))]));
    cases.insert("text-entry/numeric_fixed_places_pads", || full(schema![TextEntry::make("x").state(3).numeric(Some(2))]));
    cases.insert("text-entry/numeric_max_places", || full(schema![TextEntry::make("x").state(3.10).numeric(None).max_decimal_places(2)]));
    cases.insert("text-entry/numeric_max_places_rounds", || full(schema![TextEntry::make("ratio").numeric(None).max_decimal_places(2)]));
    cases.insert("text-entry/numeric_separators", || full(schema![TextEntry::make("x").state(1_234_567.891).numeric(Some(2)).separators(Some(","), Some("."))]));
    cases.insert("text-entry/numeric_space_thousands", || full(schema![TextEntry::make("x").state(1_234_567.891).numeric(None).separators(Some(","), Some(" "))]));
    cases.insert("text-entry/numeric_separators_max_places_trims", || full(schema![TextEntry::make("x").state(12.5).numeric(None).separators(Some(","), None).max_decimal_places(3)]));
    cases.insert("text-entry/numeric_separators_max_places_integer", || full(schema![TextEntry::make("x").state(12.0).numeric(None).separators(Some(","), None).max_decimal_places(3)]));
    cases.insert("text-entry/numeric_locale_positional", || full(schema![TextEntry::make("x").state(1_234_567.891).numeric(Some(2)).locale("de")]));
    cases.insert("text-entry/numeric_locale_named_ar", || full(schema![TextEntry::make("x").state(1_234_567.891).numeric(None).locale("ar")]));
    cases.insert("text-entry/numeric_locale_fr", || full(schema![TextEntry::make("x").state(1_234_567.891).numeric(Some(2)).locale("fr")]));
    cases.insert("text-entry/numeric_locale_hi_in", || full(schema![TextEntry::make("x").state(1_234_567.891).numeric(None).locale("hi_IN")]));
    cases.insert("text-entry/numeric_app_locale_de", || in_locale("de", schema![TextEntry::make("x").state(1_234_567.891).numeric(None)]));
    cases.insert("text-entry/numeric_negative_zero", || full(schema![TextEntry::make("x").state(-0.0001).numeric(Some(2))]));
    cases.insert("text-entry/numeric_non_numeric_unchanged", || full(schema![TextEntry::make("number").numeric(None)]));
    cases.insert("text-entry/numeric_with_suffix", || full(schema![TextEntry::make("ratio").numeric(Some(1)).suffix(" %")]));

    // ------------------------------------------------ text-entry: booleans, HTML, lists
    cases.insert("text-entry/boolean_true", || full(schema![TextEntry::make("is_paid").boolean()]));
    cases.insert("text-entry/boolean_false", || empty(schema![TextEntry::make("is_paid").boolean()]));
    cases.insert("text-entry/boolean_string_state", || full(schema![TextEntry::make("number").boolean()]));
    cases.insert("text-entry/html_sanitised", || full(schema![TextEntry::make("notes").html(true)]));
    cases.insert("text-entry/html_unsanitised", || full(schema![TextEntry::make("notes").html(false)]));
    cases.insert("text-entry/markdown", || full(schema![TextEntry::make("notes").markdown()]));
    cases.insert("text-entry/markdown_prose", || full(schema![TextEntry::make("notes").markdown().prose()]));
    cases.insert("text-entry/markdown_prefix_escaped", || full(schema![TextEntry::make("number").markdown().prefix("<b>").suffix(" & co")]));
    cases.insert("text-entry/markdown_wins_over_html", || full(schema![TextEntry::make("notes").html(true).markdown()]));
    cases.insert("text-entry/markdown_limit_before_render", || full(schema![TextEntry::make("notes").markdown().limit(20)]));
    cases.insert("text-entry/plain_text_not_sanitised", || full(schema![TextEntry::make("notes")]));
    cases.insert("text-entry/html_prefix_sanitised_together", || full(schema![TextEntry::make("number").html(true).prefix("<em>").suffix("</em><script>x</script>")]));
    cases.insert("text-entry/html_htmlable_from_format_trusted", || {
        full(schema![TextEntry::make("number").html(true).format_state_using(|item| HtmlString::new(format!(r#"<b onclick="x()">{}</b>"#, text(item))))])
    });
    cases.insert("text-entry/htmlable_without_html_flag", || full(schema![TextEntry::make("number").format_state_using(|item| HtmlString::new(format!("<b>{}</b>", text(item))))]));
    cases.insert("text-entry/html_false_closure", || full(schema![TextEntry::make("notes")]));
    cases.insert("text-entry/list_json_array", || full(schema![TextEntry::make("tags_list")]));
    cases.insert("text-entry/list_line_breaks", || full(schema![TextEntry::make("tags_list").list_with_line_breaks()]));
    cases.insert("text-entry/list_bulleted", || full(schema![TextEntry::make("tags_list").bulleted()]));
    cases.insert("text-entry/list_limit", || full(schema![TextEntry::make("tags_list").limit_list(2)]));
    cases.insert("text-entry/list_limit_not_exceeded", || full(schema![TextEntry::make("tags_list").limit_list(10)]));
    cases.insert("text-entry/list_limit_expandable", || full(schema![TextEntry::make("tags_list").limit_list(2).expandable_limited_list()]));
    cases.insert("text-entry/list_expandable_without_limit", || full(schema![TextEntry::make("tags_list").expandable_limited_list()]));
    cases.insert("text-entry/list_item_formatting", || full(schema![TextEntry::make("tags_list").format_state_using(|item| alfakit::support::headline(&text(item))).limit(3)]));
    cases.insert("text-entry/list_separator_string", || full(schema![TextEntry::make("x").state("red, green,,blue ").separator(",")]));
    cases.insert("text-entry/list_separator_custom", || full(schema![TextEntry::make("x").state("a|b").separator("|").badge()]));
    cases.insert("text-entry/list_nulls_and_blanks_dropped", || full(schema![TextEntry::make("x").state(json!(["a", null, "", "b", 0]))]));
    cases.insert("text-entry/list_empty_array", || full(schema![TextEntry::make("x").state(json!([])).placeholder("none")]));
    cases.insert("text-entry/list_nested_array_state", || full(schema![TextEntry::make("meta")]));
    cases.insert("text-entry/list_collection_state", || full(schema![TextEntry::make("options")]));
    cases.insert("text-entry/list_numbers_money", || full(schema![TextEntry::make("x").state(json!([1, 2.5, 1000])).money(Some("USD"))]));
    cases.insert("text-entry/list_locale_more_label", || in_locale("de", schema![TextEntry::make("tags_list").limit_list(1)]));

    // ------------------------------------------------ text-entry: relationships
    cases.insert("text-entry/belongs_to_attribute", || full(schema![TextEntry::make("customer.name")]));
    cases.insert("text-entry/has_one_through_relation", || full(schema![TextEntry::make("customer.profile.twitter")]));
    cases.insert("text-entry/belongs_to_missing", || empty(schema![TextEntry::make("customer.name").placeholder("Guest")]));
    cases.insert("text-entry/belongs_to_many_list", || full(schema![TextEntry::make("tags.name")]));
    cases.insert("text-entry/has_many_list_money_minor", || full(schema![TextEntry::make("items.price_cents").money(Some("USD")).in_minor_units()]));
    cases.insert("text-entry/relationship_list_badge_color_per_item", || {
        full(schema![TextEntry::make("tags.name").badge().color(Dynamic::using(|item| item.related.and_then(|tag| tag["color"].as_str()).map(str::to_owned)))])
    });
    cases.insert("text-entry/relationship_list_color_same_for_all", || full(schema![TextEntry::make("tags.name").badge().color(Dynamic::using(|_| Some("primary".into())))]));
    cases.insert("text-entry/relationship_list_icon_per_item", || full(schema![TextEntry::make("tags.name").icon(Dynamic::using(|item| Some(if text(item) == "go" { "zap" } else { "tag" }.into())))]));
    cases.insert("text-entry/relationship_list_url_per_item", || full(schema![TextEntry::make("tags.name").url(Dynamic::using(|item| item.related.map(|tag| format!("/tags/{}", tag["id"]))))]));
    cases.insert("text-entry/relationship_list_url_unsafe_item", || {
        full(schema![TextEntry::make("tags.name").url(Dynamic::using(|item| Some(if text(item) == "php" { "javascript:x".into() } else { format!("/t/{}", text(item)) })))])
    });
    cases.insert("text-entry/relationship_list_url_same_for_all", || full(schema![TextEntry::make("tags.name").url(Dynamic::using(|_| Some("/tags".into())))]));
    cases.insert("text-entry/relationship_list_format_related_record", || {
        full(schema![TextEntry::make("tags.name").format_state_using(|item| format!("{}:{}", item.related.map(|tag| tag["id"].to_string()).unwrap_or_default(), text(item)))])
    });
    cases.insert("text-entry/relationship_list_limit_list", || full(schema![TextEntry::make("tags.name").limit_list(1).expandable_limited_list()]));
    cases.insert("text-entry/relationship_list_with_get_state_using_not_per_item", || {
        full(schema![TextEntry::make("tags.name").state(json!(["x", "y"])).color(Dynamic::using(|item| Some(if item.state.is_array() { "info" } else { "gray" }.into())))])
    });

    // ------------------------------------------------ text-entry: enums, styles
    cases.insert("text-entry/enum_cast_label_color_icon", || full(schema![TextEntry::make("status").enum_cases(status())]));
    cases.insert("text-entry/enum_cast_badge", || full(schema![TextEntry::make("status").enum_cases(status()).badge()]));
    cases.insert("text-entry/enum_color_override", || full(schema![TextEntry::make("status").enum_cases(status()).badge().color("danger").icon("flag")]));
    cases.insert("text-entry/enum_int_backed_headline_label", || full(schema![TextEntry::make("priority").enum_cases(vec![EnumCase::new(1, "Low"), EnumCase::new(3, "Very High")])]));
    cases.insert("text-entry/enum_option_on_raw_string", || full(schema![TextEntry::make("size").enum_cases(vec![EnumCase::new("Small", "Small"), EnumCase::new("ExtraLarge", "Extra Large")])]));
    cases.insert("text-entry/enum_option_backed_string_value", || full(schema![TextEntry::make("x").state("published").enum_cases(status())]));
    cases.insert("text-entry/enum_option_unknown_value", || full(schema![TextEntry::make("x").state("archived").enum_cases(status())]));
    cases.insert("text-entry/enum_list_mixed_colors", || full(schema![TextEntry::make("x").state(json!(["draft", "published"])).enum_cases(status()).badge()]));
    cases.insert("text-entry/enum_list_same_color", || full(schema![TextEntry::make("x").state(json!(["draft", "draft"])).enum_cases(status()).badge()]));
    cases.insert("text-entry/enum_case_state_format_using", || full(schema![TextEntry::make("status").enum_cases(status()).format_state_using(|item| alfakit::support::headline(&text(item)))]));
    cases.insert("text-entry/badge_color_string", || full(schema![TextEntry::make("number").badge().color("success")]));
    cases.insert("text-entry/color_enum", || full(schema![TextEntry::make("number").color("danger")]));
    cases.insert("text-entry/color_closure_state", || {
        full(schema![TextEntry::make("is_paid").color(Dynamic::using(|item| Some(if item.state.as_bool() == Some(true) { "success" } else { "danger" }.into())))])
    });
    cases.insert("text-entry/icon_and_position", || full(schema![TextEntry::make("number").icon("hash").icon_after().icon_color("primary")]));
    cases.insert("text-entry/icon_default_position", || full(schema![TextEntry::make("number").icon("hash")]));
    cases.insert("text-entry/size_weight_font_clamp", || full(schema![TextEntry::make("title").size("lg").weight("bold").font_family("mono").line_clamp(2).wrap()]));
    cases.insert("text-entry/copyable", || full(schema![TextEntry::make("number").copyable()]));
    cases.insert("text-entry/copyable_message_duration", || full(schema![TextEntry::make("number").copyable().copy_message("Copied!").copy_message_duration(2000)]));
    cases.insert("text-entry/copy_message_methods", || full(schema![TextEntry::make("number").copyable().copy_message("Done").copy_message_duration(500)]));
    cases.insert("text-entry/copyable_false", || full(schema![TextEntry::make("number")]));
    cases.insert("text-entry/prose_without_html", || full(schema![TextEntry::make("number").prose()]));

    // ------------------------------------------------ icon-entry
    cases.insert("icon-entry/boolean_true", || full(schema![IconEntry::make("is_paid").boolean()]));
    cases.insert("icon-entry/boolean_false", || empty(schema![IconEntry::make("is_paid").boolean()]));
    cases.insert("icon-entry/boolean_null_state", || empty(schema![IconEntry::make("title").boolean()]));
    cases.insert("icon-entry/boolean_truthy_string", || full(schema![IconEntry::make("number").boolean()]));
    cases.insert("icon-entry/boolean_custom_icons_colors", || {
        full(schema![IconEntry::make("is_paid").boolean().true_icon("thumbs-up").true_color("info").false_icon("thumbs-down").false_color("gray")])
    });
    cases.insert("icon-entry/boolean_custom_false", || empty(schema![IconEntry::make("is_paid").boolean().false_icon("thumbs-down").false_color("gray")]));
    cases.insert("icon-entry/state_names_icon", || full(schema![IconEntry::make("x").state("mail")]));
    cases.insert("icon-entry/explicit_icon_and_color", || full(schema![IconEntry::make("number").icon("hash").color("primary")]));
    cases
        .insert("icon-entry/icon_closure_state", || full(schema![IconEntry::make("is_paid").icon(Dynamic::using(|item| Some(if item.state.as_bool() == Some(true) { "check" } else { "x" }.into())))]));
    cases.insert("icon-entry/enum_cast_icon_color", || full(schema![IconEntry::make("status").enum_cases(status())]));
    cases.insert("icon-entry/enum_option_on_string", || full(schema![IconEntry::make("x").state("draft").enum_cases(status())]));
    cases.insert("icon-entry/enum_without_icon_contract", || full(schema![IconEntry::make("priority").enum_cases(vec![EnumCase::new(1, "Low"), EnumCase::new(3, "Very High")])]));
    cases.insert("icon-entry/icon_overrides_enum", || full(schema![IconEntry::make("status").enum_cases(status()).icon("star")]));
    cases.insert("icon-entry/size_string", || full(schema![IconEntry::make("is_paid").boolean().size("lg")]));
    cases.insert("icon-entry/size_enum", || full(schema![IconEntry::make("is_paid").boolean().size("xl")]));
    cases.insert("icon-entry/array_state_not_boolean", || full(schema![IconEntry::make("tags_list")]));
    cases.insert("icon-entry/placeholder_null", || empty(schema![IconEntry::make("title").placeholder("—")]));
    cases.insert("icon-entry/tooltip_url", || full(schema![IconEntry::make("is_paid").boolean().tooltip("Paid").url("/orders/1")]));

    // ------------------------------------------------ color-entry
    cases.insert("color-entry/hex", || full(schema![ColorEntry::make("color")]));
    cases.insert("color-entry/null_state", || empty(schema![ColorEntry::make("color").placeholder("—")]));
    cases.insert("color-entry/rgb_space_syntax", || full(schema![ColorEntry::make("x").state("rgb(255 136 0 / 50%)")]));
    cases.insert("color-entry/oklch", || full(schema![ColorEntry::make("x").state("oklch(70% 0.1 200)")]));
    cases.insert("color-entry/hsl_commas", || full(schema![ColorEntry::make("x").state(" hsl(30, 100%, 50%) ")]));
    cases.insert("color-entry/named_color", || full(schema![ColorEntry::make("x").state("rebeccapurple")]));
    cases.insert("color-entry/url_rejected", || full(schema![ColorEntry::make("x").state("url(https://evil.test/x.png)")]));
    cases.insert("color-entry/var_rejected", || full(schema![ColorEntry::make("x").state("var(--brand)")]));
    cases.insert("color-entry/injection_rejected", || full(schema![ColorEntry::make("x").state("red; background: url(x)")]));
    cases.insert("color-entry/hex_bad_length_rejected", || full(schema![ColorEntry::make("x").state("#12345")]));
    cases.insert("color-entry/array_filters_unsafe", || full(schema![ColorEntry::make("x").state(json!(["#fff", "url(x)", "blue", 12]))]));
    cases.insert("color-entry/non_string_rejected", || full(schema![ColorEntry::make("x").state(42)]));
    cases.insert("color-entry/copyable_and_text_styles", || full(schema![ColorEntry::make("color").copyable().copy_message("Copied").copy_message_duration(800).size("sm")]));

    // ------------------------------------------------ key-value-entry
    cases.insert("key-value-entry/array_cast", || full(schema![KeyValueEntry::make("meta")]));
    cases.insert("key-value-entry/collection_cast", || full(schema![KeyValueEntry::make("options")]));
    cases.insert("key-value-entry/null_becomes_empty_array", || empty(schema![KeyValueEntry::make("meta")]));
    cases.insert("key-value-entry/scalar_becomes_empty_array", || full(schema![KeyValueEntry::make("number")]));
    cases.insert("key-value-entry/list_state", || full(schema![KeyValueEntry::make("tags_list")]));
    cases.insert("key-value-entry/labels", || full(schema![KeyValueEntry::make("meta").key_label("Property").value_label("Setting")]));
    cases.insert("key-value-entry/default_labels_locale_de", || in_locale("de", schema![KeyValueEntry::make("meta")]));
    cases.insert("key-value-entry/default_labels_locale_ar", || in_locale("ar", schema![KeyValueEntry::make("meta")]));

    // ------------------------------------------------ code-entry
    cases.insert("code-entry/json_cast_array_pretty", || full(schema![CodeEntry::make("payload")]));
    cases.insert("code-entry/array_cast_unicode_and_slashes", || full(schema![CodeEntry::make("meta")]));
    cases.insert("code-entry/collection_state", || full(schema![CodeEntry::make("options")]));
    cases.insert("code-entry/json_flags_compact", || full(schema![CodeEntry::make("payload").compact_json()]));
    cases.insert("code-entry/string_state_no_grammar", || full(schema![CodeEntry::make("notes")]));
    cases.insert("code-entry/grammar_string_lowercased", || full(schema![CodeEntry::make("notes").grammar("PHP")]));
    cases.insert("code-entry/grammar_enum", || full(schema![CodeEntry::make("notes").grammar("markdown")]));
    cases.insert("code-entry/explicit_grammar_on_array", || full(schema![CodeEntry::make("payload").grammar("yaml")]));
    cases.insert("code-entry/themes", || full(schema![CodeEntry::make("payload").light_theme("github-light").dark_theme("github-dark")]));
    cases.insert("code-entry/copyable", || full(schema![CodeEntry::make("payload").copyable().copy_message("Copied JSON").copy_message_duration(1200)]));
    cases.insert("code-entry/null_state", || empty(schema![CodeEntry::make("payload")]));
    cases.insert("code-entry/backed_enum_state", || full(schema![CodeEntry::make("status")]));
    cases.insert("code-entry/int_state", || full(schema![CodeEntry::make("total_cents")]));
    cases.insert("code-entry/empty_array_state", || full(schema![CodeEntry::make("x").state(json!([]))]));

    // ------------------------------------------------ view-entry
    cases.insert("view-entry/component_and_props_aliases", || {
        let record = order();
        full(schema![ViewEntry::make("number").component("Badge").props(json!({ "state": record.text("number"), "paid": record.get("is_paid") }))])
    });
    cases.insert("view-entry/no_view_no_props", || full(schema![ViewEntry::make("number")]));
    cases.insert("view-entry/empty_props_omitted", || full(schema![ViewEntry::make("number").component("X").props(json!({}))]));
    cases.insert("view-entry/array_state_passthrough", || full(schema![ViewEntry::make("meta").component("MetaView")]));

    // ------------------------------------------------ image-entry
    fn image(name: &str) -> ImageEntry {
        ImageEntry::make(name).base_url("http://localhost/storage")
    }

    cases.insert("image-entry/array_public_disk", || full(schema![image("images")]));
    cases.insert("image-entry/single_path", || full(schema![image("x").state("avatars/ada.png")]));
    cases.insert("image-entry/absolute_url_kept", || full(schema![image("website")]));
    cases.insert("image-entry/empty_state", || empty(schema![image("images")]));
    cases.insert("image-entry/default_image_url", || empty(schema![image("images").default_image_url("/img/placeholder.png")]));
    cases.insert("image-entry/default_image_url_closure", || empty(schema![image("images").default_image_url(format!("/img/{}.png", empty_order().text("number").unwrap_or_default()))]));
    cases.insert("image-entry/circular_square", || full(schema![image("images").circular().square()]));
    cases.insert("image-entry/size_height_width", || full(schema![image("images").image_size(40).image_height("3rem").image_width(120)]));
    cases.insert("image-entry/filament_size_aliases", || full(schema![image("images").image_size("2rem").image_height(30).image_width("4rem")]));
    cases.insert("image-entry/stacked_limit", || full(schema![image("images").stacked().limit(2)]));
    cases.insert("image-entry/limited_remaining_text", || full(schema![image("images").stacked().limit(1).limited_remaining_text(true, None)]));
    cases.insert("image-entry/limited_remaining_text_size", || full(schema![image("images").limit(1).limited_remaining_text(true, Some("md"))]));
    cases.insert("image-entry/limited_remaining_text_hidden", || full(schema![image("images").limit(1).limited_remaining_text(false, None)]));
    cases.insert("image-entry/ring_overlap_clamped", || full(schema![image("images").stacked().ring(3).overlap(12)]));
    cases.insert("image-entry/ring_negative_clamped", || full(schema![image("images").ring(-2)]));
    cases.insert("image-entry/alt_string", || full(schema![image("images").alt("Product photo")]));
    cases.insert("image-entry/alt_closure_per_image", || full(schema![image("images").alt_using(|path| Some(format!("Photo {}", path.unwrap_or_default().rsplit('/').next().unwrap_or_default())))]));
    cases.insert("image-entry/alt_closure_same_for_all", || full(schema![image("images").alt_using(|_| Some("Same".into()))]));
    cases.insert("image-entry/alt_closure_default_image", || empty(schema![image("images").default_image_url("/p.png").alt_using(|path| Some(path.unwrap_or("placeholder").to_owned()))]));
    cases.insert("image-entry/extra_img_attributes", || {
        full(schema![image("images").extra_img_attributes(json!({ "loading": "lazy" }), false).extra_img_attributes(json!({ "class": "rounded" }), true)])
    });
    cases.insert("image-entry/collection_state", || full(schema![image("x").state(json!(["a.png", "", null, "b.png"]))]));

    // ------------------------------------------------ repeatable-entry
    cases.insert("repeatable-entry/has_many_models", || {
        full(schema![RepeatableEntry::make("items").schema(schema![TextEntry::make("name"), TextEntry::make("price_cents").money(Some("USD")).in_minor_units(), TextEntry::make("qty")])])
    });
    cases.insert("repeatable-entry/state_closure_per_item_record", || {
        full(schema![RepeatableEntry::make("items").schema(schema![
            TextEntry::make("line").state_using(|scope| json!(format!(
                "{} × {}",
                scope.record.as_ref().and_then(|record| record.text("qty")).unwrap_or_default(),
                scope.record.as_ref().and_then(|record| record.text("name")).unwrap_or_default()
            ))),
            TextEntry::make("order.number"),
        ])])
    });
    cases.insert("repeatable-entry/not_contained_grid_int", || full(schema![RepeatableEntry::make("items").schema(schema![TextEntry::make("name")]).contained(false).grid(3)]));
    cases.insert("repeatable-entry/grid_array", || full(schema![RepeatableEntry::make("items").schema(schema![TextEntry::make("name")]).grid(json!({ "default": 1, "md": 2 }))]));
    cases.insert("repeatable-entry/columns_explicit", || {
        full(schema![RepeatableEntry::make("items").schema(schema![TextEntry::make("name"), TextEntry::make("qty")]).columns(json!({ "default": 1, "lg": 3 }))])
    });
    cases.insert("repeatable-entry/table_layout", || {
        full(schema![
            RepeatableEntry::make("items")
                .schema(schema![TextEntry::make("name"), TextEntry::make("qty").align_end()])
                .table(vec![TableColumn::make("Product"), TableColumn::make("Qty").alignment("end").width("6rem")])
        ])
    });
    cases.insert("repeatable-entry/json_list_of_scalars", || full(schema![RepeatableEntry::make("tags_list").schema(schema![TextEntry::make("value").badge()])]));
    cases.insert("repeatable-entry/json_list_of_objects", || {
        full(schema![
            RepeatableEntry::make("lines").state(json!([{ "sku": "A", "qty": 1 }, { "sku": "B", "qty": 2 }])).schema(schema![TextEntry::make("sku"), TextEntry::make("qty").numeric(Some(2))])
        ])
    });
    cases.insert("repeatable-entry/belongs_to_many", || full(schema![RepeatableEntry::make("tags").schema(schema![TextEntry::make("name"), TextEntry::make("id")])]));
    cases.insert("repeatable-entry/empty_relationship", || empty(schema![RepeatableEntry::make("items").schema(schema![TextEntry::make("name")])]));
    cases.insert("repeatable-entry/null_json", || empty(schema![RepeatableEntry::make("tags_list").schema(schema![TextEntry::make("value")])]));
    cases.insert("repeatable-entry/nested_repeatable", || {
        full(schema![
            RepeatableEntry::make("lines")
                .state(json!([{ "sku": "A", "parts": [{ "n": "x" }, { "n": "y" }] }]))
                .schema(schema![TextEntry::make("sku"), RepeatableEntry::make("parts").schema(schema![TextEntry::make("n")])])
        ])
    });
    cases.insert("repeatable-entry/hidden_child", || {
        full(schema![
            RepeatableEntry::make("items").schema(schema![
                TextEntry::make("name"),
                TextEntry::make("qty").hidden_when(|scope| scope.record.as_ref().and_then(|record| record.get("qty")).and_then(Value::as_i64).unwrap_or(0) > 5),
            ])
        ])
    });
    cases.insert("repeatable-entry/label_and_placeholder", || empty(schema![RepeatableEntry::make("items").label("Lines").schema(schema![TextEntry::make("name")]).placeholder("No lines")]));

    cases
}

/// Fixture values that encode behaviour PHP 0.2.15 (and this crate's 0.1.1) fixed: the
/// expected value is replaced until the fixtures are regenerated from PHP. `(case, JSON pointer
/// in the case, fixed value)`.
const FIXED_SINCE_0_1_1: &[(&str, &str, &str)] = &[
    // `extraEntryWrapperAttributes(…, merge: true)` joins `class` (`Attributes::merge()`).
    ("entry/extra_entry_wrapper_attributes", "/json/extraEntryWrapperAttributes/class", "a b"),
];

const FIXTURES: &[&str] = &["entry", "text-entry", "icon-entry", "color-entry", "key-value-entry", "code-entry", "view-entry", "image-entry", "repeatable-entry"];

#[test]
fn infolist_entries_match_php() {
    let builders = builders();
    let skipped: BTreeMap<&str, &str> = SKIPPED.iter().copied().collect();
    let mut seen = Vec::new();
    let mut failures = Vec::new();

    for fixture in FIXTURES {
        for (name, case) in cases(&format!("infolists/{fixture}.json")) {
            let id = format!("{fixture}/{name}");
            seen.push(id.clone());

            if skipped.contains_key(id.as_str()) {
                continue;
            }

            let Some(build) = builders.get(id.as_str()) else {
                failures.push(format!("{id}: no Rust case (add one or list it in SKIPPED)"));
                continue;
            };

            let mut case = case.clone();

            for (_, pointer, fixed) in FIXED_SINCE_0_1_1.iter().filter(|(fixed, ..)| *fixed == id) {
                *case.pointer_mut(pointer).expect("fixed value's pointer") = Value::String((*fixed).to_owned());
            }

            let (scope, components) = build();
            let rendered = component::schemas(&components, &scope);
            let all = case["context"]["output"].as_str().is_some_and(|output| output.contains("all visible"));
            let actual = if all { Value::Array(rendered) } else { rendered.into_iter().next().unwrap_or(Value::Null) };

            if let Err(message) = std::panic::catch_unwind(|| assert_schema(&id, &case["json"], &actual)) {
                failures.push(message.downcast_ref::<String>().cloned().unwrap_or_else(|| id.clone()));
            }
        }
    }

    for id in builders.keys().chain(skipped.keys()) {
        if !seen.iter().any(|seen| seen == id) {
            failures.push(format!("{id}: built or skipped but not in the fixtures"));
        }
    }

    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n\n"));
}

/// The view page's infolist block (`pages/ViewRecord.json`): `Infolist::block()`.
#[test]
fn view_page_infolist_block_matches_php() {
    let fixture = common::fixture("pages/ViewRecord.json");
    let expected = &fixture["cases"][0]["response"]["body"]["props"]["page"]["content"][0];
    let Value::Object(attributes) = json!({ "id": 1, "title": "Hello world", "status": "published", "category": { "id": 1, "name": "News" } }) else { unreachable!() };
    let scope = scope(Operation::View).with_record(Record::new(json!(1), attributes));
    let infolist = Infolist::new().schema(schema![TextEntry::make("title"), TextEntry::make("category.name"), TextEntry::make("status").badge()]);

    assert_schema("ViewRecord infolist", expected, &infolist.block(&scope));
    assert_eq!(infolist.relations(&scope), ["category"]);
}
