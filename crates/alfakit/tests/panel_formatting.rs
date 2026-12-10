//! The panel's `currency()` and `timezone()` are the defaults of money and dates in table
//! columns and infolist entries, as PHP's `alfakit()->getCurrency()` and `getTimezone()` are,
//! unless the column or entry sets its own. The scope comes from `Panel::scope`, as a request
//! builds it.

use alfakit::prelude::*;
use alfakit::tables::{Cell, Column, RowLoop};
use alfakit::{Locale, Visit};
use laravel::auth::Authenticatable;
use laravel::hash::PasswordHash;
use serde_json::{Value, json};

#[derive(Clone)]
struct User;

impl Authenticatable for User {
    type Id = u64;

    fn auth_id(&self) -> u64 {
        1
    }

    fn auth_password(&self) -> Option<&PasswordHash> {
        None
    }

    fn remember_token(&self) -> Option<&str> {
        None
    }
}

impl HasPanelUser for User {
    fn panel_user(&self) -> PanelUser {
        PanelUser::default()
    }
}

/// A request's scope on a panel set to Bahraini dinars and Bahrain's time (UTC+3).
fn bahrain() -> Scope {
    let panel = Panel::<User>::new("admin").currency("BHD").timezone("Asia/Bahrain");

    panel.scope(&Visit { user: None, locale: Locale::new("en"), path: "/admin".into(), csrf: String::new() })
}

fn order() -> Record {
    let Value::Object(attributes) = json!({ "id": 1, "amount": "1234.50", "created_at": "2026-03-02 22:30:00" }) else { unreachable!() };

    Record::new(1, attributes)
}

fn cell(column: &dyn Column, scope: &Scope) -> Value {
    let record = order();
    let state = column.state(&record, scope, RowLoop::default());

    column.format(&Cell { record: &record, state: &state, scope, row: RowLoop::default() })
}

fn entry(component: Box<dyn Component>, scope: &Scope) -> Value {
    alfakit::component::schemas(&[component], &scope.clone().with_record(order())).remove(0)["state"].clone()
}

