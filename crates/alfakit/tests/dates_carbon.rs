//! Dates in every language AlfaKit ships, against Carbon's own output
//! (`fixtures/dates/carbon.json`, written by `fixtures/dates/generate.php`).

use alfakit::format::date::{diff_for_humans_in, iso_format_in, parse, translated_format};
use jiff::Timestamp;
use jiff::tz::TimeZone;

#[test]
fn dates_match_carbon_in_every_language() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dates/carbon.json");
    let cases: Vec<[String; 5]> = serde_json::from_str(&std::fs::read_to_string(path).expect("the fixture")).expect("cases");
    let dubai = TimeZone::get("Asia/Dubai").expect("tzdb");
    let mut failures = Vec::new();

    for [locale, kind, stored, format, expected] in &cases {
        let now: Timestamp = format!("{}Z", format.replace(' ', "T")).parse().unwrap_or(Timestamp::UNIX_EPOCH);
        let date = parse(stored, &TimeZone::UTC, Timestamp::UNIX_EPOCH).expect("a stored date");
        let actual = match kind.as_str() {
            "translated" => translated_format(&date.with_time_zone(dubai.clone()), format, locale),
            "iso" => iso_format_in(&date.with_time_zone(dubai.clone()), format, locale),
            _ => diff_for_humans_in(&date, now, locale),
        };

        if &actual != expected {
            failures.push(format!("{locale} {kind} {stored} {format:?}: expected {expected:?}, got {actual:?}"));
        }
    }

    assert!(cases.len() > 1000, "the fixture has every language");
    assert!(failures.is_empty(), "{} of {} cases differ:\n{}", failures.len(), cases.len(), failures.join("\n"));
}
