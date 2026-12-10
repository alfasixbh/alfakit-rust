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