/// PHP's `money('BHD')` of 1234.50 (`tests/fixtures/infolists/text-entry.json`).
fn php_bhd() -> String {
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(format!("{}/tests/fixtures/infolists/text-entry.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let case = fixture["cases"].as_array().unwrap().iter().find(|case| case["name"] == "money_bhd_three_decimals").unwrap();

    case["json"]["state"].as_str().unwrap().to_owned()
}

#[test]
fn the_scope_carries_the_panels_currency_and_timezone() {
    let scope = bahrain();

    assert_eq!(scope.formatting.currency, "BHD");
    assert_eq!(scope.formatting.timezone, "Asia/Bahrain");
}

#[test]
fn a_money_column_uses_the_panels_currency() {
    let scope = bahrain();

    assert_eq!(cell(&TextColumn::make("amount").money(""), &scope), json!(php_bhd()));
}

#[test]
fn a_date_column_uses_the_panels_timezone() {
    let scope = bahrain();

    // 22:30 UTC is 01:30 the next day in Bahrain.
    assert_eq!(cell(&TextColumn::make("created_at").date_format("Y-m-d H:i"), &scope), json!("2026-03-03 01:30"));
}

#[test]
fn a_column_that_sets_its_own_keeps_it() {
    let scope = bahrain();

    assert_eq!(cell(&TextColumn::make("amount").money("USD"), &scope), json!("$1,234.50"));
    assert_eq!(cell(&TextColumn::make("created_at").date_format("Y-m-d H:i").timezone("UTC"), &scope), json!("2026-03-02 22:30"));
}

#[test]
fn infolist_entries_use_the_panels_currency_and_timezone() {
    let scope = bahrain();

    assert_eq!(entry(Box::new(TextEntry::make("amount").money(None)), &scope), json!(php_bhd()));
    assert_eq!(entry(Box::new(TextEntry::make("created_at").date_time(Some("Y-m-d H:i"))), &scope), json!("2026-03-03 01:30"));
    assert_eq!(entry(Box::new(TextEntry::make("amount").money(Some("USD"))), &scope), json!("$1,234.50"));
    assert_eq!(entry(Box::new(TextEntry::make("created_at").date_time(Some("Y-m-d H:i")).timezone("UTC")), &scope), json!("2026-03-02 22:30"));
}

#[tokio::test]
async fn a_money_input_uses_the_panels_currency() {
    use alfakit::forms::MoneyInput;

    let scope = bahrain().with_operation(Operation::Edit);
    let form = || Form::new().schema(schema![MoneyInput::make("price"), MoneyInput::make("total_cents").minor_units(), MoneyInput::make("fee").currency("USD")]);
    let Value::Object(stored) = json!({ "price": "12.5", "total_cents": 12345, "fee": "3" }) else { unreachable!() };
    let record = Record::new(1, stored);

    // The schema: the panel's currency and its three decimals; the input's own currency wins.
    let schema = alfakit::component::schemas(&form().components, &scope);
    let fields: Vec<(Value, Value)> = schema.iter().map(|field| (field["currency"].clone(), field["decimals"].clone())).collect();
    assert_eq!(fields, vec![(json!("BHD"), json!(3)), (json!("BHD"), json!(3)), (json!("USD"), json!(2))]);

    // Reading: amounts with the currency's decimals, minor units in fils.
    let state = form().state_of(&record, &scope);
    assert_eq!(Value::Object(state), json!({ "price": "12.500", "total_cents": "12.345", "fee": "3.00" }));

    // Saving: a decimal string, or fils.
    let Value::Object(submitted) = json!({ "price": "7.25", "total_cents": "1.234", "fee": "4.5" }) else { unreachable!() };
    let saved = form().validated(&submitted, &scope).await.unwrap().unwrap();
    assert_eq!(Value::Object(saved), json!({ "price": "7.250", "total_cents": 1234, "fee": "4.50" }));

    // Three decimals are fine in dinars, not in the input's own dollars.
    let Value::Object(fils) = json!({ "price": "1.005", "fee": "1.005" }) else { unreachable!() };
    let errors = form().validated(&fils, &scope).await.unwrap().unwrap_err();
    assert!(!errors.contains_key("price") && errors.contains_key("fee"), "{errors:?}");
}

/// The state a form reads from `stored` (an edit form).
fn picker_state(field: alfakit::forms::DatePicker, stored: &str, scope: &Scope) -> Value {
    let Value::Object(attributes) = json!({ "at": stored }) else { unreachable!() };

    Form::new().schema(schema![field]).state_of(&Record::new(1, attributes), scope).remove("at").unwrap()
}

/// What a form stores for `submitted`.
async fn picker_saved(field: alfakit::forms::DatePicker, submitted: &str, scope: &Scope) -> Value {
    let Value::Object(input) = json!({ "at": submitted }) else { unreachable!() };

    Form::new().schema(schema![field]).validated(&input, scope).await.unwrap().unwrap().remove("at").unwrap()
}

#[test]
fn a_date_time_picker_shows_stored_utc_in_the_panels_timezone() {
    use alfakit::forms::DateTimePicker;

    let scope = bahrain().with_operation(Operation::Edit);

    // The three forms records hold: seeds (seconds), the picker's own (minutes), RFC 3339.
    for stored in ["2026-12-10 07:00:00", "2026-12-10 07:00", "2026-12-10T07:00:00+00:00", "2026-12-10T07:00:00.000000Z", "2026-12-10T10:00:00+03:00"] {
        assert_eq!(picker_state(DateTimePicker::make("at"), stored, &scope), json!("2026-12-10 10:00"), "{stored}");
    }

    // 22:30 UTC is 01:30 the next day in Bahrain; with seconds, they are kept.
    assert_eq!(picker_state(DateTimePicker::make("at").seconds(true), "2026-03-02 22:30:15", &scope), json!("2026-03-03 01:30:15"));

    // The field's own time zone wins over the panel's.
    assert_eq!(picker_state(DateTimePicker::make("at").timezone("UTC"), "2026-12-10 07:00:00", &scope), json!("2026-12-10 07:00"));
    assert_eq!(picker_state(DateTimePicker::make("at").timezone("Asia/Tokyo"), "2026-12-10 07:00:00", &scope), json!("2026-12-10 16:00"));

    // The schema says which zone the picker shows.
    let schema = alfakit::component::schemas(&Form::new().schema(schema![DateTimePicker::make("a"), DateTimePicker::make("b").timezone("UTC")]).components, &scope);
    assert_eq!((schema[0]["timezone"].clone(), schema[1]["timezone"].clone()), (json!("Asia/Bahrain"), json!("UTC")));
}

#[tokio::test]
async fn a_date_time_picker_stores_the_panels_time_in_utc() {
    use alfakit::forms::DateTimePicker;

    let scope = bahrain().with_operation(Operation::Edit);

    // What the browser sends (`datetime-local`) and the picker's own format.
    assert_eq!(picker_saved(DateTimePicker::make("at"), "2026-12-10T10:00", &scope).await, json!("2026-12-10 07:00"));
    assert_eq!(picker_saved(DateTimePicker::make("at"), "2026-12-10 10:00", &scope).await, json!("2026-12-10 07:00"));
    assert_eq!(picker_saved(DateTimePicker::make("at"), "2026-12-11 01:30", &scope).await, json!("2026-12-10 22:30"));
    assert_eq!(picker_saved(DateTimePicker::make("at").seconds(true), "2026-12-10T10:00:05", &scope).await, json!("2026-12-10 07:00:05"));
    assert_eq!(picker_saved(DateTimePicker::make("at").format("d/m/Y H:i"), "10/12/2026 10:00", &scope).await, json!("10/12/2026 07:00"));

    // The field's own time zone wins over the panel's.
    assert_eq!(picker_saved(DateTimePicker::make("at").timezone("UTC"), "2026-12-10T10:00", &scope).await, json!("2026-12-10 10:00"));

    // Shown, saved and shown again: the same time.
    let saved = picker_saved(DateTimePicker::make("at"), "2026-12-10T10:00", &scope).await;
    assert_eq!(picker_state(DateTimePicker::make("at"), saved.as_str().unwrap(), &scope), json!("2026-12-10 10:00"));
}

#[tokio::test]
async fn date_and_time_pickers_are_not_shifted() {
    use alfakit::forms::{DatePicker, TimePicker};

    let scope = bahrain().with_operation(Operation::Edit);

    assert_eq!(picker_state(DatePicker::make("at"), "2026-12-10", &scope), json!("2026-12-10"));
    assert_eq!(picker_state(DatePicker::make("at"), "2026-12-10 23:30:00", &scope), json!("2026-12-10"));
    assert_eq!(picker_saved(DatePicker::make("at"), "2026-12-10", &scope).await, json!("2026-12-10"));
    assert_eq!(picker_state(TimePicker::make("at"), "07:00:00", &scope), json!("07:00"));
    assert_eq!(picker_saved(TimePicker::make("at"), "10:00", &scope).await, json!("10:00"));
}

#[tokio::test]
async fn a_date_time_pickers_default_is_shown_in_the_panels_timezone() {
    use alfakit::forms::{DatePicker, DateTimePicker};

    // A default is a stored value, as PHP's `hydrateState()` reads it: shown in Bahrain's time,
    // and saved back unchanged.
    let scope = bahrain().with_operation(Operation::Create);
    let form = || Form::new().schema(schema![DateTimePicker::make("at").default("2026-12-10 07:00:00"), DatePicker::make("on").default("2026-12-10")]);
    let state = form().default_state(&scope);
    assert_eq!(Value::Object(state.clone()), json!({ "at": "2026-12-10 10:00", "on": "2026-12-10" }));

    let saved = form().validated(&state, &scope).await.unwrap().unwrap();
    assert_eq!(Value::Object(saved), json!({ "at": "2026-12-10 07:00", "on": "2026-12-10" }));
}
